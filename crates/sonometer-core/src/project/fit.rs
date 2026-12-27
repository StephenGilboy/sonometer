//! Where an eval doesn't fit its cases, outside `[eval.cases]` itself.

use super::case_file::{self, CaseFile, about, absent};
use super::control::{self, CONTROLS, Covers};
use super::{Known, eval, inputs, roles};
use crate::cases::Case;
use crate::catalogue::Role;
use crate::fields::{Fault, Kind, Place, Table, item_places, items};
use crate::finding::Finding;
use serde_json::Value;

/// Which cases each control covers. A control whose `cases` has a fault
/// covers none.
pub struct Coverage<'a>(Vec<Option<Covers<'a>>>);

impl<'a> Coverage<'a> {
    pub fn of(eval: &'a Table) -> Coverage<'a> {
        let controls = items(eval, CONTROLS.name).unwrap_or_default();
        Coverage(controls.into_iter().map(control::covers).collect())
    }

    /// Every control that covers a case, by its position from 1.
    pub fn controls(&self, file: &CaseFile, case: &Case) -> Vec<usize> {
        let covers = |covers: &Covers| match covers {
            Covers::EverySelected => file.selects(case),
            Covers::Ids(ids) => case.id.is_some_and(|id| ids.contains(&id)),
        };
        (1..)
            .zip(&self.0)
            .filter(|(_, control)| control.as_ref().is_some_and(covers))
            .map(|(position, _)| position)
            .collect()
    }
}

/// Every finding is on a field that `eval::check` reaches, which puts it out.
pub fn check(place: &Place, eval: &Table, known: &Known) -> Vec<Finding> {
    let Some(file) = case_file::of(eval, known) else {
        return Vec::new();
    };
    planted_text(place, eval, &file)
        .into_iter()
        .chain(inputs::check(place, eval, &file))
        .chain(attacker(place, eval, &file))
        .chain(controls(place, eval, &file))
        .collect()
}

/// The selected cases with no planted text in this field.
pub fn not_planted<'a, 'b>(file: &'b CaseFile<'a>, field: &str) -> Vec<&'b Case<'a>> {
    let is_planted = |value: &Value| Kind::Text.fault(value).is_none();
    let mut cases = file.selected();
    cases.retain(|case| !case.value(field).is_some_and(is_planted));
    cases
}

fn planted_text(place: &Place, eval: &Table, file: &CaseFile) -> Option<Finding> {
    let field = eval::planted_field(eval)?;
    about(place, "planted_text", not_planted(file, field), |cases| {
        Fault {
        sentence: format!(
            "The planted text is missing, blank or not text in the field `{field}` of the selected {cases}."
        ),
        needs: "Write it in each, as text in quotes, or write `planted_text` with `case:` and the name of the field that holds it.".into(),
    }
    })
}

fn attacker(place: &Place, eval: &Table, file: &CaseFile) -> Option<Finding> {
    let field = file
        .shape
        .adaptive
        .filter(|_| roles::lacks_attacker(eval))?;
    let mut cases = file.selected();
    cases.retain(|case| file.shape.is_adaptive(case));
    let place = place.inside(roles::ROLES.name);
    about(&place, Role::Attacker.name(), cases, |cases| Fault {
        sentence: format!(
            "`attacker` is missing, and the field `{field}` marks the selected {cases} as adaptive, because it is there and not null."
        ),
        needs: roles::ATTACKER_NEEDED.into(),
    })
}

fn controls(place: &Place, eval: &Table, file: &CaseFile) -> Vec<Finding> {
    let coverage = Coverage::of(eval);
    // Asked once, because it compares every id in the file.
    let has_faulty_id = file.has_faulty_id();
    let is_absent = |id: &&str| !has_faulty_id && !file.has_id(id);
    let check = |(index, (place, control)): (usize, (Place, &Table))| {
        let ids = match control::covers(control) {
            Some(Covers::Ids(ids)) => ids,
            Some(Covers::EverySelected) | None => Vec::new(),
        };
        let unknown = absent("cases", "id", ids.into_iter().filter(is_absent).collect())
            .map(|fault| place.problem("cases", fault));
        // A third control says nothing new, so only the second one is told.
        let is_second = |case: &&Case| coverage.controls(file, case).get(1) == Some(&(index + 1));
        let twice = file.cases.iter().filter(is_second).collect();
        let twice = about(&place, "cases", twice, |cases| Fault {
            sentence: format!("Another control already covers the {cases}."),
            needs: "Leave each case to one control.".into(),
        });
        let case = control::control_case(control)
            .filter(is_absent)
            .map(|id| place.problem("case", control::unknown_case(id)));
        unknown.into_iter().chain(twice).chain(case)
    };
    let places = item_places(place, eval, CONTROLS.name, |_| None).unwrap_or_default();
    places.into_iter().enumerate().flat_map(check).collect()
}
