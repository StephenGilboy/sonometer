//! The figures of a run, worked out from its records alone. Nothing that is
//! missing is left out of sight: a figure that can't be worked out says why.

mod compared;
mod counts;
mod rate;
mod spent;

use crate::catalogue::{Metric, Role, Score};
use crate::records::{Recorded, Records, Trial};
use crate::repository::Prices;
use crate::scoring::LeftOut;
use crate::statistics::{Interval, StatisticsError};
use counts::Outcomes;
use rate::{Observed, Row};
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeMap;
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
    /// Null when no named or generated control covers a case.
    pub comparison: Option<Comparison>,
    /// What each role used, in every call that the run made.
    pub tokens: BTreeMap<Role, RoleTokens>,
    /// Whether the run was cut off. A call is recorded when it ends, so the last
    /// one may be in none of these sums.
    pub a_call_may_be_missing: bool,
    pub cost: Cost,
}

/// What some trials come to, and the rate that follows.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct Tally {
    pub counts: Counts,
    /// The cases that have a trial with no outcome, in the order of the run.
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

/// The eval beside its named and generated controls. Neither rate has a trials
/// interval.
///
/// When the run ended early, the two rates can differ though both sides behave
/// the same. It takes a control that several cases share. Under every stopping
/// rule it happens when one of them is a selected reference case, which has all
/// its trials first. Under `first_success` it happens without one too. The bounds
/// show it. A spent `budget` leaves none for the trials that weren't played, and
/// there the different numbers of scored trials in the covered cases show it.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct Comparison {
    /// The cases that a control covers, in the order of the run. Both sides are
    /// over these.
    pub cases: Vec<String>,
    /// Whether one trial of a control may count for several of them.
    pub is_shared: bool,
    pub eval: Tally,
    /// It counts a trial of a control once for each case that it covers. Its
    /// `cases` are the control cases.
    pub control: Tally,
    /// Null when no control was generated.
    pub sign_test: Option<SignTest>,
}

/// How often a case showed the effect more than the control generated from it,
/// or less.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum SignTest {
    #[serde(rename = "too few cases to tell")]
    TooFew,
    /// Nobody can say what may be counted.
    StoppingRuleNotRecorded,
    Told(Told),
}

#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct Told {
    /// The cases with something to compare on both sides.
    pub pairs: u64,
    /// The cases with a control of their own that are no pair, because one side
    /// has nothing scored or, under `first_success`, isn't complete. In a run
    /// that was cut, many of these can make the p-value wrong.
    pub no_pair: u64,
    /// The pairs with more scored trials on one side. That side had more chances
    /// to show the effect. One trial in four does little harm, and a large gap
    /// makes the p-value wrong.
    pub uneven_pairs: u64,
    /// The pairs in which the case showed the effect more often.
    pub higher: u64,
    /// The pairs in which the control did.
    pub lower: u64,
    pub p_value: f64,
}

/// The recorded tokens of one role.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub struct RoleTokens {
    pub input: u64,
    pub output: u64,
    /// The part of `input` that was reported as cached.
    pub cached_input: u64,
    /// The calls that may have used tokens and have none recorded.
    pub calls_without_tokens: u64,
    /// The calls with tokens that don't say how many were cached.
    pub calls_without_cached_input: u64,
}

/// The actual cost. For a dry run, it is what the tokens of its script would have
/// cost, and nothing was spent.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct Cost {
    /// Not recorded when the tokens of a call or the price of a model aren't,
    /// and in a run that was cut off.
    pub dollars: Recorded<f64>,
    /// The sum of what is known.
    pub at_least: f64,
    /// The calls that may have cost less, or more where cached input is the
    /// dearer one. Show no cost without saying so when it isn't 0.
    pub cached_input_not_reported: u64,
}

/// What a trial comes to by the scores so far, for each case that it is scored
/// for. Nothing when no assertion of that case can be scored.
pub(crate) fn outcomes(records: &Records, trial: &Trial) -> Vec<Option<Score>> {
    Outcomes::of(records).of_trial(trial)
}

/// Every figure of a run. The prices are those of `sonometer.toml`.
///
/// # Errors
///
/// When the rate is over more than 1,000,000 trials, or under `first_success`
/// over more than 1,000,000 cases.
pub fn figures(records: &Records, prices: &Prices) -> Result<Figures, StatisticsError> {
    let outcomes = Outcomes::of(records);
    let cases = outcomes.of_cases();
    let has_failed = |case: &&CaseCounts| case.counts.failed > 0;
    Ok(Figures {
        metric: records.run.metric,
        eval: rate::tally(&records.run, &own_rows(&cases), true)?,
        comparison: compared::comparison(&records.run, &cases, outcomes.of_controls())?,
        tokens: spent::tokens(records),
        a_call_may_be_missing: records.end.is_none(),
        cost: spent::cost(records, prices),
        cases_with_a_fail: cases.iter().filter(has_failed).count() as u64,
        assertions: outcomes.of_assertions(),
        left_out: outcomes.left_out(),
        cases,
    })
}

/// What the controls of each covered case came to.
pub(crate) fn of_controls(records: &Records) -> BTreeMap<&str, Counts> {
    let mut cases: BTreeMap<&str, Counts> = BTreeMap::new();
    for row in Outcomes::of(records).of_controls() {
        let counts = cases.entry(row.case).or_default();
        *counts = std::mem::take(counts).and(row.counts);
    }
    cases
}

/// The eval's own trials. Each case is one observation.
fn own_rows(cases: &[CaseCounts]) -> Vec<Row<'_>> {
    let rows = cases.iter().map(|case| Row {
        case: &case.case,
        observed: Observed::Own(&case.case),
        counts: case.counts.clone(),
    });
    rows.collect()
}
