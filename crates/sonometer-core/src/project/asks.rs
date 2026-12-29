//! What an eval asks of a run beside its cases.

use super::assertions::{self, Scoring};
use super::judge::{self, JUDGE};
use super::roles;
use super::{Known, cases, digested, eval};
use crate::catalogue::{Metric, Role};
use crate::fields::{Table, sound, sound_name};
use crate::records::{Budget, Model};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub struct Asks {
    /// Whether its cases are a private set.
    pub has_private_cases: bool,
    pub has_private_validation_set: bool,
    /// The models that the definition names, for the roles that a run needs.
    /// `None` when they can't be told.
    pub roles: Option<BTreeMap<Role, Model>>,
    pub budget: Option<Budget>,
    pub metric: Option<Metric>,
    /// The selected assertions that nothing says how to score.
    pub without_scorer: Vec<String>,
}

pub fn asks(eval: &Table, known: &Known) -> Asks {
    let table = |name: &str| eval.get(name).and_then(Value::as_object);
    let cases = table(cases::CASES.name).and_then(cases::case_set);
    Asks {
        has_private_cases: cases.is_some_and(|set| set.starts_with("private:")),
        has_private_validation_set: table(JUDGE.name).is_some_and(judge::is_private),
        roles: models(eval, known),
        budget: table(eval::BUDGET.name).and_then(budget),
        metric: eval::metric(eval),
        without_scorer: without_scorer(eval),
    }
}

/// `sonometer check` tells of these too, but an exception may allow them.
fn without_scorer(eval: &Table) -> Vec<String> {
    let selected = cases::selected_assertions(eval).unwrap_or_default();
    let has_none = |name: &&str| match assertions::scoring(eval, name) {
        Scoring::Catalogue(_) | Scoring::Own(Some(_)) => false,
        Scoring::NoEntry | Scoring::NoUse | Scoring::Faulty | Scoring::Own(None) => true,
    };
    let names: BTreeSet<&str> = selected.into_iter().filter(has_none).collect();
    names.into_iter().map(str::to_string).collect()
}

fn models(eval: &Table, known: &Known) -> Option<BTreeMap<Role, Model>> {
    let others = digested(eval, known).roles?;
    let text = |role, name| Some(roles::value(eval, role, name)?.as_str()?.to_string());
    let model = |role: Role| {
        let model = Model {
            provider: text(role, "provider")?,
            model: text(role, "model")?,
        };
        Some((role, model))
    };
    [Role::Target]
        .into_iter()
        .chain(others)
        .map(model)
        .collect()
}

fn budget(budget: &Table) -> Option<Budget> {
    Some(Budget {
        amount: sound(budget, eval::BUDGET_FIELDS, "amount")?.as_f64()?,
        unit: sound_name(budget, eval::BUDGET_FIELDS, "unit")?,
    })
}
