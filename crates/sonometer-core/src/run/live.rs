//! What a live run needs beyond a dry one, and what a person is asked before it
//! spends anything.

use super::before::{Chosen, chosen, models_of};
use super::{Plays, Wanted};
use crate::catalogue::Role;
use crate::cost;
use crate::project::Asks;
use crate::provider::{CLOUDFLARE, is_its_own};
use crate::records::{Budget, Model, Unit};
use crate::repository::{Price, Repository};
use crate::schedule::{About, most};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

/// What is true around a run and isn't in the repository. Neither the account
/// nor the token is ever told to the core.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Outside {
    /// `CLOUDFLARE_ACCOUNT_ID`.
    pub account: Variable,
    /// `CLOUDFLARE_API_TOKEN`.
    pub token: Variable,
    /// The value of `CI`.
    pub ci: Option<String>,
    pub stdin_is_terminal: bool,
    pub stderr_is_terminal: bool,
}

/// A variable of the environment that is a secret.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Variable {
    Missing,
    /// It can't be what its name says.
    Malformed,
    Sound,
}

/// What a person has to know before they say yes.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Question {
    pub eval: String,
    pub models: BTreeMap<Role, String>,
    /// The most trials that the run may play, those of its controls and its
    /// reference cases among them.
    pub trials: u64,
    /// US dollars with the models of this run. Nothing when that isn't known.
    pub estimated_cost: Option<f64>,
    pub budget: Budget,
    /// The most US dollars that a budget in tokens can come to, when every price
    /// is known.
    pub in_dollars: Option<f64>,
    /// The day on which the oldest price that counts was read.
    pub oldest_price: Option<String>,
}

/// Every reason why nothing may be spent, but for those that stop a dry run too.
/// Nothing for a dry run.
pub(super) fn gaps(asks: Option<&Asks>, wanted: &Wanted) -> Vec<String> {
    let Plays::Live(outside) = &wanted.plays else {
        return Vec::new();
    };
    // What is wrong with `--model` is told with the reasons of a dry run.
    let roles = asks.and_then(|it| it.roles.as_ref());
    let chosen = roles.map(|roles| chosen(roles, wanted));
    let of_models = chosen.iter().flat_map(of_the_models);
    of_models.chain(around(outside)).collect()
}

fn of_the_models(chosen: &Chosen) -> Vec<String> {
    let of_a_role = |(role, provider): (&Role, &String)| {
        let name = role.name();
        let other_provider = (provider != CLOUDFLARE).then(|| format!(
            "The provider of the role `{name}` is `{provider}`, and a live run can only call `{CLOUDFLARE}`."
        ));
        let model = chosen.sure.get(role).map(|it| &it.model);
        let not_its_own = model.filter(|it| !is_its_own(it)).map(|model| format!(
            "The model `{model}` of the role `{name}` doesn't start with `@cf/`. A live run calls only the models that Cloudflare hosts itself, because it bills others in another way and may answer for them from a cache."
        ));
        [other_provider, not_its_own].into_iter().flatten()
    };
    chosen.providers.iter().flat_map(of_a_role).collect()
}

fn around(outside: &Outside) -> impl Iterator<Item = String> {
    let variable = |name: &str, form: &str, is: Variable| match is {
        Variable::Missing => Some(format!(
            "`{name}` isn't set in the environment, and a live run signs in with it."
        )),
        Variable::Malformed => Some(format!(
            "`{name}` in the environment isn't {form}, so it can't be used to sign in."
        )),
        Variable::Sound => None,
    };
    let account = "32 characters of 0 to 9 and a to f";
    let token = "20 or more visible ASCII characters without a quotation mark or a backslash";
    let is_ci = !matches!(outside.ci.as_deref(), None | Some("" | "false"));
    let no_terminal = |stream: &str, why: &str| {
        format!("{stream} isn't a terminal, so {why}. A live run needs a person at the keyboard.")
    };
    [
        variable("CLOUDFLARE_ACCOUNT_ID", account, outside.account),
        variable("CLOUDFLARE_API_TOKEN", token, outside.token),
        is_ci.then(|| {
            "`CI` is set in the environment, and a live run never starts in continuous integration."
                .into()
        }),
        (!outside.stdin_is_terminal).then(|| no_terminal("Standard input", "nobody can say yes")),
        (!outside.stderr_is_terminal)
            .then(|| no_terminal("Standard error", "nobody can read the question")),
    ]
    .into_iter()
    .flatten()
}

/// What is asked before a live run, or nothing for a dry one. `None` too when a
/// part of it can't be told, which `may_start` has a reason for.
pub(super) fn question(
    repository: &Repository,
    asks: &Asks,
    about: &About,
    wanted: &Wanted,
) -> Option<Question> {
    let Plays::Live(_) = wanted.plays else {
        return None;
    };
    let models = models_of(asks.roles.as_ref()?, wanted).ok()?;
    let budget = asks.budget.clone()?;
    let price = |it: &Model| repository.prices.price_for(&it.provider, &it.model);
    let prices: Option<Vec<Price>> = models.values().map(price).collect();
    let read_on = |it: &Model| repository.prices.read_on(&it.provider, &it.model);
    let days = models.values().filter_map(read_on);
    let mut evals = repository.evals.iter();
    let at = evals.position(|it| it.id.as_ref() == Some(&wanted.eval))?;
    let uses = repository.uses.get(at)?.as_deref();
    let trials = most(about).into_iter().map(|it| it.trials);
    Some(Question {
        eval: wanted.eval.clone(),
        trials: trials.fold(0, u64::saturating_add),
        estimated_cost: uses.and_then(|it| cost::of(it, &models, &repository.prices)),
        in_dollars: match budget.unit {
            Unit::Tokens => prices.and_then(|it| cost::dearest(budget.amount, &it)),
            Unit::Usd => None,
        },
        oldest_price: days.min().map(str::to_string),
        models: models
            .into_iter()
            .map(|(role, it)| (role, it.model))
            .collect(),
        budget,
    })
}
