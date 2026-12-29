//! How far the true rate could be from a rate somebody counted, and how many
//! cases it takes to narrow that down.

mod sign;

use schemars::JsonSchema;
use serde::Serialize;
pub use sign::{FEWEST_PAIRS, sign_test};
use statrs::function::beta::beta_reg;
use std::fmt;
use ts_rs::TS;

/// The most trials these figures have been checked against a second source for.
const MOST_TRIALS: u64 = 1_000_000;

/// A 95% interval leaves this much out at each end.
const TAIL: f64 = 0.025;

/// Halving 0 to 1 this often places a bound closer than an `f64` near 1 can.
const HALVINGS: u32 = 60;

/// The range of true rates that fit a result, at 95%. Both ends are from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct Interval {
    pub lower: f64,
    pub upper: f64,
}

impl Interval {
    pub(crate) fn width_in_points(self) -> f64 {
        (self.upper - self.lower) * 100.0
    }
}

/// Two readings of one result. The truth is usually between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Intervals {
    /// Right if repeated trials of a case are independent.
    pub trials: Interval,
    /// Right if repeated trials of a case always agree.
    pub cases: Interval,
}

/// Why a figure can't be worked out. Its text is a sentence for a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatisticsError {
    NoCases,
    NoTrials,
    TooManyTrials,
    RateNotANumber,
    RateOutOfRange,
    WidthOutOfRange,
    WidthTooNarrow,
}

impl fmt::Display for StatisticsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoCases => "There must be at least 1 case.",
            Self::NoTrials => "There must be at least 1 trial for each case.",
            Self::TooManyTrials => {
                "There can be at most 1,000,000 trials in total, counting every trial of every case."
            }
            Self::RateNotANumber => "The rate must be a number.",
            Self::RateOutOfRange => "The rate must be from 0 to 1.",
            Self::WidthOutOfRange => "The width must be more than 0 points and at most 100.",
            Self::WidthTooNarrow => {
                "A width this narrow needs more than 1,000,000 cases, which is the most that can be worked out."
            }
        })
    }
}

impl std::error::Error for StatisticsError {}

/// Both confidence intervals for a rate from 0 to 1.
///
/// # Errors
///
/// When there are no cases or no trials, more than 1,000,000 trials in total,
/// or a rate that isn't a number from 0 to 1.
pub fn intervals(
    cases: u64,
    trials_per_case: u64,
    rate: f64,
) -> Result<Intervals, StatisticsError> {
    if cases == 0 {
        return Err(StatisticsError::NoCases);
    }
    if trials_per_case == 0 {
        return Err(StatisticsError::NoTrials);
    }
    Ok(Intervals {
        trials: interval_of(rate, cases.saturating_mul(trials_per_case))?,
        cases: interval_of(rate, cases)?,
    })
}

/// The confidence interval for a rate from 0 to 1 over this many trials, or
/// over this many cases.
///
/// # Errors
///
/// When there are none or more than 1,000,000, or the rate isn't a number from
/// 0 to 1.
pub fn interval_of(rate: f64, total: u64) -> Result<Interval, StatisticsError> {
    if total == 0 {
        return Err(StatisticsError::NoTrials);
    }
    if total > MOST_TRIALS {
        return Err(StatisticsError::TooManyTrials);
    }
    check_rate(rate)?;
    Ok(interval(rate, total))
}

fn check_rate(rate: f64) -> Result<(), StatisticsError> {
    if rate.is_nan() {
        return Err(StatisticsError::RateNotANumber);
    }
    if !(0.0..=1.0).contains(&rate) {
        return Err(StatisticsError::RateOutOfRange);
    }
    Ok(())
}

/// The fewest cases whose cases interval, when nothing fails, is as narrow as
/// this many points.
///
/// # Errors
///
/// As for `cases_needed_at`.
pub fn cases_needed(width_in_points: f64) -> Result<u64, StatisticsError> {
    cases_needed_at(0.0, width_in_points)
}

/// The fewest cases whose cases interval, at this rate from 0 to 1, is as
/// narrow as this many points.
///
/// # Errors
///
/// When the rate isn't a number from 0 to 1, or the width isn't more than 0 and
/// at most 100, or needs more than 1,000,000 cases.
pub fn cases_needed_at(rate: f64, width_in_points: f64) -> Result<u64, StatisticsError> {
    check_rate(rate)?;
    if !(width_in_points > 0.0 && width_in_points <= 100.0) {
        return Err(StatisticsError::WidthOutOfRange);
    }
    // Compared in points, because dividing the width by 100 can round it to
    // just under the interval it was read from.
    let enough = |cases| interval(rate, cases).width_in_points() <= width_in_points;
    if !enough(MOST_TRIALS) {
        return Err(StatisticsError::WidthTooNarrow);
    }
    let (mut too_few, mut plenty) = (0, MOST_TRIALS);
    while plenty - too_few > 1 {
        let middle = too_few + (plenty - too_few) / 2;
        if enough(middle) {
            plenty = middle;
        } else {
            too_few = middle;
        }
    }
    Ok(plenty)
}

/// The exact Clopper-Pearson interval. The upper bound on what was counted is
/// the lower bound on what wasn't, seen from the other end.
fn interval(rate: f64, total: u64) -> Interval {
    let total = total as f64;
    let counted = rate * total;
    Interval {
        lower: lower_bound(counted, total),
        upper: 1.0 - lower_bound(total - counted, total),
    }
}

/// The 0.025 quantile of the beta distribution with parameters `counted` and
/// `total - counted + 1`. `counted` may be a fraction.
fn lower_bound(counted: f64, total: f64) -> f64 {
    if counted <= 0.0 {
        return 0.0;
    }
    if counted >= total {
        return TAIL.powf(1.0 / total);
    }
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..HALVINGS {
        let middle = (low + high) / 2.0;
        if beta_reg(counted, total - counted + 1.0, middle) < TAIL {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}
