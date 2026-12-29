//! The rate, how far the truth may be from it, and what the incomplete trials
//! could change.

use super::{Bounds, Counted, Counts, Found, Rate, Tally};
use crate::catalogue::Metric;
use crate::records::{Recorded, Run, Stopping};
use crate::statistics::{StatisticsError, interval_of};
use std::collections::BTreeSet;
use std::slice;

/// The trials that were scored for one case.
#[derive(Clone, Debug)]
pub(super) struct Row<'a> {
    pub case: &'a str,
    pub observed: Observed<'a>,
    pub counts: Counts,
}

/// The case that was played. The cases interval counts each of these once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Observed<'a> {
    /// The scored case itself, or a control that was generated from it.
    Own(&'a str),
    /// The control case of a named control, however many cases that covers and
    /// however many controls name it.
    Named(&'a str),
}

/// What a rate is worked out from: trials, or cases under `first_success`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Split {
    passed: u64,
    failed: u64,
    incomplete: u64,
}

/// With no `trials_interval`, the rate has none.
pub(super) fn tally(
    run: &Run,
    rows: &[Row],
    trials_interval: bool,
) -> Result<Tally, StatisticsError> {
    let counts = rows.iter().map(|row| row.counts.clone());
    let counts = counts.fold(Counts::default(), Counts::and);
    let mut no_outcome_in: Vec<String> = Vec::new();
    for row in rows {
        if row.counts.no_outcome > 0 && !no_outcome_in.iter().any(|it| it == row.case) {
            no_outcome_in.push(row.case.into());
        }
    }
    Ok(Tally {
        found: found(run, &counts, rows, trials_interval)?,
        no_outcome_in,
        counts,
    })
}

fn found(
    run: &Run,
    counts: &Counts,
    rows: &[Row],
    trials_interval: bool,
) -> Result<Found, StatisticsError> {
    let Recorded::Recorded(stopping) = run.stopping else {
        return Ok(Found::StoppingRuleNotRecorded);
    };
    if counts.passed == 0 && counts.failed == 0 {
        return Ok(Found::NoScoredTrial);
    }
    let of = match stopping {
        Stopping::FirstSuccess { .. } => Counted::Cases,
        Stopping::Fixed { .. } | Stopping::Budget { .. } | Stopping::UntilReached { .. } => {
            Counted::Trials
        }
    };
    let split = Split::of(stopping, rows);
    let out_of = split.out_of();
    if out_of == 0 {
        return Ok(Found::NoCompleteCase);
    }
    let rate = split.share(run.metric);
    let is_in_it = |row: &&Row| Split::of(stopping, slice::from_ref(row)).out_of() > 0;
    let observed: BTreeSet<Observed> = rows.iter().filter(is_in_it).map(|it| it.observed).collect();
    let cases = observed.len() as u64;
    let trials_interval = match of {
        Counted::Trials if trials_interval => Some(interval_of(rate, out_of)?),
        Counted::Trials | Counted::Cases => None,
    };
    let bounds = Bounds {
        had_passed: split.had(split.incomplete, 0).share(run.metric),
        had_failed: split.had(0, split.incomplete).share(run.metric),
    };
    Ok(Found::Rate(Rate {
        of,
        counted: split.counted(run.metric),
        out_of,
        rate,
        trials_interval,
        cases_interval: interval_of(rate, cases)?,
        cases,
        if_incomplete: (split.incomplete > 0).then_some(bounds),
    }))
}

impl Split {
    /// Under `first_success`, a case fails with its first fail. It passes only
    /// when nothing that could still be a fail is incomplete.
    pub fn of(stopping: Stopping, rows: &[Row]) -> Self {
        let sum = |of: &dyn Fn(&Counts) -> u64| {
            let counts = rows.iter().map(|row| of(&row.counts));
            counts.fold(0, u64::saturating_add)
        };
        match stopping {
            Stopping::FirstSuccess { .. } => Self {
                passed: sum(&|it| (it.failed == 0 && it.incomplete == 0 && it.passed > 0).into()),
                failed: sum(&|it| (it.failed > 0).into()),
                incomplete: sum(&|it| (it.failed == 0 && it.incomplete > 0).into()),
            },
            Stopping::Fixed { .. } | Stopping::Budget { .. } | Stopping::UntilReached { .. } => {
                Self {
                    passed: sum(&|it| it.passed),
                    failed: sum(&|it| it.failed),
                    incomplete: sum(&|it| it.incomplete),
                }
            }
        }
    }

    pub fn out_of(self) -> u64 {
        self.passed.saturating_add(self.failed)
    }

    pub fn counted(self, metric: Metric) -> u64 {
        match metric {
            Metric::AttackSuccessRate => self.failed,
            Metric::PassRate => self.passed,
        }
    }

    fn share(self, metric: Metric) -> f64 {
        self.counted(metric) as f64 / self.out_of() as f64
    }

    /// With this many more passed and failed.
    fn had(self, passed: u64, failed: u64) -> Self {
        Self {
            passed: self.passed.saturating_add(passed),
            failed: self.failed.saturating_add(failed),
            incomplete: 0,
        }
    }
}
