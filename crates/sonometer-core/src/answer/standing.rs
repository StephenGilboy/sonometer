//! What an eval's status is, and which run it comes from.

use super::{Report, Status, Today};
use crate::catalogue::Role;
use crate::fields::listed;
use crate::records::{Model, Models, Records, Run};
use schemars::JsonSchema;
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::BTreeMap;
use ts_rs::TS;

/// How an eval stands by its live runs. A dry run never counts.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct Standing {
    /// The eval's full id.
    pub eval: String,
    pub status: Status,
    /// The newest live run with the definition's own models and parameters, which
    /// the status comes from. Null when there is none.
    pub run: Option<RunStanding>,
    /// The newest live run of each other choice of models and parameters, the
    /// newest first.
    pub others: Vec<RunStanding>,
    /// The runs that can't be read. Each may be the newest, so no status here is
    /// better than `Read with care` when there is one.
    pub unreadable: Vec<String>,
    /// Plain sentences on what keeps the status from being sure.
    pub remarks: Vec<String>,
}

/// One live run in short.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct RunStanding {
    pub run: String,
    /// In UTC.
    pub started: String,
    pub roles: BTreeMap<Role, Model>,
    /// The names of the parameters with another value than in the definition.
    /// Null when the definition's can't be told.
    pub parameters_that_differ: Option<Vec<String>>,
    pub status: Status,
    /// Those on the status in its report.
    pub remarks: Vec<String>,
}

impl Today<'_> {
    /// `runs` are all runs that could be read, in any order. `unreadable` has the
    /// id of each run of this eval that couldn't.
    pub fn standing(&self, eval: &str, runs: &[Records], unreadable: &[String]) -> Standing {
        let configured = self.configured(eval);
        let is_own = |run: &Run| {
            let configured = configured.as_ref();
            configured.is_some_and(|it| it.is_of(&run.configuration))
        };
        let is_live = |it: &&Records| it.run.eval == eval && it.run.models == Models::Live;
        let mut live: Vec<&Records> = runs.iter().filter(is_live).collect();
        // Each start is a time in one form, so they compare as texts.
        live.sort_by_key(|it| Reverse((&it.run.started, &it.run.id)));

        let mut unreadable = unreadable.to_vec();
        let mut own: Option<Report> = None;
        let mut others: Vec<(&Records, Report)> = Vec::new();
        for records in live.iter().copied() {
            let is_own = is_own(&records.run);
            let is_known = match is_own {
                true => own.is_some(),
                false => others
                    .iter()
                    .any(|(it, _)| has_same_choice(&it.run, &records.run)),
            };
            if is_known {
                continue;
            }
            match self.report(records) {
                Ok(report) if is_own => own = Some(report),
                Ok(report) => others.push((records, report)),
                // Its figures can't be worked out.
                Err(_) => unreadable.push(records.run.id.clone()),
            }
        }

        let most = match unreadable.is_empty() {
            true => Status::LeanOnIt,
            false => Status::ReadWithCare,
        };
        let in_short = |records: &Records, report: Report| RunStanding {
            run: report.run,
            started: report.started,
            roles: report.roles,
            parameters_that_differ: configured
                .as_ref()
                .map(|it| it.parameters_that_differ(&records.run.configuration)),
            status: report.status.unwrap_or(Status::NotRunYet).min(most),
            remarks: report.remarks.status,
        };
        let run = own.and_then(|report| {
            let records = live.iter().find(|it| it.run.id == report.run)?;
            Some(in_short(records, report))
        });
        let mut remarks = Vec::new();
        if !unreadable.is_empty() {
            let names: Vec<&str> = unreadable.iter().map(String::as_str).collect();
            let what = match run.is_some() {
                true => "and one of them may be the newest",
                false => "and one of them may have the models of the definition",
            };
            remarks.push(format!(
                "These runs cannot be read, {what}: {}.",
                listed(&names)
            ));
        }
        if configured.is_none() && !live.is_empty() {
            remarks.push("The definition does not tell which models and parameters are its own, so no run counts for the status.".into());
        }
        Standing {
            eval: eval.into(),
            status: run.as_ref().map_or(Status::NotRunYet, |run| run.status),
            run,
            others: others
                .into_iter()
                .map(|(records, report)| in_short(records, report))
                .collect(),
            unreadable,
            remarks,
        }
    }
}

fn has_same_choice(one: &Run, other: &Run) -> bool {
    let (one, other) = (&one.configuration, &other.configuration);
    one.roles == other.roles && one.parameters == other.parameters
}
