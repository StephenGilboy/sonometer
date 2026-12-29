//! What the judge of an eval is asked, with every input filled in.

use super::assertions::{self, Defined, defined, own_verdicts, used_inputs};
use super::{Known, case_file, inputs, validation_set};
use crate::cases::Case;
use crate::catalogue::{Score, Scorer};
use crate::fields::Table;
use crate::prompts;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// One question for the judge, and what it may say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judging {
    pub question: String,
    pub verdicts: Vec<String>,
    pub pass_verdicts: Vec<String>,
}

/// An entry of the validation set, as the judge is asked about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tested {
    pub judging: Judging,
    pub shown: String,
    /// The verdict that a person gave.
    pub right: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Questions {
    /// By the case's id and the assertion's name.
    pub trials: BTreeMap<(String, String), Judging>,
    /// In the order in which a run counts them.
    pub entries: Vec<Tested>,
}

/// `own` has the question of each assertion that the repository holds itself.
/// `None` when a question isn't there or lacks an input, or when another part
/// can't be told.
pub fn questions(eval: &Table, known: &Known, own: &BTreeMap<String, String>) -> Option<Questions> {
    let judged = assertions::judged(eval)?;
    if judged.is_empty() {
        return Some(Questions::default());
    }
    let file = case_file::of(eval, known)?;
    let of_case = |case: &Case| {
        let mut names = file.selection.scored_on(case);
        names.retain(|name| judged.iter().any(|it| it.name == *name));
        let of_name = |name: &str| {
            let judging = about_a_trial(eval, case, name, own)?;
            Some(((case.own_id()?.to_string(), name.to_string()), judging))
        };
        names.into_iter().map(of_name).collect::<Vec<_>>()
    };
    let list = validation_set::list(eval, known)?.unwrap_or_default();
    let of_entry = |it: super::Entry| {
        let entry = list.get(it.place.checked_sub(1)?)?;
        let none = Map::new();
        let inputs = entry.get("inputs").and_then(Value::as_object);
        Some(Tested {
            judging: judging(eval, &it.entry.assertion, inputs.unwrap_or(&none), own)?,
            shown: entry.get("shown")?.as_str()?.into(),
            right: entry.get("verdict")?.as_str()?.into(),
        })
    };
    let entries = validation_set::entries(eval, known)?.into_iter();
    Some(Questions {
        trials: file
            .selected()
            .into_iter()
            .flat_map(of_case)
            .collect::<Option<_>>()?,
        entries: entries.map(of_entry).collect::<Option<_>>()?,
    })
}

fn about_a_trial(
    eval: &Table,
    case: &Case,
    name: &str,
    own: &BTreeMap<String, String>,
) -> Option<Judging> {
    // A trial has one score for it, so two entries can't both be asked about.
    if case.named(name).len() != 1 {
        return None;
    }
    let used = used_inputs(eval, name).into_iter();
    let input = |it: assertions::UsedInput| {
        let value = (*inputs::held(it.source, name, case).first()?)?;
        Some((it.name.to_string(), value.clone()))
    };
    judging(eval, name, &used.filter_map(input).collect(), own)
}

fn judging(
    eval: &Table,
    name: &str,
    inputs: &Map<String, Value>,
    own: &BTreeMap<String, String>,
) -> Option<Judging> {
    let texts = |all: Vec<&str>| all.into_iter().map(str::to_string).collect();
    let (question, verdicts, pass_verdicts) = match defined(eval, name)? {
        Defined::Own(Scorer::Judge) => (
            own.get(name)?.clone(),
            texts(own_verdicts()),
            vec![Score::Pass.name().into()],
        ),
        Defined::Catalogue {
            verdicts,
            pass_verdicts,
            ..
        } => (
            assertions::question(eval, name)?,
            texts(verdicts),
            texts(pass_verdicts),
        ),
        Defined::Own(Scorer::Code | Scorer::Person) => return None,
    };
    Some(Judging {
        question: prompts::question(&question, inputs).ok()?,
        verdicts,
        pass_verdicts,
    })
}
