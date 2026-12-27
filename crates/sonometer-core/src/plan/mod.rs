//! What `sonometer plan` answers: how much a number of cases and trials would
//! tell, and how many cases a width needs.

use crate::statistics::{self, Interval, StatisticsError};
use schemars::JsonSchema;
use serde::Serialize;
use std::fmt;
use ts_rs::TS;

/// The format of the answers below. It isn't the format of a definition.
const FORMAT: u32 = 1;

/// How far the true rate could be from the rate a person expects.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct PlannedIntervals {
    /// The format of this answer.
    pub format: u32,
    pub cases: u64,
    /// Trials for each case.
    pub trials: u64,
    /// The rate the intervals are for, from 0 to 1.
    pub rate: f64,
    /// Right if repeated trials of a case are independent.
    pub trials_interval: Interval,
    /// Right if repeated trials of a case always agree.
    pub cases_interval: Interval,
}

/// The fewest cases that make the cases interval this narrow when nothing fails.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct CasesNeeded {
    /// The format of this answer.
    pub format: u32,
    /// The width asked for, in points from 0 to 100.
    pub width: f64,
    pub cases_needed: u64,
}

/// An answer, or the sentence that says why there is none.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Reply<T> {
    Answer(T),
    Refused(String),
}

impl<T> From<Result<T, PlanError>> for Reply<T> {
    fn from(result: Result<T, PlanError>) -> Self {
        match result {
            Ok(answer) => Self::Answer(answer),
            Err(error) => Self::Refused(error.to_string()),
        }
    }
}

/// Why a plan has no answer. Its text is a sentence for a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanError {
    CasesNotWhole,
    TrialsNotWhole,
    Statistics(StatisticsError),
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CasesNotWhole => f.write_str("The number of cases must be a whole number."),
            Self::TrialsNotWhole => {
                f.write_str("The number of trials for each case must be a whole number.")
            }
            Self::Statistics(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for PlanError {}

impl From<StatisticsError> for PlanError {
    fn from(error: StatisticsError) -> Self {
        Self::Statistics(error)
    }
}

/// Both confidence intervals for this many cases, trials for each case and a
/// rate from 0 to 1. Without a rate they are for 0, when nothing fails.
///
/// # Errors
///
/// When cases or trials aren't whole, or `statistics::intervals` refuses them.
pub fn intervals(
    cases: f64,
    trials: f64,
    rate: Option<f64>,
) -> Result<PlannedIntervals, PlanError> {
    let cases = whole(cases).ok_or(PlanError::CasesNotWhole)?;
    let trials = whole(trials).ok_or(PlanError::TrialsNotWhole)?;
    // Adding 0 turns minus zero into 0, so that no answer says "-0%".
    let rate = rate.unwrap_or(0.0) + 0.0;
    let both = statistics::intervals(cases, trials, rate)?;
    Ok(PlannedIntervals {
        format: FORMAT,
        cases,
        trials,
        rate,
        trials_interval: both.trials,
        cases_interval: both.cases,
    })
}

/// The fewest cases for a cases interval at most this many points wide, when
/// nothing fails.
///
/// # Errors
///
/// When `statistics::cases_needed` refuses the width.
pub fn cases_needed(width: f64) -> Result<CasesNeeded, PlanError> {
    Ok(CasesNeeded {
        format: FORMAT,
        width,
        cases_needed: statistics::cases_needed(width)?,
    })
}

/// A whole number as one. Below 0 becomes 0 and a huge one becomes the largest
/// there is, and `statistics` refuses both.
fn whole(number: f64) -> Option<u64> {
    (number.fract() == 0.0).then_some(number as u64)
}
