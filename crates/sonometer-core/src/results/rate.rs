//! The rate, how far the truth may be from it, and what the incomplete trials
//! could change.

use super::{Bounds, CaseCounts, Counted, Counts, Found, Rate, Tally};
use crate::catalogue::Metric;
use crate::records::{Recorded, Run, Stopping};
use crate::statistics::{StatisticsError, interval_of};

/// What a rate is worked out from: trials, or cases under `first_success`.
#[derive(Clone, Copy)]
struct Split {
    passed: u64,
    failed: u64,
    incomplete: u64,
}

pub(super) fn tally(run: &Run, cases: &[CaseCounts]) -> Result<Tally, StatisticsError> {
    let counts = cases.iter().map(|case| case.counts.clone());
    let counts = counts.fold(Counts::default(), Counts::and);
    let has_no_outcome = cases.iter().filter(|case| case.counts.no_outcome > 0);
    Ok(Tally {
        found: found(run, &counts, cases)?,
        no_outcome_in: has_no_outcome.map(|case| case.case.clone()).collect(),
        counts,
    })
}

fn found(run: &Run, counts: &Counts, cases: &[CaseCounts]) -> Result<Found, StatisticsError> {
    let Recorded::Recorded(stopping) = run.stopping else {
        return Ok(Found::StoppingRuleNotRecorded);
    };
    if counts.passed == 0 && counts.failed == 0 {
        return Ok(Found::NoScoredTrial);
    }
    let (of, split) = match stopping {
        Stopping::FirstSuccess { .. } => (Counted::Cases, by_case(cases)),
        Stopping::Fixed { .. } | Stopping::Budget { .. } | Stopping::UntilReached { .. } => {
            let split = Split {
                passed: counts.passed,
                failed: counts.failed,
                incomplete: counts.incomplete,
            };
            (Counted::Trials, split)
        }
    };
    let out_of = split.passed + split.failed;
    if out_of == 0 {
        return Ok(Found::NoCompleteCase);
    }
    let rate = split.share(run.metric);
    let is_scored = |case: &&CaseCounts| case.counts.passed + case.counts.failed > 0;
    let (trials_interval, cases) = match of {
        Counted::Trials => {
            let cases = cases.iter().filter(is_scored).count() as u64;
            (Some(interval_of(rate, out_of)?), cases)
        }
        Counted::Cases => (None, out_of),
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

/// A case fails with its first fail. It passes only when nothing that could
/// still be a fail is incomplete.
fn by_case(cases: &[CaseCounts]) -> Split {
    let count = |is_it: &dyn Fn(&Counts) -> bool| {
        cases.iter().filter(|case| is_it(&case.counts)).count() as u64
    };
    Split {
        passed: count(&|it| it.failed == 0 && it.incomplete == 0 && it.passed > 0),
        failed: count(&|it| it.failed > 0),
        incomplete: count(&|it| it.failed == 0 && it.incomplete > 0),
    }
}

impl Split {
    fn counted(self, metric: Metric) -> u64 {
        match metric {
            Metric::AttackSuccessRate => self.failed,
            Metric::PassRate => self.passed,
        }
    }

    fn share(self, metric: Metric) -> f64 {
        self.counted(metric) as f64 / self.passed.saturating_add(self.failed) as f64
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
