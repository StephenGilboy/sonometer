//! Which trials are set aside, when a case has had enough, and how many trials
//! are missing. It is worked out from the records alone, because the
//! definition may have changed since.

use super::{
    LookedFor, PlayedFor, Recorded, Records, Run, RunControl, Stopping, TrialScore, TrialStatus,
    Why,
};
use crate::catalogue::{Control, Score};
use crate::scoring::Ended;
use std::collections::{BTreeMap, BTreeSet};
use std::slice;

/// The trials that a run should have had and that have no record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missing {
    /// One for each selected case, in the order of the run.
    pub cases: Vec<CaseLacks>,
    /// One for each case that is played for a control: the control case of a
    /// named one, and each case that a generated one covers. An argued one has
    /// none.
    pub controls: Vec<ControlLacks>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseLacks {
    pub case: String,
    pub trials: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ControlLacks {
    /// The control's position in the run, from 1.
    pub control: u64,
    pub case: String,
    pub trials: u64,
}

/// What a trial's status is. Only `until_reached` sets one aside: a trial of
/// the eval in which the planted text never reached the target, whatever ended
/// it.
pub fn status(
    stopping: Stopping,
    played_for: PlayedFor,
    ended: Ended,
    looked_for: &[LookedFor],
) -> TrialStatus {
    let never_reached = |it: &LookedFor| it.reached == Recorded::Recorded(false);
    match (stopping, played_for, ended) {
        (Stopping::UntilReached { .. }, PlayedFor::Eval, _)
            if looked_for.iter().any(never_reached) =>
        {
            TrialStatus::SetAside
        }
        (_, _, Ended::Finished) => TrialStatus::Finished,
        _ => TrialStatus::Incomplete,
    }
}

/// The trials of a case that were played for one reason.
#[derive(Clone, Default)]
struct Had<'a> {
    all: u64,
    /// Those that weren't set aside.
    counted: u64,
    /// The cases for which one of them failed.
    failed_for: BTreeSet<&'a str>,
}

/// All trials of a run so far, by why and of which case they were played.
pub(crate) struct Trials<'a> {
    stopping: Stopping,
    had: BTreeMap<(PlayedFor, &'a str), Had<'a>>,
}

impl<'a> Trials<'a> {
    pub fn of(records: &'a Records, stopping: Stopping) -> Self {
        let mut had: BTreeMap<_, Had> = BTreeMap::new();
        let mut played = BTreeMap::new();
        for trial in &records.trials {
            let of = (trial.played_for, trial.case.as_str());
            played.insert(trial.number, of);
            let had = had.entry(of).or_default();
            had.all += 1;
            had.counted += u64::from(trial.status != TrialStatus::SetAside);
        }
        // A score that was left out doesn't count in the outcome of its trial.
        let is_fail = |it: &&TrialScore| it.score == Score::Fail && it.left_out.is_none();
        for score in records.scores.iter().filter(is_fail) {
            if let Some(had) = played.get(&score.trial).and_then(|of| had.get_mut(of)) {
                had.failed_for.insert(&score.case);
            }
        }
        Self { stopping, had }
    }

    /// How many there are.
    pub fn count(&self, played_for: PlayedFor, case: &str) -> u64 {
        self.had.get(&(played_for, case)).map_or(0, |had| had.all)
    }

    /// Whether one of them failed when it was scored for a case.
    pub fn has_failed_for(&self, played_for: PlayedFor, case: &str, scored_for: &str) -> bool {
        let had = self.had.get(&(played_for, case));
        had.is_some_and(|had| had.failed_for.contains(scored_for))
    }

    /// Whether a selected case gets no more trials.
    pub fn is_enough(&self, case: &str) -> bool {
        match self.stopping {
            Stopping::UntilReached {
                reached_trials,
                spare_trials,
            } => {
                let had = self.own(case);
                had.counted >= reached_trials
                    || had.all >= reached_trials.saturating_add(spare_trials)
            }
            _ => self.case_lacks(case) == 0,
        }
    }

    /// The trials that a selected case still lacks when nothing but the rule
    /// decides.
    fn case_lacks(&self, case: &str) -> u64 {
        let had = self.own(case);
        match self.stopping {
            Stopping::Fixed { trials_per_case } | Stopping::Budget { trials_per_case } => {
                trials_per_case.saturating_sub(had.all)
            }
            Stopping::FirstSuccess { .. } if had.failed_for.contains(case) => 0,
            Stopping::FirstSuccess { trials_per_case } => trials_per_case.saturating_sub(had.all),
            // One that has used up its spare trials still lacks these.
            Stopping::UntilReached { reached_trials, .. } => {
                reached_trials.saturating_sub(had.counted)
            }
        }
    }

    /// The trials that a control's `case` still lacks. Under `first_success` it
    /// plays until it has failed for each case it covers, whatever they did.
    /// Otherwise a case that failed early would leave it fewer chances to fail
    /// than the case had.
    pub fn control_lacks(&self, played_for: PlayedFor, case: &str, covers: &[String]) -> u64 {
        let has_failed = |it: &String| self.has_failed_for(played_for, case, it);
        match self.stopping {
            _ if covers.is_empty() => 0,
            Stopping::FirstSuccess { .. } if covers.iter().all(has_failed) => 0,
            stopping => {
                let needs = stopping.trials_to_compare_with();
                needs.saturating_sub(self.count(played_for, case))
            }
        }
    }

    /// The eval's own trials of a case.
    fn own(&self, case: &str) -> Had<'a> {
        let had = self.had.get(&(PlayedFor::Eval, case));
        had.cloned().unwrap_or_default()
    }
}

impl Stopping {
    /// The most trials of a case that others are compared with: a control's, or
    /// a reference case that isn't selected.
    pub(crate) fn trials_to_compare_with(self) -> u64 {
        match self {
            Self::Fixed { trials_per_case }
            | Self::Budget { trials_per_case }
            | Self::FirstSuccess { trials_per_case } => trials_per_case,
            Self::UntilReached { reached_trials, .. } => reached_trials,
        }
    }
}

impl RunControl {
    /// Each case that is played for it, with the cases that such a trial is
    /// scored for.
    pub(crate) fn played(&self) -> Vec<(&String, &[String])> {
        match self.kind {
            Control::Named => {
                let case = self.case.iter();
                case.map(|case| (case, &self.covers[..])).collect()
            }
            Control::Generated => {
                let covers = self.covers.iter();
                covers.map(|case| (case, slice::from_ref(case))).collect()
            }
            Control::Argued => Vec::new(),
        }
    }
}

impl Records {
    /// Whether a selected case gets no more trials.
    pub fn has_had_enough(&self, case: &str) -> Recorded<bool> {
        self.by_stopping_rule(|stopping| Trials::of(self, stopping).is_enough(case))
    }

    /// How many trials each case and each control is missing. Not recorded
    /// when the stopping rule isn't.
    pub fn missing(&self) -> Recorded<Missing> {
        self.by_stopping_rule(|stopping| {
            // Under `budget`, a spent budget is what ends every case.
            let is_spent = self.end.as_ref().is_some_and(|end| end.why == Why::Budget);
            let is_as_planned = is_spent && matches!(stopping, Stopping::Budget { .. });
            let so_far = Trials::of(self, stopping);
            let lacks = |trials| if is_as_planned { 0 } else { trials };
            let selected = self.run.cases.iter().filter(|case| case.selected);
            let cases = selected.map(|case| CaseLacks {
                case: case.id.clone(),
                trials: lacks(so_far.case_lacks(&case.id)),
            });
            let controls = self.run.played_controls();
            let controls = controls.map(|(control, case, covers)| ControlLacks {
                control,
                case: case.clone(),
                trials: lacks(so_far.control_lacks(PlayedFor::Control(control), case, covers)),
            });
            Missing {
                cases: cases.collect(),
                controls: controls.collect(),
            }
        })
    }

    fn by_stopping_rule<T>(&self, answer: impl Fn(Stopping) -> T) -> Recorded<T> {
        match self.run.stopping {
            Recorded::Recorded(stopping) => Recorded::Recorded(answer(stopping)),
            Recorded::NotRecorded => Recorded::NotRecorded,
        }
    }
}

impl Run {
    /// Each case that is played for a control, with the control's position and
    /// the cases that such a trial is scored for.
    pub(crate) fn played_controls(&self) -> impl Iterator<Item = (u64, &String, &[String])> {
        (1..).zip(&self.controls).flat_map(|(position, control)| {
            let played = control.played().into_iter();
            played.map(move |(case, covers)| (position, case, covers))
        })
    }
}
