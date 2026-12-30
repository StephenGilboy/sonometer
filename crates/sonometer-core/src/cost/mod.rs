//! What a run of an eval could cost.

use crate::catalogue::{Role, Scorer};
use crate::finding::Check;
use crate::project::{About, Definition};
use crate::records::Model;
use crate::repository::{CachedInput, Exception, Price, Prices};
use crate::schedule::most;
use std::collections::BTreeMap;

/// Prices are for this many tokens.
const MILLION: f64 = 1_000_000.0;

/// What a run needs of one role.
#[derive(Clone, Debug)]
pub struct Use {
    pub role: Role,
    /// The model that the definition names for it.
    pub model: Model,
    times: f64,
    /// The estimated tokens of one time.
    input_tokens: f64,
    output_tokens: f64,
}

/// The most that a run needs of each role that it asks, if the token estimates
/// are right and no reply has to be asked for twice. `None` as soon as one part
/// can't be told, because the rest would be too low. `exceptions` holds the ones
/// that count, for any eval.
pub fn uses(definition: &Definition, exceptions: &[Exception]) -> Option<Vec<Use>> {
    // A problem with either may leave something else in its place that can be
    // read. What a run is about has nothing to say where any other part has one.
    definition.cases().ok()?;
    definition.controls().ok()?;
    let about = definition.eval.about.as_ref()?;
    if times(about, Role::Judge) > 0.0 && lacks_a_validation_set(definition, exceptions) {
        return None;
    }
    let asked = Role::ALL.iter().map(|role| (*role, times(about, *role)));
    let of_role = |(role, times)| {
        let estimate = definition.role(role).ok()?;
        Some(Use {
            role,
            model: Model {
                provider: estimate.provider.into(),
                model: estimate.model.into(),
            },
            times,
            input_tokens: estimate.input_tokens,
            output_tokens: estimate.output_tokens,
        })
    };
    let asked = asked.filter(|(_, times)| *times > 0.0);
    asked.map(of_role).collect()
}

/// The US dollars for these, or `None` when a price can't be told. A model in
/// `models` takes the place of the one that the definition names.
pub fn of(uses: &[Use], models: &BTreeMap<Role, Model>, prices: &Prices) -> Option<f64> {
    let dollars = |it: &Use| {
        let model = models.get(&it.role).unwrap_or(&it.model);
        let price = prices.price_for(&model.provider, &model.model)?;
        let once =
            it.input_tokens * price.input_per_million + it.output_tokens * price.output_per_million;
        Some(it.times * once)
    };
    finite(uses.iter().map(dollars).sum::<Option<f64>>()? / MILLION)
}

/// The most US dollars that so many tokens can come to at these prices.
pub fn dearest(tokens: f64, prices: &[Price]) -> Option<f64> {
    let each = prices.iter().map(|price| {
        let cached = match price.cached_input {
            CachedInput::OrdinaryPrice => price.input_per_million,
            CachedInput::PerMillion(dollars) => dollars,
            CachedInput::Unknown => return None,
        };
        let dearest = price.input_per_million.max(price.output_per_million);
        Some(dearest.max(cached))
    });
    let all: Vec<f64> = each.collect::<Option<_>>()?;
    let dearest = all.into_iter().reduce(f64::max)?;
    finite(tokens * dearest / MILLION)
}

/// JSON has no number for what is too large.
fn finite(dollars: f64) -> Option<f64> {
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
