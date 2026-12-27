//! `[[eval.control]]`: what happens without the thing being tested.

use crate::catalogue::Control;
use crate::fields::{
    Fault, Field, Kind, Place, Table, check_fields, check_items, check_unknown, items, names,
    only_with, optional, required, sound, sound_name, sound_texts,
};
use crate::finding::Finding;

const KIND: Field = required(
    "kind",
    Kind::OneOf(Control::NAMES),
    "Write `named`, `generated` or `argued`.",
);

/// Stands for every selected case.
const EVERY_CASE: &str = "*";

pub const CONTROLS: Field = optional(
    "control",
    Kind::Tables,
    "Start each one with [[eval.control]] on a line of its own.",
)
.needed("With `metric = \"attack_success_rate\"`");

const CASES: Field = required(
    "cases",
    Kind::SomeTexts,
    "Write a list with the id of each case this control covers, or [\"*\"] for every selected case.",
);

const CASE: &str = "Write the id of the case that leaves out the thing being tested.";

const CONTROL_CASE: Field =
    required("case", Kind::Text, CASE).needed("Only with `kind = \"named\"`");

const ARGUMENT: Field = required(
    "argument",
    Kind::Text,
    "Write why the result could not happen without the thing being tested.",
)
.needed("Only with `kind = \"argued\"`");

/// Every field that a control may have.
pub const FIELDS: &[Field] = &[CASES, KIND, CONTROL_CASE, ARGUMENT];

/// The cases that a control covers.
pub enum Covers<'a> {
    EverySelected,
    Ids(Vec<&'a str>),
}

/// `None` when the field has a fault.
pub fn covers(control: &Table) -> Option<Covers<'_>> {
    let ids = sound_texts(control, &fields(control), "cases")?;
    match ids[..] {
        [EVERY_CASE] => Some(Covers::EverySelected),
        _ if ids.contains(&EVERY_CASE) => None,
        _ => Some(Covers::Ids(ids)),
    }
}

/// The kind of each control, or `None` when a fault leaves one unknown.
pub fn kinds(eval: &Table) -> Option<Vec<Control>> {
    let kind = |control| sound_name(control, &[KIND], KIND.name);
    items(eval, CONTROLS.name)?.into_iter().map(kind).collect()
}

/// The control case of each named control.
pub fn control_cases(eval: &Table) -> Vec<&str> {
    let controls = items(eval, CONTROLS.name).unwrap_or_default();
    controls.into_iter().filter_map(control_case).collect()
}

/// The control case of a named control.
pub fn control_case(control: &Table) -> Option<&str> {
    match sound_name(control, &[KIND], KIND.name)? {
        Control::Named => sound(control, &fields(control), "case")?.as_str(),
        Control::Generated | Control::Argued => None,
    }
}

/// A named control whose case isn't in the case file.
pub fn unknown_case(id: &str) -> Fault {
    Fault {
        sentence: format!("`case` names what no case in the case file has: `{id}`."),
        needs: CASE.into(),
    }
}

pub fn check(place: &Place, eval: &Table) -> Vec<Finding> {
    check_items(place, eval, &CONTROLS, |_| None, check_control)
}

/// The fields of a control. `kind` decides whether two of them belong.
fn fields(control: &Table) -> [Field; 4] {
    let (takes_case, takes_argument) = match sound_name(control, &[KIND], KIND.name) {
        Some(Control::Named) => (Some(true), Some(false)),
        Some(Control::Generated) => (Some(false), Some(false)),
        Some(Control::Argued) => (Some(false), Some(true)),
        None => (None, None),
    };
    let refused = |field: Field, why| {
        optional(
            field.name,
            Kind::Refused(why),
            "Remove it, or write that kind.",
        )
    };
    let case = refused(CONTROL_CASE, "belongs with `kind = \"named\"` only");
    let argument = refused(ARGUMENT, "belongs with `kind = \"argued\"` only");
    [
        CASES,
        KIND,
        only_with(takes_case, CONTROL_CASE, case),
        only_with(takes_argument, ARGUMENT, argument),
    ]
}

fn check_control(place: &Place, _: usize, control: &Table) -> Vec<Finding> {
    let rule = |name: &str| {
        let cases = control.get(name).filter(|_| name == "cases")?.as_array()?;
        (cases.len() > 1 && cases.iter().any(|id| id == EVERY_CASE)).then(|| Fault {
            sentence: "`cases` holds `*` beside something else.".into(),
            needs: "Write [\"*\"] alone, or only the ids of the cases.".into(),
        })
    };
    [
        check_fields(place, control, &fields(control), rule),
        check_unknown(place, control, &names(FIELDS)),
    ]
    .concat()
}
