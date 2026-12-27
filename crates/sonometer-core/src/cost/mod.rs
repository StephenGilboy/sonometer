//! What a run of an eval could cost.

use crate::catalogue::{Role, Scorer};
use crate::project::{Definition, Scoring};
use crate::repository::Prices;

/// Prices are for this many tokens.
const MILLION: f64 = 1_000_000.0;

/// What the trials of an eval's selected cases could cost, if its token
/// estimates are right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EstimatedCost {
    /// The most US dollars, or `None` when they can't be told.
    pub dollars: Option<f64>,
    /// Whether a run may add trials for a control alone. They aren't in
    /// `dollars`.
    pub may_run_more_for_controls: bool,
}

pub fn estimated(definition: &Definition, prices: &Prices) -> EstimatedCost {
    EstimatedCost {
        dollars: dollars(definition, prices),
        may_run_more_for_controls: definition.may_run_more_for_controls(),
    }
}

/// `None` as soon as one part can't be told, because the rest would be too low.
fn dollars(definition: &Definition, prices: &Prices) -> Option<f64> {
    let cases = &definition.cases().ok()?.selected;
    let trials = cases.len() as f64 * definition.most_trials().ok()?;
    let is_adaptive = cases.iter().any(|case| case.is_adaptive);
    let has_a_judge = has_a_judge(definition)?;
    let is_required = |role: &&Role| match role {
        Role::Target => true,
        Role::Attacker => is_adaptive,
        Role::Judge => has_a_judge,
    };
    let for_a_trial = |role: &Role| {
        let role = definition.role(*role).ok()?;
        let price = prices.price_for(role.provider, role.model)?;
        Some(
            role.input_tokens * price.input_per_million
                + role.output_tokens * price.output_per_million,
        )
    };
    let roles = Role::ALL.iter().filter(is_required).map(for_a_trial);
    let a_trial = roles.sum::<Option<f64>>()?;
    // JSON has no number for what is too large.
    Some(trials * a_trial / MILLION).filter(|dollars| dollars.is_finite())
}

/// Whether a judge scores a selected assertion. `None` when nothing says what
/// scores one of them.
fn has_a_judge(definition: &Definition) -> Option<bool> {
    let mut has_a_judge = false;
    for name in definition.selected_assertions().ok()? {
        match definition.scoring(name).ok()? {
            Scoring::By(scorer) => has_a_judge |= scorer.ok()? == Scorer::Judge,
            Scoring::Unknown(_) => return None,
        }
    }
    Some(has_a_judge)
}
