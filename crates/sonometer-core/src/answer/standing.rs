//! What an eval's status is, and which run it comes from.

use super::runs::{Found, is_own, when};
use super::words::{NAMED, few};
use super::{ReportAnswer, Runs, Status, Today, Unreadable};
use crate::catalogue::Role;
use crate::project::Configured;
use crate::records::{Model, Records};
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
    /// What can't be read. Those that may be live runs come first, and then the
    /// last by folder. When there is such a one, no status here is better than
    /// `Read with care`.
    pub unreadable: Vec<Unreadable>,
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

/// A standing, and the report of the run that its status comes from, with that
/// status.
pub(super) struct Stands {
    pub standing: Standing,
    pub reported: Option<ReportAnswer>,
}

impl Today<'_> {
    pub fn standing(&self, eval: &str, runs: &Runs) -> Standing {
        self.stands(eval, runs).standing
    }

    pub(super) fn stands(&self, eval: &str, runs: &Runs) -> Stands {
        let configured = self.configured(eval);
        let Found {
            mut live,
            mut unreadable,
            ..
        } = runs.of(eval);
        live.sort_by(|one, other| when(&other.run).cmp(&when(&one.run)));
        unreadable.sort_by_key(|it| (!it.may_be_live, Reverse(it.folder.clone())));
        let may_be_live = unreadable.iter().filter(|it| it.may_be_live);
        let hidden: Vec<String> = may_be_live.map(|it| it.folder.clone()).collect();
        let most = match hidden.is_empty() {
            true => Status::LeanOnIt,
            false => Status::ReadWithCare,
        };

        let mut own: Option<(RunStanding, ReportAnswer)> = None;
        let mut others = Vec::new();
        for records in &live {
            let is_own = is_own(configured.as_ref(), &records.run);
            // Two choices are its own when one has a role that it doesn't need.
            if is_own && own.is_some() {
                continue;
            }
            // `Runs` keeps none whose figures can't be worked out.
            let Ok(reported) = self.reported(records) else {
                continue;
            };
            let reported = held(reported, most);
            let short = in_short(configured.as_ref(), records, &reported);
            match is_own {
                true => own = Some((short, reported)),
                false => others.push(short),
            }
        }
        let (run, mut reported) = own.unzip();
        let mut remarks = Vec::new();
        remarks.extend(until_read(&hidden, run.is_some(), !others.is_empty()));
        if configured.is_none() && !live.is_empty() {
            remarks.push("The definition does not tell which models and parameters are its own, so no run counts for the status.".into());
        }
        if let Some(ReportAnswer { report, .. }) = &mut reported {
            let named = unreadable.iter().filter(|it| it.may_be_live);
            let named = named.take(NAMED).map(Unreadable::told);
            report.remarks.status.extend(remarks.clone());
            report.remarks.status.extend(named);
        }
        Stands {
            standing: Standing {
                eval: eval.into(),
                status: run.as_ref().map_or(Status::NotRunYet, |run| run.status),
                run,
                others,
                unreadable,
                remarks,
            },
            reported,
        }
    }
}

/// The same report with no better status than this one. It says what the run
/// alone would have.
fn held(mut reported: ReportAnswer, most: Status) -> ReportAnswer {
    let report = &mut reported.report;
    if let Some(alone) = report.status.filter(|it| *it > most) {
        report.status = Some(most);
        let sentence = format!("This run alone says `{}`.", alone.name());
        report.remarks.status.push(sentence);
    }
    reported
}

fn in_short(
    configured: Option<&Configured>,
    records: &Records,
    ReportAnswer { report, .. }: &ReportAnswer,
) -> RunStanding {
    RunStanding {
        run: report.run.clone(),
        started: report.started.clone(),
        roles: report.roles.clone(),
        parameters_that_differ: configured
            .map(|it| it.parameters_that_differ(&records.run.configuration)),
        status: report.status.unwrap_or(Status::NotRunYet),
        remarks: report.remarks.status.clone(),
    }
}

/// What these folders keep from being known, and until when.
fn until_read(hidden: &[String], has_run: bool, has_others: bool) -> Option<String> {
    if hidden.is_empty() {
        return None;
    }
    let count = || format!("{} folders that can't be read", hidden.len());
    let what = few(hidden).unwrap_or_else(count);
    let so = match (has_run, hidden) {
        (true, _) => "may be newer, so the status is `Read with care` at most",
        (_, [_]) => {
            "may be a live run with the models of the definition, and nobody can be sure that there is none"
        }
        _ => {
            "may be live runs with the models of the definition, and nobody can be sure that there are none"
        }
    };
    let these = match hidden {
        [_] => "that folder",
        _ => "each of these folders",
    };
    // With a run of its own, `so` says it.
    let others = match has_others && !has_run {
        true => " Until then no run here has a better status than `Read with care`.",
        false => "",
    };
    Some(format!(
        "What is in {what} {so} until {these} is moved out of the results folder or can be read again.{others}"
    ))
}
