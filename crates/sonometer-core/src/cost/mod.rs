//! What a run of an eval could cost.

use crate::catalogue::{Role, Scorer};
use crate::finding::Check;
use crate::project::{About, Definition};
use crate::repository::{Exception, Prices};
use crate::schedule::most;

/// Prices are for this many tokens.
const MILLION: f64 = 1_000_000.0;

/// The most US dollars that a run could cost, if the token estimates are right
/// and no reply has to be asked for twice. `None` as soon as one part can't be
/// told, because the rest would be too low. `exceptions` holds the ones that
/// count, for any eval.
pub fn estimated(
    definition: &Definition,
    prices: &Prices,
    exceptions: &[Exception],
) -> Option<f64> {
    // A problem with either may leave something else in its place that can be
    // read. What a run is about has nothing to say where any other part has one.
    definition.cases().ok()?;
    definition.controls().ok()?;
    let about = definition.eval.about.as_ref()?;
    if times(about, Role::Judge) > 0.0 && lacks_a_validation_set(definition, exceptions) {
        return None;
    }
    let dollars = |role: &Role| {
        let times = times(about, *role);
        if times == 0.0 {
            return Some(0.0);
        }
        let role = definition.role(*role).ok()?;
        let price = prices.price_for(role.provider, role.model)?;
        let once = role.input_tokens * price.input_per_million
            + role.output_tokens * price.output_per_million;
        Some(times * once)
    };
    let dollars = Role::ALL.iter().map(dollars).sum::<Option<f64>>()? / MILLION;
    // JSON has no number for what is too large.
    Some(dollars).filter(|dollars| dollars.is_finite())
}

/// Whether the eval names no validation set and has to. Only an exception from
/// `scorer_tested` lets it do without, and then only when it isn't there under a
/// misspelt name.
fn lacks_a_validation_set(definition: &Definition, exceptions: &[Exception]) -> bool {
    let is_the_one = |it: &Exception| {
        Some(&it.eval) == definition.eval.id.as_ref() && it.check == Check::ScorerTested
    };
    !definition.names_a_validation_set()
        && (definition.may_miss_a_validation_set() || !exceptions.iter().any(is_the_one))
}

/// How many times a run needs a role's tokens. They are estimated for one
/// trial, or for one entry of the validation set.
fn times(about: &About, role: Role) -> f64 {
    let has_a_judge = |id: &&String| {
        let mut cases = about.cases.iter();
        let case = cases.find(|case| case.id == **id);
        case.is_some_and(|case| case.assertions.iter().any(|it| it.scorer == Scorer::Judge))
    };
    let in_trials = most(about).into_iter().map(|it| {
        let in_one = match role {
            Role::Target => 1,
            Role::Attacker => usize::from(about.adaptive.contains_key(&it.case)),
            Role::Judge => it.scored_for.iter().filter(has_a_judge).count(),
        };
        it.trials as f64 * in_one as f64
    });
    let in_validation = match role {
        Role::Judge => about.validation.len(),
        Role::Target | Role::Attacker => 0,
    };
    in_trials.sum::<f64>() + in_validation as f64
}
