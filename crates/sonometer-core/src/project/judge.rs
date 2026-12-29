//! `[eval.judge]`: what a judge is tested with.

use super::{Known, files};
use crate::fields::{Field, Kind, Place, Table, check_fields, check_unknown, optional, sound};
use crate::finding::Finding;

pub const JUDGE: Field = optional(
    "judge",
    Kind::Table,
    "Write [eval.judge] on a line of its own, with `validation_set` below it.",
)
.needed("When a judge scores a selected assertion");

/// A judged eval with none belongs to the check `scorer_tested`.
pub const VALIDATION_SET: Field = optional(
    "validation_set",
    Kind::ValidationSet,
    "Write the path of the validation set, starting from the repository's root, or `private:` and the name of a private one.",
)
.needed("When a judge scores a selected assertion");

enum ValidationSet<'a> {
    File(&'a str),
    Private,
}

/// `None` when there is none, or when it has a fault.
fn validation_set(judge: &Table) -> Option<ValidationSet<'_>> {
    let set = sound(judge, &[VALIDATION_SET], VALIDATION_SET.name)?.as_str()?;
    Some(if set.starts_with("private:") {
        ValidationSet::Private
    } else {
        ValidationSet::File(set)
    })
}

/// The validation set's path, when it is a file and has no fault of its own.
pub fn file(judge: &Table) -> Option<&str> {
    match validation_set(judge)? {
        ValidationSet::File(path) => Some(path),
        ValidationSet::Private => None,
    }
}

pub fn is_private(judge: &Table) -> bool {
    matches!(validation_set(judge), Some(ValidationSet::Private))
}

pub fn check(place: &Place, judge: &Table, known: &Known) -> Vec<Finding> {
    let private = is_private(judge).then(|| {
        place.not_known(
            VALIDATION_SET.name,
            "This validation set is private and cannot be read here.",
        )
    });
    let rule = |name: &str| files::fault(name, file(judge)?, known);
    [
        private.into_iter().collect(),
        check_fields(place, judge, &[VALIDATION_SET], rule),
        check_unknown(place, judge, &[VALIDATION_SET.name]),
    ]
    .concat()
}
