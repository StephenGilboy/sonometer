//! Which trials are set aside, when a case has had enough, and how many trials
//! are missing. It is worked out from the records alone, because the
//! definition may have changed since.

use super::{
    LookedFor, PlayedFor, Recorded, Records, RunControl, Stopping, Trial, TrialStatus, Why,
};
use crate::catalogue::{Control, Score};
use crate::scoring::Ended;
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
struct Had {
    all: u64,
    /// Those that weren't set aside.
    counted: u64,
    has_failed: bool,
}

impl Records {
    /// Whether a selected case gets no more trials.
    pub fn has_had_enough(&self, case: &str) -> Recorded<bool> {
        let had = self.had(case);
        self.by_stopping_rule(|stopping| match stopping {
            Stopping::UntilReached {
                reached_trials,
                spare_trials,
            } => {
                had.counted >= reached_trials
                    || had.all >= reached_trials.saturating_add(spare_trials)
            }
            _ => lacks(stopping, &had) == 0,
        })
    }

    /// How many trials each case and each control is missing. Not recorded
    /// when the stopping rule isn't.
    pub fn missing(&self) -> Recorded<Missing> {
        self.by_stopping_rule(|stopping| Missing {
            cases: self.cases_lack(stopping),
            controls: self.controls_lack(stopping),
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

    fn missing_of(&self, stopping: Stopping, had: &Had) -> u64 {
        match self.ended_as_planned(stopping) {
            true => 0,
            false => lacks(stopping, had),
        }
    }

    fn cases_lack(&self, stopping: Stopping) -> Vec<CaseLacks> {
        let selected = self.run.cases.iter().filter(|case| case.selected);
        let lacks = selected.map(|case| CaseLacks {
            case: case.id.clone(),
            trials: self.missing_of(stopping, &self.had(&case.id)),
        });
        lacks.collect()
    }

    fn controls_lack(&self, stopping: Stopping) -> Vec<ControlLacks> {
        let of_control = |(position, control): (u64, &RunControl)| {
            let played: Vec<(&String, &[String])> = match control.kind {
                Control::Named => {
                    let case = control.case.iter();
                    case.map(|case| (case, &control.covers[..])).collect()
                }
                Control::Generated => {
                    let covers = control.covers.iter();
                    covers.map(|case| (case, slice::from_ref(case))).collect()
                }
                Control::Argued => Vec::new(),
            };
            let lacks = move |(case, covers): (&String, &[String])| ControlLacks {
                control: position,
                case: case.clone(),
                trials: self.control_lacks(stopping, position, case, covers),
            };
            played.into_iter().map(lacks).collect::<Vec<_>>()
        };
        (1..).zip(&self.run.controls).flat_map(of_control).collect()
    }

    /// A control needs as many trials as the case it covers that needs most.
    fn control_lacks(
        &self,
        stopping: Stopping,
        position: u64,
        case: &str,
        covers: &[String],
    ) -> u64 {
        if self.ended_as_planned(stopping) {
            return 0;
        }
        let needs = |case: &String| {
            let had = self.had(case);
            had.counted.saturating_add(lacks(stopping, &had))
        };
        let most = covers.iter().map(needs).max().unwrap_or_default();
        let is_its = |it: &&Trial| it.played_for == PlayedFor::Control(position) && it.case == case;
        most.saturating_sub(self.trials.iter().filter(is_its).count() as u64)
    }

    fn had(&self, case: &str) -> Had {
        let is_own = |it: &&Trial| it.played_for == PlayedFor::Eval && it.case == case;
        let own: Vec<_> = self.trials.iter().filter(is_own).collect();
        let is_counted = |it: &&&Trial| it.status != TrialStatus::SetAside;
        // A score that was left out doesn't count in the outcome of its trial.
        let has_failed = self.scores.iter().any(|score| {
            let is_own = own.iter().any(|trial| trial.number == score.trial);
            is_own && score.score == Score::Fail && score.left_out.is_none()
        });
        Had {
            all: own.len() as u64,
            counted: own.iter().filter(is_counted).count() as u64,
            has_failed,
        }
    }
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
