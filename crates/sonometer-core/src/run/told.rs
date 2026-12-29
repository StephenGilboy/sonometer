//! What a trial came to, for the line that a person sees while a run goes on.

use crate::catalogue::Score;
use crate::records::{PlayedFor, Records, Trial, TrialScore, TrialStatus};
use crate::results::outcome;
use crate::scoring::Ended;
use serde::Serialize;
use ts_rs::TS;

/// A trial that is over.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct TrialEnded {
    pub number: u64,
    pub case: String,
    /// `pass`, `fail`, or another word or two and the reason.
    pub came_to: String,
}

pub(super) fn ended(records: &Records, trial: &Trial) -> TrialEnded {
    TrialEnded {
        number: trial.number,
        case: trial.case.clone(),
        came_to: came_to(records, trial),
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
    if trial.played_for != PlayedFor::Eval {
        return "finished".into();
    }
    match outcome(records, trial) {
        Some(Score::Pass) => "pass".into(),
        Some(Score::Fail) => "fail".into(),
        Some(Score::Incomplete) => {
            let is_why = |it: &&TrialScore| {
                it.trial == trial.number && it.score == Score::Incomplete && it.left_out.is_none()
            };
            match records.scores.iter().find(is_why) {
                Some(score) => format!("incomplete. {}", score.reason),
                None => "incomplete".into(),
            }
        }
        None => "no outcome, because nothing in it could be scored".into(),
    }
}
