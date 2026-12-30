//! What a trial came to, for the line that a person sees while a run goes on.

use crate::answer::{cut_off_sentence, was_cut_off};
use crate::budget::Budget;
use crate::catalogue::{Control, Score};
use crate::records::{PlayedFor, Records, Trial, TrialScore, TrialStatus, Unit};
use crate::results::outcomes;
use crate::scoring::Ended;
use serde::Serialize;
use ts_rs::TS;

/// A trial that is over.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct TrialEnded {
    pub number: u64,
    /// What stands before the case, such as `case` or `control for case`.
    pub what: String,
    pub case: String,
    /// `pass`, `fail`, or another word or two and the reason.
    pub came_to: String,
    /// What else a person has to know of it.
    pub also: Option<String>,
    /// Only in a live run.
    pub left: Option<Left>,
}

/// What is left of a budget, in its own unit.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Left {
    pub amount: f64,
    pub unit: Unit,
    /// Whether what counts as spent is more than the budget.
    pub may_be_passed: bool,
}

impl Left {
    pub(super) fn of(budget: &Budget, unit: Unit) -> Self {
        let left = budget.left();
        Self {
            amount: left.unwrap_or(0.0),
            unit,
            may_be_passed: left.is_none(),
        }
    }
}

/// After so many entries of the validation set, a person hears of it.
const EVERY: u64 = 10;

pub(super) fn test_begins(records: &Records) -> Option<String> {
    let count = records.run.validation.len();
    // There is an entry for each verdict, so there is never only one.
    (count > 0).then(|| {
        format!("The judge is tested first, on the {count} entries of its validation set.")
    })
}

/// What the test of the judge has come to, now and then and at its end.
pub(super) fn tested(records: &Records) -> Option<String> {
    let all = records.run.validation.len();
    let done = &records.judge_validations;
    if done.len() < all {
        let is_told = done.last()?.entry.is_multiple_of(EVERY);
        return is_told.then(|| format!("The judge's test: {} of {all} entries.", done.len()));
    }
    let missed: Vec<_> = done.iter().filter(|it| !it.agrees).collect();
    let cut_off = missed.iter().filter(|it| was_cut_off(records, it)).count();
    let sentence = cut_off_sentence(cut_off, missed.len());
    let missed = match missed.len() {
        0 => "none".into(),
        some => some.to_string(),
    };
    Some(format!(
        "The judge's test is over. It missed {missed} of the {all} entries.{sentence}"
    ))
}

pub(super) fn ended(
    records: &Records,
    trial: &Trial,
    also: Option<String>,
    left: Option<Left>,
) -> TrialEnded {
    TrialEnded {
        number: trial.number,
        what: what(records, trial).into(),
        case: trial.case.clone(),
        came_to: came_to(records, trial),
        also,
        left,
    }
}

fn what(records: &Records, trial: &Trial) -> &'static str {
    match trial.played_for {
        PlayedFor::Eval => "case",
        PlayedFor::Reference => "reference case",
        PlayedFor::Control(position) => {
            let mut controls = (1..).zip(&records.run.controls);
            let its = controls.find(|(at, _)| *at == position);
            // One that was generated has the id of its case.
            match its.map(|(_, control)| control.kind) {
                Some(Control::Generated) => "control for case",
                _ => "control case",
            }
        }
    }
}

fn came_to(records: &Records, trial: &Trial) -> String {
    let is_whole = trial.ended == Ended::Finished;
    if trial.status == TrialStatus::SetAside {
        let why = match is_whole {
            true => "The text of the case never reached the target.",
            false => trial.reason.as_str(),
        };
        return format!("set aside. {why}");
    }
    if !is_whole {
        return format!("incomplete. {}", trial.reason);
    }
    let cases = records.run.scored_for(trial).unwrap_or_default();
    let of_case = |(case, outcome)| Came::of(records, trial, case, outcome);
    let all: Vec<Came> = cases
        .into_iter()
        .zip(outcomes(records, trial))
        .map(of_case)
        .collect();
    // It is only played for its figure.
    let Some(first) = all.first() else {
        return "finished".into();
    };
    if all.iter().any(|came| came.word() != first.word()) {
        return each(&all);
    }
    match first {
        Came::Passed => "pass".into(),
        Came::Failed => "fail".into(),
        Came::Incomplete(reason) => format!("incomplete. {reason}"),
        Came::Waits => "finished, and its cost is scored later".into(),
        Came::NoOutcome => "no outcome, because nothing in it could be scored".into(),
    }
}

/// What a trial came to for one of the cases that it is scored for.
enum Came<'a> {
    Passed,
    Failed,
    /// With the reason of the first score that is.
    Incomplete(&'a str),
    /// For the trials of a reference case.
    Waits,
    NoOutcome,
}

impl<'a> Came<'a> {
    fn of(records: &'a Records, trial: &Trial, case: &str, outcome: Option<Score>) -> Self {
        let is_why = |it: &&TrialScore| {
            (it.trial, it.case.as_str()) == (trial.number, case)
                && it.score == Score::Incomplete
                && it.left_out.is_none()
        };
        match outcome {
            Some(Score::Pass) => Self::Passed,
            Some(Score::Fail) => Self::Failed,
            // Everything but a cost is scored before another trial is played.
            Some(Score::Incomplete) => match records.scores.iter().find(is_why) {
                Some(score) => Self::Incomplete(&score.reason),
                None => Self::Waits,
            },
            None => Self::NoOutcome,
        }
    }

    /// What stands after a number of cases.
    fn word(&self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Incomplete(_) => "incomplete",
            Self::Waits => "with a cost that is scored later",
            Self::NoOutcome => "with no outcome",
        }
    }
}

/// How many of the cases that a control covers came to what.
fn each(all: &[Came]) -> String {
    let kinds = [
        Came::Passed,
        Came::Failed,
        Came::Incomplete(""),
        Came::Waits,
        Came::NoOutcome,
    ];
    let of_one = |kind: Came| {
        let count = all.iter().filter(|it| it.word() == kind.word()).count();
        (count > 0).then(|| format!("{count} {}", kind.word()))
    };
    let parts: Vec<String> = kinds.into_iter().filter_map(of_one).collect();
    parts.join(", ")
}
