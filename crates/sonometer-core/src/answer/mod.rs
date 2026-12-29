//! Everything that a command prints, worked out in one call: the answer of
//! `sonometer check`, the report of a run and the status of an eval.

mod asked;
mod came_to;
mod report;
mod runs;
mod standing;
mod today;
mod words;

use crate::finding::{Finding, State};
use crate::repository::{DataFile, Definitions, Eval, Exception, Folder, check_repository};
pub use asked::{
    AskedReport, MayReport, MaybeReport, may_report, no_such_run, one_not_opened, read_one,
    results_not_opened,
};
pub use came_to::{CameTo, ReportAnswer, came_to};
pub use report::{EndedBy, Report};
pub use runs::{NoRecords, Runs, Unreadable};
use schemars::JsonSchema;
use serde::Serialize;
pub use standing::{RunStanding, Standing};
use std::collections::BTreeMap;
pub use today::Today;
use ts_rs::TS;
pub use words::Remarks;

/// The format of the answer. It isn't the format of a definition.
const FORMAT: u32 = 1;

/// Everything there is to say about a repository's evals before a run.
#[derive(Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct CheckAnswer {
    /// The format of this answer.
    pub format: u32,
    /// 2 when something couldn't be read, otherwise 1 with a problem, and 0
    /// with none.
    pub exit_code: u8,
    /// What was found in the definitions, then what each validity check says.
    pub findings: Vec<Finding>,
    /// Every eval that has a full id.
    pub evals: Vec<EvalAnswer>,
    /// The files that keep `evals` from being whole. There are no evals only
    /// when both are empty.
    pub files_hiding_evals: Vec<String>,
    /// The ids of the requirements that no eval names, or null when they can't
    /// all be told.
    pub requirements_not_tested: Option<Vec<String>>,
    /// The files that keep `requirements_not_tested` from being told.
    pub files_hiding_requirements: Vec<String>,
    /// The ones that count: approved, and with no fault.
    pub exceptions: Vec<Exception>,
}

/// What is known of one eval before a run.
#[derive(Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct EvalAnswer {
    /// The full id.
    pub id: String,
    /// The case file's path, or `private:` and the name of a private set. Null
    /// when neither can be told.
    pub cases: Option<String>,
    pub status: Status,
    /// The most a run could cost if the token estimates are right and no reply
    /// has to be asked for twice.
    pub estimated_cost: Dollars,
}

/// How much weight an eval's result can bear, from none to all of it. It is
/// worked out each time and never stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema, TS)]
pub enum Status {
    /// There is no live run with the models and parameters that the definition
    /// names.
    #[serde(rename = "Not run yet")]
    NotRunYet,
    /// A check is a problem.
    #[serde(rename = "Can't conclude")]
    CantConclude,
    /// A check is careful or not known, or the definition isn't known to be the
    /// one that was run.
    #[serde(rename = "Read with care")]
    ReadWithCare,
    /// Every check is fine, and the definition is the one that was run.
    #[serde(rename = "Lean on it")]
    LeanOnIt,
}

impl Status {
    /// As it is printed.
    fn name(self) -> &'static str {
        match self {
            Self::NotRunYet => "Not run yet",
            Self::CantConclude => "Can't conclude",
            Self::ReadWithCare => "Read with care",
            Self::LeanOnIt => "Lean on it",
        }
    }
}

/// US dollars, or that they can't be told. Never 0 for what can't be told.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, JsonSchema, TS)]
#[serde(untagged)]
pub enum Dollars {
    Recorded(f64),
    NotRecorded(NotRecorded),
}

/// A value that is missing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub enum NotRecorded {
    #[serde(rename = "not recorded")]
    NotRecorded,
}

/// `found` is as in `check_repository`.
pub fn answer(root: &Folder<Definitions>, found: &BTreeMap<String, DataFile>) -> CheckAnswer {
    let repository = check_repository(root, found);
    let findings = [repository.findings, repository.validity_checks].concat();
    let has_problem = findings
        .iter()
        .any(|finding| finding.state == State::Problem);
    let exit_code = match repository.has_unread {
        true => 2,
        false => u8::from(has_problem),
    };
    let evals = repository.evals.into_iter().zip(repository.estimated_costs);
    let (requirements_not_tested, files_hiding_requirements) =
        match repository.requirements_not_tested {
            Ok(ids) => (Some(ids), Vec::new()),
            Err(files) => (None, files),
        };
    CheckAnswer {
        format: FORMAT,
        exit_code,
        findings,
        evals: evals.filter_map(eval_answer).collect(),
        files_hiding_evals: repository.files_hiding_evals,
        requirements_not_tested,
        files_hiding_requirements,
        exceptions: repository.exceptions,
    }
}

fn eval_answer((eval, dollars): (Eval, Option<f64>)) -> Option<EvalAnswer> {
    let not_recorded = Dollars::NotRecorded(NotRecorded::NotRecorded);
    Some(EvalAnswer {
        id: eval.id?,
        cases: eval.case_set,
        status: Status::NotRunYet,
        estimated_cost: dollars.map_or(not_recorded, Dollars::Recorded),
    })
}
