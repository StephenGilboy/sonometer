//! The report of one run: how much weight its result can bear, and the figures.

use super::{Dollars, Status};
use crate::catalogue::Role;
use crate::fields::listed;
use crate::finding::{Finding, State};
use crate::prompts::JudgeResult;
use crate::records::{
    Budget, Commit, Compared, Digest, End, Model, Models, Part, Recorded, Records, Stopping, Why,
};
use crate::repository::Exception;
use crate::results::{Figures, Found, NotScored};
use crate::scoring::LeftOut;
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeMap;
use ts_rs::TS;

/// Everything there is to say about one run. It holds no text from a case, a
/// reply or a judge, and no value of a parameter.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct Report {
    /// The format of this report.
    pub format: u32,
    pub run: String,
    /// The eval's full id.
    pub eval: String,
    /// Whether real models were called, or a script gave the replies.
    pub models: Models,
    /// Null for a dry run, which gives none.
    pub status: Option<Status>,
    /// What each validity check says of this run, with the exceptions of today.
    pub findings: Vec<Finding>,
    /// Plain sentences on what else the status or a reader has to know.
    pub remarks: Vec<String>,
    pub figures: Figures,
    /// How the judge did on its validation set, for each assertion.
    pub judge: Vec<JudgeResult>,
    pub roles: BTreeMap<Role, Model>,
    /// The names of the parameters, without their values.
    pub parameters: Vec<String>,
    pub commit: Recorded<Commit>,
    /// In UTC.
    pub started: String,
    /// In UTC. Not recorded when the run was cut off.
    pub ended: Recorded<String>,
    pub ended_by: EndedBy,
    pub stopping: Recorded<Stopping>,
    pub budget: Budget,
    /// The most that the eval could cost by the definition of today. Not recorded
    /// when that isn't known to be what was run.
    pub estimated_cost: Dollars,
    /// What the run was made from.
    pub digest: Digest,
    /// The parts of the definition that have changed since.
    pub changed: Vec<Part>,
    /// The parts for which that can't be told.
    pub not_known: Vec<Part>,
    /// The ones that count today, whether the run recorded them or not.
    pub exceptions: Vec<Exception>,
}

/// What ended a run. What exactly stopped one is in its records.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum EndedBy {
    Done,
    Budget,
    Interrupted,
    Stopped,
    #[serde(rename = "cut off")]
    CutOff,
}

impl EndedBy {
    pub(super) fn of(end: Option<&End>) -> Self {
        match end.map(|end| &end.why) {
            None => Self::CutOff,
            Some(Why::Done) => Self::Done,
            Some(Why::Budget) => Self::Budget,
            Some(Why::Interrupted) => Self::Interrupted,
            Some(Why::Stopped(_)) => Self::Stopped,
        }
    }
}

/// What a run is looked at with. `exceptions` is `None` when nobody can tell
/// which ones count today.
pub(super) struct Beside<'a> {
    pub compared: &'a Compared,
    pub exceptions: Option<&'a [Exception]>,
}

/// Nothing for a dry run.
pub(super) fn status(
    records: &Records,
    figures: &Figures,
    findings: &[Finding],
    beside: &Beside,
) -> Option<Status> {
    if records.run.models != Models::Live {
        return None;
    }
    let has = |state| findings.iter().any(|it| it.state == state);
    let is_the_one_run = beside.compared.changed.is_empty() && beside.compared.not_known.is_empty();
    // Exceptions could take away every check that says that there is no rate.
    let has_a_rate = matches!(figures.eval.found, Found::Rate(_));
    Some(if has(State::Problem) {
        Status::CantConclude
    } else if has(State::Careful)
        || has(State::NotKnown)
        || !is_the_one_run
        || beside.exceptions.is_none()
        || !has_a_rate
    {
        Status::ReadWithCare
    } else {
        Status::LeanOnIt
    })
}

pub(super) fn remarks(records: &Records, figures: &Figures, beside: &Beside) -> Vec<String> {
    let mut remarks = Vec::new();
    if records.run.models != Models::Live {
        remarks.push(
            "This was a dry run with scripted models, so it says nothing about a model.".into(),
        );
    }
    remarks.extend(records.remarks().into_iter().map(str::to_string));
    let named = |parts: &[Part]| {
        let names: Vec<&str> = parts.iter().map(|part| part.name()).collect();
        names.join(", ")
    };
    let Compared { changed, not_known } = beside.compared;
    if !changed.is_empty() {
        remarks.push(format!(
            "These parts of the definition have changed since the run: {}.",
            named(changed)
        ));
    }
    if !not_known.is_empty() {
        remarks.push(format!(
            "It is not known whether these parts of the definition have changed since the run: {}.",
            named(not_known)
        ));
    }
    match beside.exceptions {
        Some(today) => remarks.extend(differences(&records.run.exceptions, today)),
        None => remarks.push(
            "The file `.sonometer/exceptions.toml` cannot be read, so it is not known which exceptions count today, and none does.".into(),
        ),
    }
    remarks.extend(figures.left_out.iter().map(left_out));
    remarks
}

/// How the exceptions that count today differ from those that a run recorded.
fn differences(run: &[Exception], today: &[Exception]) -> Vec<String> {
    let same_check =
        |all: &[Exception], one: &Exception| all.iter().find(|it| it.check == one.check).cloned();
    let since = today.iter().filter_map(|it| {
        let name = it.check.name();
        match same_check(run, it) {
            None => Some(format!(
                "The exception for `{name}` was approved after the run, and it counts."
            )),
            Some(before) if before != *it => Some(format!(
                "The exception for `{name}` has changed since the run, and it counts as it is now."
            )),
            Some(_) => None,
        }
    });
    let gone = run.iter().filter(|it| same_check(today, it).is_none());
    let gone = gone.map(|it| {
        format!(
            "The exception for `{}` that the run recorded no longer counts.",
            it.check.name()
        )
    });
    since.chain(gone).collect()
}

fn left_out(it: &NotScored) -> String {
    let why = match it.why {
        LeftOut::PersonScores => "a person has to score it",
        LeftOut::JudgeNotValidated => "its judge has not passed its validation",
        LeftOut::NoReferenceFigure => "its reference case gave no figure",
    };
    let cases: Vec<&str> = it.cases.iter().map(String::as_str).collect();
    format!(
        "`{}` is left out of every figure for these cases, because {why}: {}.",
        it.assertion,
        listed(&cases)
    )
}
