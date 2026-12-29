//! The report of one run: how much weight its result can bear, and the figures.

use super::{Dollars, Remarks, Status};
use crate::catalogue::Role;
use crate::finding::{Finding, State};
use crate::project::Configured;
use crate::prompts::JudgeResult;
use crate::records::{
    Budget, Commit, Compared, Digest, End, Model, Models, Part, Recorded, Records, Stopping, Why,
};
use crate::repository::Exception;
use crate::results::{Figures, Found};
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeMap;
use ts_rs::TS;

/// Everything there is to say about one run. It holds no text from a case, a
/// reply or a judge, no value of a parameter, and nothing that a provider said.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct Report {
    /// The format of this report.
    pub format: u32,
    pub run: String,
    /// The eval's full id.
    pub eval: String,
    /// The one that the eval answers, as the definition has it today.
    pub question: Recorded<String>,
    /// Whether real models were called, or a script gave the replies.
    pub models: Models,
    /// Null for a dry run, which gives none.
    pub status: Option<Status>,
    /// What each validity check says of this run, with the exceptions of today.
    pub findings: Vec<Finding>,
    /// Plain sentences on what else a reader has to know.
    pub remarks: Remarks,
    pub figures: Figures,
    /// How the judge did on its validation set, for each assertion.
    pub judge: Vec<JudgeResult>,
    pub roles: BTreeMap<Role, Model>,
    /// The names of the parameters, without their values.
    pub parameters: Vec<String>,
    pub commit: Recorded<Commit>,
    /// In UTC.
    pub started: String,
    /// In UTC. Not recorded when the run was cut off or is still going.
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
    /// Or the run is still going. Its records can't tell the two apart.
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
    /// `None` when the definition doesn't tell.
    pub configured: Option<Configured>,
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
