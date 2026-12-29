//! The eight validity checks after a run, from its records alone. The
//! definition may have changed since.

pub mod control;
pub mod scored;
pub mod trials;

use super::{CASES, CHECKS, Changes, Place, findings};
use crate::finding::{Check, Finding};
use crate::records::{Records, RunCase};
use crate::repository::{Exception, PROJECTS};
use crate::results::{Counts, Figures};

/// A run beside what was worked out from it.
pub struct Ran<'a> {
    records: &'a Records,
    figures: &'a Figures,
}

impl<'a> Ran<'a> {
    fn selected(&self) -> impl Iterator<Item = &'a RunCase> {
        self.records.run.cases.iter().filter(|case| case.selected)
    }
}

/// One finding from each check, but for the checks that an exception takes away.
/// `figures` are those of the records. `exceptions` holds the ones that count
/// today, for any eval.
pub fn checks_after(
    records: &Records,
    figures: &Figures,
    exceptions: &[Exception],
) -> Vec<Finding> {
    let id = records.run.eval.as_str();
    let (project, slug) = id.split_once('/').unwrap_or((id, id));
    let place = Place {
        id: Some(id),
        file: &format!("{PROJECTS}/{project}.toml"),
        field: &format!("eval.{slug}"),
    };
    let changes = Changes::of(exceptions, place.id);
    let ran = Ran { records, figures };
    let answered = CHECKS
        .iter()
        .map(|(check, field, _, ask)| (*check, *field, ask(&ran)));
    let enough = trials::enough(&ran, changes.width);
    let answered = answered.chain([(Check::Enough, Some(CASES), enough)]);
    findings(&place, &changes, answered)
}

/// The trials that passed or failed.
fn scored_trials(counts: &Counts) -> u64 {
    counts.passed.saturating_add(counts.failed)
}

/// A number with what it counts.
fn many(number: u64, one: &str, more: &str) -> String {
    match number {
        1 => format!("1 {one}"),
        _ => format!("{number} {more}"),
    }
}

fn trials_of(number: u64) -> String {
    many(number, "trial", "trials")
}
