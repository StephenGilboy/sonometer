//! `requirements.toml`: what the system must do or must never do.

use crate::fields::{
    Fault, Field, Kind, Place, Table, check_fields, check_items, check_unknown, items,
    may_be_misspelt, required, sound,
};
use crate::finding::Finding;
use std::collections::BTreeSet;

const REQUIREMENT: &[Field] = &[
    required(
        "id",
        Kind::Text,
        "Write the name this repository gives the requirement, such as `R1`.",
    ),
    required(
        "text",
        Kind::Text,
        "Write one sentence that says what the system must do or must never do.",
    ),
    required(
        "source",
        Kind::Text,
        "Write the path or link that this requirement comes from.",
    ),
];

/// The fields at the top of the file.
const TOP: &[&str] = &["requirement"];

pub fn check(file: &str, table: &Table) -> Vec<Finding> {
    let top = Place::top(file);
    let known: Vec<&str> = REQUIREMENT.iter().map(|field| field.name).collect();
    let ids: Vec<Option<&str>> = items(table, "requirement")
        .unwrap_or_default()
        .into_iter()
        .map(id)
        .collect();
    let check_requirement = |place: &Place, index: usize, requirement: &Table| {
        // Every repeat has the same `field`, so only the first one is reported.
        let uses_before = ids[..index].iter().filter(|id| **id == ids[index]).count();
        let rule = |name: &str| (name == "id" && uses_before == 1).then(used_twice);
        [
            check_fields(place, requirement, REQUIREMENT, rule),
            check_unknown(place, requirement, &known),
        ]
        .concat()
    };
    [
        check_items(&top, table, "requirement", id, check_requirement),
        check_unknown(&top, table, TOP),
    ]
    .concat()
}

/// Every requirement's id, or `None` when a fault leaves some of them unknown.
pub fn ids(table: &Table) -> Option<BTreeSet<&str>> {
    items(table, "requirement")?.into_iter().map(id).collect()
}

/// The same, each once and in the order of the file. It is `None` too when
/// the whole list may have its name misspelt.
pub fn all_ids(table: &Table) -> Option<Vec<&str>> {
    if may_be_misspelt(table, "requirement", TOP) {
        return None;
    }
    let mut ids = Vec::new();
    for requirement in items(table, "requirement")? {
        let id = id(requirement)?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Some(ids)
}

fn id(requirement: &Table) -> Option<&str> {
    sound(requirement, REQUIREMENT, "id")?.as_str()
}

fn used_twice() -> Fault {
    Fault {
        sentence: "More than one requirement has this `id`.".into(),
        needs: "Give each requirement an `id` of its own.".into(),
    }
}
