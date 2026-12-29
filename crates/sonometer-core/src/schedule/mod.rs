//! What a run does, by its definition and by what has happened so far.

mod next;
mod scores;

pub use crate::project::{About, Entry};
use crate::records::{PlayedFor, Stopping};
use crate::repository::{DataFile, Definitions, Folder, about_eval};
pub use next::{Step, next};
pub use scores::{Verdict, reference, score, verdict, went_wrong};
use std::collections::BTreeMap;

/// The most trials that a run may make of one case for one reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Most {
    /// As in the record of such a trial.
    pub case: String,
    pub played_for: PlayedFor,
    /// The cases that such a trial is scored for.
    pub scored_for: Vec<String>,
    pub trials: u64,
}

/// What a run of the eval with this full id is about, or `None` when a part of
/// it can't be read. It doesn't look for every problem: only an eval in which
/// `check_repository`, with the same `root` and `found`, finds none may be run.
pub fn about(
    root: &Folder<Definitions>,
    found: &BTreeMap<String, DataFile>,
    eval: &str,
) -> Option<About> {
    about_eval(root, found, eval, crate::project::about)?
}

/// The selected cases, the reference cases that aren't selected, and what is
/// played for the controls.
pub fn most(about: &About) -> Vec<Most> {
    let (own, compared) = trials(about.stopping);
    let cases = about.cases.iter().map(|case| match case.selected {
        true => Most {
            case: case.id.clone(),
            played_for: PlayedFor::Eval,
            scored_for: vec![case.id.clone()],
            trials: own,
        },
        false => Most {
            case: case.id.clone(),
            played_for: PlayedFor::Reference,
            scored_for: Vec::new(),
            trials: compared,
        },
    });
    let controls = (1..).zip(&about.controls).flat_map(|(position, control)| {
        // One that covers no case is never compared with anything.
        let played = control.played().into_iter();
        let played = played.filter(|(_, covers)| !covers.is_empty());
        played.map(move |(case, scored_for)| Most {
            case: case.clone(),
            played_for: PlayedFor::Control(position),
            scored_for: scored_for.to_vec(),
            trials: compared,
        })
    });
    cases.chain(controls).collect()
}

/// The most trials of a selected case, and of one that is only compared with:
/// a control's or a reference case that isn't selected.
fn trials(stopping: Stopping) -> (u64, u64) {
    match stopping {
        Stopping::Fixed { trials_per_case }
        | Stopping::Budget { trials_per_case }
        | Stopping::FirstSuccess { trials_per_case } => (trials_per_case, trials_per_case),
        Stopping::UntilReached {
            reached_trials,
            spare_trials,
        } => (reached_trials.saturating_add(spare_trials), reached_trials),
    }
}
