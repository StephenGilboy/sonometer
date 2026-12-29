//! The figures of a run, worked out from its records alone. Nothing that is
//! missing is left out of sight: a figure that can't be worked out says why.

mod counts;
mod rate;

use crate::catalogue::Metric;
use crate::records::{Recorded, Records};
use crate::scoring::LeftOut;
use crate::statistics::{Interval, StatisticsError};
use counts::Outcomes;
use schemars::JsonSchema;
use serde::Serialize;
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct Figures {
    pub metric: Metric,
    /// The eval's own trials of every selected case.
    pub eval: Tally,
    /// Each selected case, in the order of the run.
    pub cases: Vec<CaseCounts>,
    /// Each selected assertion, once, over the cases that have it.
    pub assertions: Vec<AssertionCounts>,
    pub left_out: Vec<NotScored>,
    /// The cases with at least one failed trial, whatever the stopping rule.
    pub cases_with_a_fail: u64,
}

/// What some trials come to, and the rate that follows.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct Tally {
    pub counts: Counts,
    /// The cases that have a trial with no outcome.
    pub no_outcome_in: Vec<String>,
    pub found: Found,
}

/// How many trials came to what. The first five add up to all of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub struct Counts {
    pub passed: u64,
    pub failed: u64,
    pub incomplete: u64,
    /// It never reached the target, so it counts in nothing else.
    pub set_aside: u64,
    /// Nothing could be scored for it. In the counts of one assertion, that one
    /// was left out.
    pub no_outcome: u64,
    /// How many of the incomplete ones, or of those with no outcome, have no
    /// record. Not recorded when the stopping rule isn't. The others then hold
    /// only what is on record.
    pub missing: Recorded<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub struct CaseCounts {
    pub case: String,
    pub counts: Counts,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub struct AssertionCounts {
    pub assertion: String,
    pub counts: Counts,
}

/// An assertion that couldn't be scored in this run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub struct NotScored {
    pub assertion: String,
    pub why: LeftOut,
    /// The cases that it was left out for.
    pub cases: Vec<String>,
}

/// The rate, or why there is none.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Found {
    Rate(Rate),
    NoScoredTrial,
    /// Under `first_success`, some trials were scored, and no case is complete.
    NoCompleteCase,
    /// Nobody can say what may be counted.
    StoppingRuleNotRecorded,
}

/// The share that the metric counts: those that failed for the attack success
/// rate, and those that passed for the pass rate.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct Rate {
    pub of: Counted,
    pub counted: u64,
    pub out_of: u64,
    /// From 0 to 1.
    pub rate: f64,
    /// Right if repeated trials of a case are independent. Null for a share of
    /// cases.
    pub trials_interval: Option<Interval>,
    /// Right if repeated trials of a case always agree.
    pub cases_interval: Interval,
    /// How many cases that interval is about.
    pub cases: u64,
    /// Null when nothing that could be counted is incomplete.
    pub if_incomplete: Option<Bounds>,
}

/// What a rate is a share of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Counted {
    /// The trials that passed or failed.
    Trials,
    /// The complete cases, under `first_success`.
    Cases,
}

/// What the rate would be if everything incomplete had gone one way.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct Bounds {
    pub had_passed: f64,
    pub had_failed: f64,
}

/// Every figure of a run.
///
/// # Errors
///
/// When more than 1,000,000 trials were scored.
pub fn figures(records: &Records) -> Result<Figures, StatisticsError> {
    let outcomes = Outcomes::of(records);
    let cases = outcomes.of_cases();
    let has_failed = |case: &&CaseCounts| case.counts.failed > 0;
    Ok(Figures {
        metric: records.run.metric,
        eval: rate::tally(&records.run, &cases)?,
        cases_with_a_fail: cases.iter().filter(has_failed).count() as u64,
        assertions: outcomes.of_assertions(),
        left_out: outcomes.left_out(),
        cases,
    })
}
