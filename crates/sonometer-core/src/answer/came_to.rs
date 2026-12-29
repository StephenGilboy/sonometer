//! What a run came to, for whoever played it.

use super::words::not_shown;
use super::{Report, Today};
use crate::finding::State;
use crate::records::{Models, Records, Unreadable, Why, read};
use crate::repository::{DataFile, Definitions, Folder};
use crate::statistics::StatisticsError;
use serde::Serialize;
use std::collections::BTreeMap;
use ts_rs::TS;

/// A report, and what only the command that prints it needs.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct ReportAnswer {
    pub report: Report,
    /// 1 when a check of a live run is a problem, and otherwise 0. After a run
    /// that was just played, also 1 unless it ended by itself or by its budget.
    pub exit_code: u8,
}

/// The end of a run that was just played.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct CameTo {
    pub reported: ReportAnswer,
    /// The recorded reason why the run was stopped, when the report leaves it
    /// out. It may hold what a provider said, so it is only for the person who
    /// is there.
    pub not_shown: Option<String>,
}

/// Reads the bytes of a run's records against the definitions that it was
/// started with. It is refused with a sentence.
///
/// `root`, `found` and `hashes` are as in `Today::new`.
pub fn came_to(
    root: &Folder<Definitions>,
    found: &BTreeMap<String, DataFile>,
    hashes: &BTreeMap<String, String>,
    bytes: &[u8],
) -> Result<CameTo, String> {
    let records = read(bytes).map_err(|Unreadable { sentence, .. }| sentence)?;
    let today = Today::new(root, found, hashes);
    let ReportAnswer { report, exit_code } = today
        .reported(&records)
        .map_err(|error| error.to_string())?;
    let why = records.end.as_ref().map(|end| &end.why);
    let ended_well = matches!(why, Some(Why::Done | Why::Budget));
    Ok(CameTo {
        reported: ReportAnswer {
            report,
            exit_code: if ended_well { exit_code } else { 1 },
        },
        not_shown: not_shown(&records),
    })
}

impl Today<'_> {
    /// The report of a run, and whether a check of it is a problem.
    ///
    /// # Errors
    ///
    /// As for `figures`.
    pub fn reported(&self, records: &Records) -> Result<ReportAnswer, StatisticsError> {
        let report = self.report(records)?;
        // What a script comes to is no finding.
        let is_live = report.models == Models::Live;
        let is_problem = report.findings.iter().any(|it| it.state == State::Problem);
        Ok(ReportAnswer {
            exit_code: u8::from(is_live && is_problem),
            report,
        })
    }
}
