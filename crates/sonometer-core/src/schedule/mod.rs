//! What a run does, by its definition and by what has happened so far.

mod next;
mod scores;

pub use crate::project::{About, Entry, Judging, Questions, Tested};
use crate::records::{PlayedFor, Stopping};
use crate::repository::{DataFile, Definitions, Folder, about_eval};
use crate::scoring::Filled;
pub use next::{Step, is_cut_short, next};
pub use scores::{Verdict, has_worked, reference, score, verdict, went_wrong};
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

/// The assertions of every selected case, by the case's id and the assertion's
/// name, with their inputs filled in. A verdict that somebody else gives is
/// still to come, and so is a reference figure. `None` as in `about`.
pub fn filled(
    root: &Folder<Definitions>,
    found: &BTreeMap<String, DataFile>,
    eval: &str,
) -> Option<BTreeMap<(String, String), Filled>> {
    about_eval(root, found, eval, crate::project::filled)?
}

/// What the judge is asked in a run. `own` has the question of each assertion
/// that the repository holds itself, as the adapter gives it. `None` as in
/// `about`, and when a question lacks an input or isn't there.
pub fn questions(
    root: &Folder<Definitions>,
    found: &BTreeMap<String, DataFile>,
    eval: &str,
    own: &BTreeMap<String, String>,
) -> Option<Questions> {
    about_eval(root, found, eval, |eval, known| {
        crate::project::questions(eval, known, own)
    })?
}

/// The selected cases, the reference cases that aren't selected, and what is
/// played for the controls.
pub fn most(about: &About) -> Vec<Most> {
    let own = most_of_its_own(about.stopping);
    let compared = about.stopping.trials_to_compare_with();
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

/// The most trials of a selected case.
fn most_of_its_own(stopping: Stopping) -> u64 {
    match stopping {
        Stopping::UntilReached {
            reached_trials,
            spare_trials,
        } => reached_trials.saturating_add(spare_trials),
        other => other.trials_to_compare_with(),
    }
}
