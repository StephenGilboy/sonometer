//! `exceptions.toml`: changes to validity checks, each for one eval.

use crate::fields::{
    Fault, Field, Kind, Place, Table, check_fields, check_items, check_unknown, items, only_with,
    optional, required, sound, sound_text,
};
use crate::finding::{Check, Finding};
use schemars::JsonSchema;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeSet;
use ts_rs::TS;

/// An exception that counts: approved, and with no fault.
///
/// It is written with the fields it has in the file.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema, TS)]
pub struct Exception {
    /// The eval's full id.
    pub eval: String,
    pub check: Check,
    #[serde(flatten)]
    pub change: Change,
    pub reason: String,
    pub approved_by: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, JsonSchema, TS)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum Change {
    /// The check gives no finding for this eval.
    DoesNotApply,
    /// The check uses another number than its own.
    Threshold { threshold: Threshold, value: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Threshold {
    /// How wide, in points, the interval of `enough` may be and still be fine.
    FineWidth,
}

const DOES_NOT_APPLY: &str = "does_not_apply";
const THRESHOLD: &str = "threshold";
const FINE_WIDTH: &str = "fine_width";

/// The one check that has a width.
const ENOUGH_ONLY: &str = "belongs to the check `enough` only";
const USE_ENOUGH: &str = "Write `check = \"enough\"`, or remove this exception.";

/// An exception as it stands in JSON. Reading it through `change` would let a
/// field pass that nobody knows.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    eval: String,
    check: Check,
    change: String,
    threshold: Option<Threshold>,
    value: Option<f64>,
    reason: String,
    approved_by: String,
}

impl<'de> Deserialize<'de> for Exception {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let it = Written::deserialize(from)?;
        let change = match (it.change.as_str(), it.threshold, it.value) {
            (DOES_NOT_APPLY, None, None) => Change::DoesNotApply,
            (THRESHOLD, Some(threshold), Some(value)) => Change::Threshold { threshold, value },
            _ => return Err(D::Error::custom("the fields of the exception don't fit")),
        };
        Ok(Exception {
            eval: it.eval,
            check: it.check,
            change,
            reason: it.reason,
            approved_by: it.approved_by,
        })
    }
}

const EXCEPTIONS: Field = optional(
    "exception",
    Kind::Tables,
    "Start each one with [[exception]] on a line of its own.",
);

/// The fields of an exception. `change` decides whether two of them belong,
/// so when it has a fault they are not asked for, and a check that has a width
/// refuses neither. With any other check nothing `threshold` could hold would
/// be right, so one that is there is refused, and `value` isn't asked for.
fn fields(exception: &Table) -> [Field; 7] {
    const CHANGE: Field = required(
        "change",
        Kind::OneOf(&[DOES_NOT_APPLY, THRESHOLD]),
        "Write `does_not_apply` or `threshold`.",
    );
    let is_threshold = sound(exception, &[CHANGE], CHANGE.name).map(|change| change == THRESHOLD);
    let has_no_width = has_no_width(exception);
    let with_threshold = |name, kind, needs| {
        only_with(
            is_threshold,
            Field {
                required: !has_no_width,
                ..optional(name, kind, needs)
            },
            optional(
                name,
                Kind::Refused("does not belong with `change = \"does_not_apply\"`"),
                "Remove it, or write `change = \"threshold\"`.",
            ),
        )
    };
    [
        required(
            "eval",
            Kind::FullId,
            "Write the project's slug, a slash and the eval's slug, such as `the-chat/planted-text`.",
        ),
        required(
            "check",
            Kind::ValidityCheck,
            "Write `saw_it`, `happens_anyway`, `scorer_known`, `scorer_tested`, `picked_fairly`, `independent`, `finished` or `enough`.",
        ),
        CHANGE,
        if has_no_width {
            with_threshold("threshold", Kind::Refused(ENOUGH_ONLY), USE_ENOUGH)
        } else {
            with_threshold(
                "threshold",
                Kind::OneOf(&[FINE_WIDTH]),
                "Write `fine_width`.",
            )
        },
        with_threshold(
            "value",
            Kind::Points,
            "Write a width in points, more than 0 and at most 100.",
        ),
        required(
            "reason",
            Kind::Text,
            "Write why this exception is right for the eval.",
        ),
        optional("approved_by", Kind::Approver, NAME_THEM),
    ]
}

const APPROVE: &str = "The Owner approves it by writing their name here.";
const NAME_THEM: &str = "The Owner approves it by writing their name here, not a date or a number.";

/// `evals` holds the full ids that exist, or is `None` when they can't be told.
pub fn check(file: &str, table: &Table, evals: Option<&BTreeSet<String>>) -> Vec<Finding> {
    let top = Place::top(file);
    let targets = targets(table);
    let check = |place: &Place, index: usize, exception: &Table| {
        let place = Place {
            path: place.path.clone(),
            eval: eval(exception),
            ..*place
        };
        check_exception(&place, index, exception, &targets, evals)
    };
    [
        check_items(&top, table, &EXCEPTIONS, |_| None, check),
        check_unknown(&top, table, &[EXCEPTIONS.name]),
    ]
    .concat()
}

pub fn approved(table: &Table, evals: Option<&BTreeSet<String>>) -> Vec<Exception> {
    let targets = targets(table);
    items(table, "exception")
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .filter(|(index, exception)| {
            check_exception(&Place::top(""), *index, exception, &targets, evals).is_empty()
        })
        .filter_map(|(_, exception)| read(exception))
        .collect()
}

/// What an exception changes: a check, for an eval.
type Target = (String, Check);

/// The target of each exception, or `None` when either half has a fault.
fn targets(table: &Table) -> Vec<Option<Target>> {
    let target = |exception| eval(exception).zip(validity_check(exception));
    items(table, "exception")
        .unwrap_or_default()
        .into_iter()
        .map(target)
        .collect()
}

fn eval(exception: &Table) -> Option<String> {
    sound_text(exception, &fields(exception), "eval")
}

fn validity_check(exception: &Table) -> Option<Check> {
    exception.get("check").and_then(Check::validity_check)
}

/// Whether its check is one that a width means nothing to.
fn has_no_width(exception: &Table) -> bool {
    validity_check(exception).is_some_and(|check| check != Check::Enough)
}

fn check_exception(
    place: &Place,
    index: usize,
    exception: &Table,
    targets: &[Option<Target>],
    evals: Option<&BTreeSet<String>>,
) -> Vec<Finding> {
    let fields = fields(exception);
    let known = fields.each_ref().map(|field| field.name);
    let is_threshold = exception.get("change").is_some_and(|it| it == THRESHOLD);
    let target = &targets[index];
    let is_repeat = target.is_some() && targets[..index].contains(target);
    let is_absent = eval(exception)
        .zip(evals)
        .is_some_and(|(eval, evals)| !evals.contains(&eval));
    let rule = |name: &str| match name {
        "eval" if is_absent => Some(Fault {
            sentence: "No project file has this eval.".into(),
            needs: "Correct the id, or remove this exception.".into(),
        }),
        "check" if is_repeat => Some(Fault {
            sentence: "An exception above is for the same eval and check.".into(),
            needs: "Keep one of them, and remove the other.".into(),
        }),
        // One that is there was refused before this is asked.
        "threshold" if is_threshold && has_no_width(exception) => Some(Fault {
            sentence: format!("`threshold` {ENOUGH_ONLY}."),
            needs: USE_ENOUGH.into(),
        }),
        "approved_by" if approver(exception).is_none() => Some(Fault {
            sentence: "This exception is awaiting approval, so it changes nothing.".into(),
            needs: APPROVE.into(),
        }),
        _ => None,
    };
    [
        check_fields(place, exception, &fields, rule),
        check_unknown(place, exception, &known),
    ]
    .concat()
}

fn approver(exception: &Table) -> Option<&str> {
    let name = exception.get("approved_by")?.as_str()?;
    (!name.trim().is_empty()).then_some(name)
}

/// Reads an exception that has no fault.
fn read(exception: &Table) -> Option<Exception> {
    let change = match exception.get("value") {
        Some(value) => Change::Threshold {
            threshold: Threshold::FineWidth,
            value: value.as_f64()?,
        },
        None => Change::DoesNotApply,
    };
    Some(Exception {
        eval: eval(exception)?,
        check: validity_check(exception)?,
        change,
        reason: sound_text(exception, &fields(exception), "reason")?,
        approved_by: approver(exception)?.to_string(),
    })
}
