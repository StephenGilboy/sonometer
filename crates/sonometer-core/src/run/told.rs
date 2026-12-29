//! What a trial came to, for the line that a person sees while a run goes on.

use crate::catalogue::{Control, Score};
use crate::records::{PlayedFor, Records, Trial, TrialScore, TrialStatus};
use crate::results::outcomes;
use crate::scoring::Ended;
use serde::Serialize;
use ts_rs::TS;

/// A trial that is over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct TrialEnded {
    pub number: u64,
    /// What stands before the case, such as `case` or `control for case`.
    pub what: String,
    pub case: String,
    /// `pass`, `fail`, or another word or two and the reason.
    pub came_to: String,
}

pub(super) fn ended(records: &Records, trial: &Trial) -> TrialEnded {
    TrialEnded {
        number: trial.number,
        what: what(records, trial).into(),
        case: trial.case.clone(),
        came_to: came_to(records, trial),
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
    let outcomes = outcomes(records, trial);
    // It is only played for its figure.
    let Some(first) = outcomes.first() else {
        return "finished".into();
    };
    if outcomes.iter().any(|outcome| outcome != first) {
        return each(&outcomes);
    }
    match first {
        Some(Score::Pass) => "pass".into(),
        Some(Score::Fail) => "fail".into(),
        Some(Score::Incomplete) => {
            let is_why = |it: &&TrialScore| {
                it.trial == trial.number && it.score == Score::Incomplete && it.left_out.is_none()
            };
            match records.scores.iter().find(is_why) {
                Some(score) => format!("incomplete. {}", score.reason),
                // Everything else is scored before another trial is played.
                None => "finished, and its cost is scored later".into(),
            }
        }
        None => "no outcome, because nothing in it could be scored".into(),
    }
}

/// How many of the cases that a control covers came to what.
fn each(outcomes: &[Option<Score>]) -> String {
    let kinds = [
        (Some(Score::Pass), "passed"),
        (Some(Score::Fail), "failed"),
        (Some(Score::Incomplete), "incomplete"),
        (None, "with no outcome"),
    ];
    let of_one = |(kind, name): (Option<Score>, &str)| {
        let count = outcomes.iter().filter(|outcome| **outcome == kind).count();
        (count > 0).then(|| format!("{count} {name}"))
    };
    let parts: Vec<String> = kinds.into_iter().filter_map(of_one).collect();
    parts.join(", ")
}
