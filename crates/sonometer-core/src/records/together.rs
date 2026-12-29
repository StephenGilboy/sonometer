//! Whether records belong together. A line that was lost or changed would
//! otherwise change a rate without a word.

use super::{
    Call, CameBack, JudgeValidation, PlayedFor, Recorded, Records, Run, RunCase, RunControl,
    Stopping, Trial, TrialScore, TrialStatus, Within, status,
};
use crate::catalogue::Control;
use crate::repository::{Change, Exception};

impl Run {
    /// Every number of a run that may have a fraction.
    pub(super) fn amounts(&self) -> impl Iterator<Item = f64> {
        let width = |exception: &Exception| match exception.change {
            Change::Threshold { value, .. } => Some(value),
            Change::DoesNotApply => None,
        };
        let widths = self.exceptions.iter().filter_map(width);
        widths.chain([self.budget.amount])
    }

    pub(crate) fn case(&self, id: &str) -> Option<&RunCase> {
        self.cases.iter().find(|case| case.id == id)
    }

    pub(crate) fn control(&self, position: u64) -> Option<&RunControl> {
        self.controls.get(index(position)?)
    }

    fn selects(&self, id: &str) -> bool {
        self.case(id).is_some_and(|case| case.selected)
    }

    /// Whether the budget and the stopping rule let a trial start, and what the
    /// run says of its cases fits together.
    pub(super) fn is_consistent(&self) -> bool {
        let is_reference = |id: &String| self.case(id).is_some_and(|case| case.reference);
        let is_case_sound = |(index, case): (usize, &RunCase)| {
            let is_first = self.cases[..index].iter().all(|it| it.id != case.id);
            let mut references = case
                .assertions
                .iter()
                .filter_map(|it| it.reference.as_ref());
            is_first
                && (case.selected || case.reference)
                && case.selected != case.assertions.is_empty()
                && references.all(is_reference)
        };
        let is_control_sound = |control: &RunControl| {
            (control.kind == Control::Named) == control.case.is_some()
                && (1..)
                    .zip(&control.covers)
                    .all(|(next, id)| self.selects(id) && !control.covers[next..].contains(id))
                && match control.kind {
                    Control::Generated => {
                        control.made.len() == control.covers.len()
                            && control
                                .covers
                                .iter()
                                .all(|id| control.made.contains_key(id))
                    }
                    Control::Named | Control::Argued => control.made.is_empty(),
                }
        };
        let needs_a_trial = match self.stopping {
            Recorded::Recorded(
                Stopping::Fixed { trials_per_case }
                | Stopping::Budget { trials_per_case }
                | Stopping::FirstSuccess { trials_per_case },
            ) => trials_per_case > 0,
            Recorded::Recorded(Stopping::UntilReached { reached_trials, .. }) => reached_trials > 0,
            Recorded::NotRecorded => true,
        };
        needs_a_trial
            && self.budget.amount > 0.0
            && self.cases.iter().enumerate().all(is_case_sound)
            && self.controls.iter().all(is_control_sound)
    }

    /// The cases that a trial is scored for, or `None` when the run has no such
    /// trial.
    pub(crate) fn scored_for<'a>(&'a self, trial: &'a Trial) -> Option<Vec<&'a str>> {
        let own = trial.case.as_str();
        match trial.played_for {
            PlayedFor::Eval => self.selects(own).then(|| vec![own]),
            PlayedFor::Reference => {
                let case = self.case(own)?;
                (!case.selected).then(Vec::new)
            }
            PlayedFor::Control(position) => {
                let control = self.control(position)?;
                let covers: Vec<&str> = control.covers.iter().map(String::as_str).collect();
                match control.kind {
                    Control::Named => (control.case.as_deref() == Some(own)).then_some(covers),
                    Control::Generated => covers.contains(&own).then(|| vec![own]),
                    // Nothing is played for it.
                    Control::Argued => None,
                }
            }
        }
    }
}

impl Records {
    pub(super) fn takes_call(&self, call: &Call) -> bool {
        let has_sound_tokens = match &call.tokens {
            Recorded::Recorded(tokens) => {
                // The budget believes no other report either, and a cost of
                // nothing would come out of it.
                let is_part = |cached: u64| cached <= tokens.input;
                call.came_back != CameBack::NotTaken
                    && tokens.input > 0
                    && tokens.input.checked_add(tokens.output).is_some()
                    && !matches!(tokens.cached_input, Recorded::Recorded(cached) if !is_part(cached))
            }
            Recorded::NotRecorded => true,
        };
        let is_for_something = match call.within {
            // The trial that is open. Its own record comes after its calls.
            Within::Turn { trial, turn } => index(trial) == Some(self.trials.len()) && turn > 0,
            Within::Judging { trial } => self.trial(trial).is_some(),
            Within::Validation { entry } => self.has_entry(entry),
        };
        has_sound_tokens && is_for_something
    }

    pub(super) fn takes_trial(&self, trial: &Trial) -> bool {
        let has_its_status = match self.run.stopping {
            Recorded::Recorded(stopping) => {
                let (played_for, ended) = (trial.played_for, trial.ended);
                trial.status == status(stopping, played_for, ended, &trial.looked_for)
            }
            Recorded::NotRecorded => true,
        };
        let looks_for_its_own = |cases: Vec<&str>| {
            let mut looked_for = trial.looked_for.iter();
            looked_for.all(|it| cases.contains(&it.case.as_str()))
        };
        index(trial.number) == Some(self.trials.len())
            && has_its_status
            && self.run.scored_for(trial).is_some_and(looks_for_its_own)
    }

    pub(super) fn takes_score(&self, score: &TrialScore) -> bool {
        let due = self.trial(score.trial).map(|trial| self.due(trial));
        due.is_some_and(|due| due.contains(&(&score.case, &score.assertion)))
            && !self.has_score(score.trial, &score.case, &score.assertion)
    }

    pub(super) fn takes_judge_validation(&self, validation: &JudgeValidation) -> bool {
        let is_first = |it: &JudgeValidation| it.entry != validation.entry;
        let (right, verdict) = (validation.right.clone(), validation.verdict.clone());
        self.has_entry(validation.entry)
            && self.judge_validations.iter().all(is_first)
            && *validation == JudgeValidation::new(validation.entry, right, verdict)
    }

    /// Whether each trial that had a call was recorded. A run that has ended says
    /// how its last one ended.
    pub(super) fn has_no_open_trial(&self) -> bool {
        self.calls.iter().all(|call| match call.within {
            Within::Turn { trial, .. } => self.trial(trial).is_some(),
            Within::Judging { .. } | Within::Validation { .. } => true,
        })
    }

    /// Whether every trial has all its scores. A run that has ended does.
    pub(super) fn has_every_score(&self) -> bool {
        self.trials.iter().all(|trial| {
            let mut due = self.due(trial).into_iter();
            due.all(|(case, assertion)| self.has_score(trial.number, case, assertion))
        })
    }

    pub(crate) fn trial(&self, number: u64) -> Option<&Trial> {
        self.trials.get(index(number)?)
    }

    fn has_entry(&self, number: u64) -> bool {
        index(number).is_some_and(|index| index < self.run.validation.len())
    }

    /// Each score that a trial gets, by its case and assertion.
    pub(crate) fn due<'a>(&'a self, trial: &'a Trial) -> Vec<(&'a str, &'a str)> {
        if trial.status == TrialStatus::SetAside {
            return Vec::new();
        }
        let cases = self.run.scored_for(trial).unwrap_or_default().into_iter();
        let of_case = |id| {
            let assertions = self.run.case(id).map(|case| &case.assertions);
            let names = assertions.into_iter().flatten().map(|it| it.name.as_str());
            names.map(move |name| (id, name))
        };
        cases.flat_map(of_case).collect()
    }

    fn has_score(&self, trial: u64, case: &str, assertion: &str) -> bool {
        let is_it =
            |it: &TrialScore| it.trial == trial && it.case == case && it.assertion == assertion;
        self.scores.iter().any(is_it)
    }
}

/// The place in a list of what is counted from 1.
fn index(number: u64) -> Option<usize> {
    usize::try_from(number).ok()?.checked_sub(1)
}
