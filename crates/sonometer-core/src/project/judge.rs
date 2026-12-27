//! `[eval.judge]`: what a judge is tested with.

use crate::fields::{Field, Kind, Place, Table, check_fields, check_unknown, optional};
use crate::finding::Finding;

pub const JUDGE: Field = optional(
    "judge",
    Kind::Table,
    "Write [eval.judge] on a line of its own, with `validation_set` below it.",
);

/// A judged eval with none belongs to the check `scorer_tested`.
const VALIDATION_SET: Field = optional(
    "validation_set",
    Kind::ValidationSet,
    "Write the path of the validation set, starting from the repository's root, or `private:` and the name of a private one.",
);

pub fn check(place: &Place, judge: &Table) -> Vec<Finding> {
    [
        check_fields(place, judge, &[VALIDATION_SET], |_| None),
        check_unknown(place, judge, &[VALIDATION_SET.name]),
    ]
    .concat()
}
