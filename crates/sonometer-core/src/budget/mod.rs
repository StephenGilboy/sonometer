//! The budget as a cap. It is asked before each call of a run and told after
//! it, so that a run stops before it spends more than its budget.

mod cost;
mod money;
mod tokens;

use crate::catalogue::Role;
use crate::records::Unit;
use crate::repository::Prices;
pub use cost::{ActualCost, Used, actual_cost};
pub(crate) use money::Rates;
use money::{DOLLAR_DECIMALS, Rounded, counted};
pub use tokens::{Reported, Tokens};

/// So many calls in a row without an answer stop a run.
const MOST_UNANSWERED: u32 = 5;

/// The most a run may spend.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limit {
    Tokens(f64),
    Dollars(f64),
}

/// A role that the run uses, and the model that plays it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoleModel<'a> {
    pub role: Role,
    pub provider: &'a str,
    pub model: &'a str,
}

/// A call that somebody wants to make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request<'a> {
    pub role: Role,
    /// The whole request as it is sent.
    pub text: &'a str,
    pub most_output_tokens: u64,
}

/// What is known once a call is over.
#[derive(Clone, Debug, PartialEq)]
pub enum CameBack {
    /// An answer, with what was said of its tokens.
    Answered(Reported),
    /// No answer, an error, a cut connection or an interrupt. Nobody can know
    /// whether it was charged.
    NoAnswer,
    /// The provider said that it didn't take the call.
    NotTaken,
}

/// What stays spent for a call, for its record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spent {
    Reported(Tokens),
    /// The most that it can have used, because nobody can say what it did. That is
    /// what was held, unless it showed more thinking than that.
    Bound(u64),
    Nothing,
}

/// Why a budget lets no more calls go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The next call might not have fitted in what was left.
    Budget,
    /// A call used more than the bound that was held for it.
    OverItsBound,
    /// A call may have thought for more than was left.
    MayBeOver,
    /// Too many calls in a row had no answer.
    NoAnswers,
    /// A call was for a role that the run didn't name at its start.
    RoleNotNamed,
}

impl Stop {
    /// Those that say that more may have been spent than was held. They are told
    /// whatever else ends the run.
    pub(crate) const OVER: [Self; 2] = [Self::OverItsBound, Self::MayBeOver];

    pub fn sentence(self) -> &'static str {
        match self {
            Self::Budget => {
                "What was left of the budget didn't cover the most that the next call could use."
            }
            Self::OverItsBound => {
                "A call used more than its text allows, so the budget can't be held any longer."
            }
            Self::MayBeOver => {
                "A call may have used more than was left of the budget, because the model thought before it answered and the provider didn't say clearly how much. So the run may have spent more than its budget."
            }
            Self::NoAnswers => {
                "Five calls in a row had no answer, and each of them may have been charged in full."
            }
            Self::RoleNotNamed => {
                "A call was asked for in a model role that this run didn't name when it started."
            }
        }
    }
}

/// What a run may still spend. It can't be copied and isn't written as text, nor
/// is an open call, because an older one would let the same money go twice.
#[derive(Debug)]
pub struct Budget {
    unit: Unit,
    limit: u128,
    spent: u128,
    rates: Vec<(Role, Rates)>,
    unanswered: u32,
    stopped: Option<Stop>,
}

/// A call that may go. Only what came back gives the budget back.
#[derive(Debug)]
pub struct Open {
    budget: Budget,
    rates: Rates,
    bytes: u64,
    most_output: u64,
    held: u128,
}

impl Budget {
    /// Every reason why a run can't start with this budget, each one sentence.
    pub fn start(
        limit: Limit,
        models: &[RoleModel],
        prices: &Prices,
    ) -> Result<Budget, Vec<String>> {
        let amount = match limit {
            Limit::Tokens(amount) => counted(amount, 0, Rounded::Down),
            Limit::Dollars(amount) => counted(amount, DOLLAR_DECIMALS, Rounded::Down),
        };
        let rates_of = |it: &RoleModel| match limit {
            Limit::Tokens(_) => Some(Rates::TOKENS),
            Limit::Dollars(_) => prices
                .price_for(it.provider, it.model)
                .and_then(|price| Rates::of(&price)),
        };
        let mut problems = Vec::new();
        if amount.is_none() {
            problems.push("The budget is not an amount that a run can be held to.".to_string());
        }
        let mut rates = Vec::new();
        for (index, it) in models.iter().enumerate() {
            let is_other = |earlier: &RoleModel| earlier.role == it.role && earlier != it;
            if models[..index].iter().any(is_other) {
                problems.push(format!(
                    "The role `{}` has two models, and a run can use only one.",
                    it.role.name()
                ));
            }
            match rates_of(it) {
                Some(found) => rates.push((it.role, found)),
                None => problems.push(format!(
                    "The model `{}` of `{}` has no price in `.sonometer/sonometer.toml` that can be used, and a budget in US dollars needs one.",
                    it.model, it.provider
                )),
            }
        }
        let mut said = Vec::new();
        for problem in problems {
            if !said.contains(&problem) {
                said.push(problem);
            }
        }
        match amount {
            Some(amount) if said.is_empty() => Ok(Budget {
                unit: match limit {
                    Limit::Tokens(_) => Unit::Tokens,
                    Limit::Dollars(_) => Unit::Usd,
                },
                limit: amount,
                spent: 0,
                rates,
                unanswered: 0,
                stopped: None,
            }),
            _ => Err(said),
        }
    }

    /// Holds the most that the call could use. When that doesn't fit, the call
    /// is refused, and so is every later one.
    pub fn before(self, call: &Request) -> Result<Open, Budget> {
        if self.stopped.is_some() {
            return Err(self);
        }
        let Some(&(_, rates)) = self.rates.iter().find(|(role, _)| *role == call.role) else {
            return Err(self.stop(Stop::RoleNotNamed));
        };
        // A token stands for at least one byte of text.
        let bytes = call.text.len() as u64;
        let most_output = call.most_output_tokens;
        let held = rates.most(&Tokens {
            input: bytes,
            output: most_output,
            cached_input: None,
        });
        let is_countable = bytes.checked_add(most_output).is_some();
        let fits = |after: u128| after <= self.limit;
        if !is_countable || !self.spent.checked_add(held).is_some_and(fits) {
            return Err(self.stop(Stop::Budget));
        }
        Ok(Open {
            budget: self,
            rates,
            bytes,
            most_output,
            held,
        })
    }

    /// Why no more calls go. The first reason stays.
    pub fn stopped(&self) -> Option<Stop> {
        self.stopped
    }

    /// What may still be spent, in the budget's own unit. Nothing when what counts
    /// as spent is more than the budget.
    pub fn left(&self) -> Option<f64> {
        let left = self.limit.checked_sub(self.spent)?;
        match self.unit {
            Unit::Tokens => Some(left as f64),
            Unit::Usd => money::dollars(left),
        }
    }

    fn stop(self, why: Stop) -> Budget {
        Budget {
            stopped: Some(why),
            ..self
        }
    }

    fn spend(self, amount: u128) -> Budget {
        Budget {
            spent: self.spent.saturating_add(amount),
            ..self
        }
    }
}

impl Open {
    /// The most tokens that the call could use.
    pub fn bound(&self) -> u64 {
        self.bytes.saturating_add(self.most_output)
    }

    pub fn after(self, back: &CameBack) -> (Budget, Spent) {
        let bound = Spent::Bound(self.bound());
        match back {
            CameBack::NotTaken => (self.budget, Spent::Nothing),
            CameBack::NoAnswer => {
                let unanswered = self.budget.unanswered + 1;
                let budget = Budget {
                    unanswered,
                    ..self.budget.spend(self.held)
                };
                if unanswered >= MOST_UNANSWERED {
                    (budget.stop(Stop::NoAnswers), bound)
                } else {
                    (budget, bound)
                }
            }
            CameBack::Answered(reported) => {
                let (used, is_over, spent) = match reported.believed() {
                    Some(tokens) => {
                        let used = self.rates.most(&tokens);
                        (used, used > self.held, Spent::Reported(tokens))
                    }
                    None => {
                        let is_over = reported.shows_more_than(self.bytes, self.most_output);
                        let output = reported.with_thinking(self.most_output);
                        let output = output.unwrap_or(0).max(self.most_output);
                        let used = self.rates.most(&Tokens {
                            input: self.bytes,
                            output,
                            cached_input: None,
                        });
                        let most = self.bytes.saturating_add(output);
                        (used, is_over, Spent::Bound(most))
                    }
                };
                let budget = Budget {
                    unanswered: 0,
                    ..self.budget.spend(used)
                };
                if is_over {
                    (budget.stop(Stop::OverItsBound), spent)
                } else if budget.spent > budget.limit {
                    (budget.stop(Stop::MayBeOver), spent)
                } else {
                    (budget, spent)
                }
            }
        }
    }
}
