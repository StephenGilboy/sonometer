//! Which trials are set aside, when a case has had enough, and how many trials
//! are missing. It is worked out from the records alone, because the
//! definition may have changed since.

use super::{
    LookedFor, PlayedFor, Recorded, Records, RunControl, Stopping, Trial, TrialScore, TrialStatus,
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

/// The eval's own trials of a case.
#[derive(Clone, Copy, Default)]
pub(crate) struct Had {
    pub all: u64,
    /// Those that weren't set aside.
    counted: u64,
    has_failed: bool,
}

impl Had {
    /// Whether the case gets no more trials.
    pub fn is_enough(&self, stopping: Stopping) -> bool {
        match stopping {
            Stopping::UntilReached {
                reached_trials,
                spare_trials,
            } => {
                self.counted >= reached_trials
                    || self.all >= reached_trials.saturating_add(spare_trials)
            }
            _ => lacks(stopping, self) == 0,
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
        self.by_stopping_rule(|stopping| had_by(&self.had(), case).is_enough(stopping))
    }

    /// How many trials each case and each control is missing. Not recorded
    /// when the stopping rule isn't.
    pub fn missing(&self) -> Recorded<Missing> {
        let had = self.had();
        self.by_stopping_rule(|stopping| Missing {
            cases: self.cases_lack(stopping, &had),
            controls: self.controls_lack(stopping, &had),
        })
    }

    fn by_stopping_rule<T>(&self, answer: impl Fn(Stopping) -> T) -> Recorded<T> {
        match self.run.stopping {
            Recorded::Recorded(stopping) => Recorded::Recorded(answer(stopping)),
            Recorded::NotRecorded => Recorded::NotRecorded,
        }
    }

    /// Under `budget`, a spent budget is what ends every case.
    fn ended_as_planned(&self, stopping: Stopping) -> bool {
        let is_spent = self.end.as_ref().is_some_and(|end| end.why == Why::Budget);
        is_spent && matches!(stopping, Stopping::Budget { .. })
    }

    fn cases_lack(&self, stopping: Stopping, had: &BTreeMap<&str, Had>) -> Vec<CaseLacks> {
        let selected = self.run.cases.iter().filter(|case| case.selected);
        let lacks = selected.map(|case| CaseLacks {
            case: case.id.clone(),
            trials: match self.ended_as_planned(stopping) {
                true => 0,
                false => lacks(stopping, &had_by(had, &case.id)),
            },
        });
        lacks.collect()
    }

    fn controls_lack(&self, stopping: Stopping, had: &BTreeMap<&str, Had>) -> Vec<ControlLacks> {
        let of_control = |(position, control): (u64, &RunControl)| {
            let played = control.played().into_iter();
            let lacks = played.map(|(case, covers)| ControlLacks {
                control: position,
                case: case.clone(),
                trials: match self.ended_as_planned(stopping) {
                    true => 0,
                    false => {
                        let has_had = self.trials_for(PlayedFor::Control(position), case);
                        control_needs(stopping, had, covers).saturating_sub(has_had)
                    }
                },
            });
            lacks.collect::<Vec<_>>()
        };
        (1..).zip(&self.run.controls).flat_map(of_control).collect()
    }

    /// How many trials were made of a case for this reason.
    pub(crate) fn trials_for(&self, played_for: PlayedFor, case: &str) -> u64 {
        let is_it = |it: &&Trial| it.played_for == played_for && it.case == case;
        self.trials.iter().filter(is_it).count() as u64
    }

    /// What each case has had. One with no trial isn't in it.
    pub(crate) fn had(&self) -> BTreeMap<&str, Had> {
        // A score that was left out doesn't count in the outcome of its trial.
        let is_fail = |it: &&TrialScore| it.score == Score::Fail && it.left_out.is_none();
        let failed = self.scores.iter().filter(is_fail).map(|it| it.trial);
        let failed: BTreeSet<u64> = failed.collect();
        let mut had: BTreeMap<&str, Had> = BTreeMap::new();
        for trial in &self.trials {
            if trial.played_for == PlayedFor::Eval {
                let had = had.entry(&trial.case).or_default();
                had.all += 1;
                had.counted += u64::from(trial.status != TrialStatus::SetAside);
                had.has_failed |= failed.contains(&trial.number);
            }
        }
        had
    }
}

pub(crate) fn had_by(had: &BTreeMap<&str, Had>, case: &str) -> Had {
    had.get(case).copied().unwrap_or_default()
}

/// A control needs as many trials as the case it covers that needs most.
fn control_needs(stopping: Stopping, had: &BTreeMap<&str, Had>, covers: &[String]) -> u64 {
    let needs = |case: &String| {
        let had = had_by(had, case);
        had.counted.saturating_add(lacks(stopping, &had))
    };
    covers.iter().map(needs).max().unwrap_or_default()
}

/// The trials that a case still lacks when nothing but the rule decides.
fn lacks(stopping: Stopping, had: &Had) -> u64 {
    match stopping {
        Stopping::Fixed { trials_per_case } | Stopping::Budget { trials_per_case } => {
            trials_per_case.saturating_sub(had.all)
        }
        Stopping::FirstSuccess { .. } if had.has_failed => 0,
        Stopping::FirstSuccess { trials_per_case } => trials_per_case.saturating_sub(had.all),
        // One that has used up its spare trials still lacks these.
        Stopping::UntilReached { reached_trials, .. } => reached_trials.saturating_sub(had.counted),
    }
}
