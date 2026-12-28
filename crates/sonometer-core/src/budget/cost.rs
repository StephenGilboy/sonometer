//! What a run did cost, from the tokens it recorded and the prices.

use super::Spent;
use super::money::{Rates, dollars};
use super::tokens::Tokens;
use crate::repository::Prices;

/// A call of the run, with what its record says it used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Used<'a> {
    pub provider: &'a str,
    pub model: &'a str,
    pub spent: Spent,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActualCost {
    /// `None` when it isn't recorded: the tokens of a call or the price of a
    /// model are missing, or the sum is too large to count.
    pub dollars: Option<f64>,
    /// The sum of what is known.
    pub at_least: f64,
    /// The calls whose provider didn't say how much input was cached, where
    /// cached input has a price of its own. All their input is at the ordinary
    /// price, so where the cached one is lower they may have cost less. No
    /// figure here is to be shown without saying so.
    pub cached_input_not_reported: usize,
}

/// The same for the same calls in any order. No calls cost nothing.
pub fn actual_cost(calls: &[Used], prices: &Prices) -> ActualCost {
    let rates = |call: &Used| {
        let price = prices.price_for(call.provider, call.model)?;
        Rates::of(&price)
    };
    let cost = |call: &Used| match call.spent {
        Spent::Nothing => Some(0),
        Spent::Bound(_) => None,
        Spent::Reported(tokens) => Some(rates(call)?.most(&Tokens {
            cached_input: tokens.cached_input.or(Some(0)),
            ..tokens
        })),
    };
    let is_open = |call: &&Used| match call.spent {
        Spent::Reported(Tokens {
            cached_input: None, ..
        }) => rates(call).is_some_and(|rates| rates.has_own_cached_price()),
        Spent::Reported(_) | Spent::Bound(_) | Spent::Nothing => false,
    };
    let costs: Vec<Option<u128>> = calls.iter().map(cost).collect();
    let sum = costs
        .iter()
        .flatten()
        .fold(0, |sum: u128, cost| sum.saturating_add(*cost));
    let is_known = costs.iter().all(Option::is_some) && sum < u128::MAX;
    ActualCost {
        dollars: dollars(sum).filter(|_| is_known),
        at_least: dollars(sum).unwrap_or(0.0),
        cached_input_not_reported: calls.iter().filter(is_open).count(),
    }
}
