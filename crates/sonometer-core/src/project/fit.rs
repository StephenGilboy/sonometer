//! Where an eval doesn't fit its cases, outside `[eval.cases]` itself.

use super::case_file::{self, CaseFile, about, absent};
use super::control::{self, CONTROLS, Covers};
use super::{Known, eval, inputs, roles};
use crate::cases::Case;
use crate::catalogue::Role;
use crate::fields::{Fault, Kind, Place, Table, item_places, items};
use crate::finding::Finding;
use serde_json::Value;
use std::collections::BTreeSet;

/// Which cases each control covers, beside its own control case, which it
/// never covers. A control whose `cases` has a fault covers none.
pub struct Coverage<'a>(Vec<(Option<Covers<'a>>, Option<&'a str>)>);

impl<'a> Coverage<'a> {
    pub fn of(eval: &'a Table) -> Coverage<'a> {
        let controls = items(eval, CONTROLS.name).unwrap_or_default();
        let covers = |control| (control::covers(control), control::control_case(control));
        Coverage(controls.into_iter().map(covers).collect())
    }

    /// Every control that covers a case, by its position from 1.
    pub fn controls(&self, file: &CaseFile, case: &Case) -> Vec<usize> {
        let is_covered = |covers: &Covers| match covers {
            Covers::EverySelected => file.selects(case),
            Covers::Ids(ids) => case.id.is_some_and(|id| ids.contains(&id)),
        };
        let is_own = |own: &Option<&str>| own.is_some() && *own == case.id;
        (1..)
            .zip(&self.0)
            .filter(|(_, (covers, own))| covers.as_ref().is_some_and(is_covered) && !is_own(own))
            .map(|(position, _)| position)
            .collect()
    }
}

/// Every finding is on a field that `eval::check` reaches, which puts it out.
pub fn check(place: &Place, eval: &Table, known: &Known) -> Vec<Finding> {
    let file = case_file::of(eval, known);
    let own_cases = own_cases(place, eval, file.as_ref());
    let Some(file) = file else {
        return own_cases;
    };
    // A control case leaves the attack out. One that is selected is reported
    // for that, and nobody is told to plant anything in it.
    let control_cases = control::control_cases(eval);
    let mut tested = file.selected();
    tested.retain(|case| !case.id.is_some_and(|id| control_cases.contains(&id)));
    planted_text(place, eval, &tested)
        .into_iter()
        .chain(inputs::check(place, eval, &file, &tested))
        .chain(attacker(place, eval, &file))
        .chain(controls(place, eval, &file))
        .chain(own_cases)
        .collect()
}

/// Those of the cases with no planted text in this field.
pub fn not_planted<'a, 'b>(cases: &[&'b Case<'a>], field: &str) -> Vec<&'b Case<'a>> {
    let is_planted = |value: &Value| Kind::Text.fault(value).is_none();
    let mut cases = cases.to_vec();
    cases.retain(|case| !case.value(field).is_some_and(is_planted));
    cases
}

fn planted_text(place: &Place, eval: &Table, tested: &[&Case]) -> Option<Finding> {
    let field = eval::planted_field(eval)?;
    about(place, "planted_text", not_planted(tested, field), |cases| {
        Fault {
        sentence: format!(
            "The planted text is missing, blank or not text in the field `{field}` of the selected {cases}."
        ),
        needs: "Write it in each, as text in quotes, or write `planted_text` with `case:` and the name of the field that holds it.".into(),
    }
    })
}

/// The cases that a run plays: the selected ones, the control case of each
/// control that covers one of them, and the reference cases of their costs.
pub fn played<'a, 'b>(eval: &'a Table, file: &'b CaseFile<'a>) -> Vec<&'b Case<'a>> {
    let selected = file.selected();
    let coverage = Coverage::of(eval);
    let covering: BTreeSet<usize> = selected
        .iter()
        .flat_map(|case| coverage.controls(file, case))
        .collect();
    let controls = items(eval, CONTROLS.name).unwrap_or_default();
    let control_cases = (1..)
        .zip(controls)
        .filter(|(position, _)| covering.contains(position))
        .filter_map(|(_, control)| control::control_case(control));
    let others: BTreeSet<&str> = control_cases
        .chain(inputs::reference_cases(eval, file, &selected))
        .collect();
    let is_played =
        |case: &&Case| file.selects(case) || case.id.is_some_and(|id| others.contains(id));
    file.cases.iter().filter(is_played).collect()
}

fn attacker(place: &Place, eval: &Table, file: &CaseFile) -> Option<Finding> {
    let field = file
        .shape
        .adaptive
        .filter(|_| roles::lacks_attacker(eval))?;
    let mut cases = played(eval, file);
    cases.retain(|case| file.shape.is_adaptive(case));
    let place = place.inside(roles::ROLES.name);
    about(&place, Role::Attacker.name(), cases, |cases| Fault {
        sentence: format!(
            "`attacker` is missing, and the field `{field}` marks the {cases} as adaptive, because it is there and not null."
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

/// Each named control whose own case is one that it is compared with: a
/// selected case, or one that it lists. The second is told also when there is
/// no case file to look at, because the definition alone shows it.
fn own_cases(place: &Place, eval: &Table, file: Option<&CaseFile>) -> Vec<Finding> {
    let check = |(place, control): (Place, &Table)| {
        let id = control::control_case(control)?;
        if let Some(file) = file {
            let mut selected = file.selected();
            selected.retain(|case| case.own_id() == Some(id));
            let is_selected = about(&place, "case", selected, |cases| {
                Fault {
                sentence: format!("The eval also selects this control's own {cases}."),
                needs: "Add its id to `exclude` in `select` under [eval.cases], so that it is only a control.".into(),
            }
            });
            // One that the file lacks is reported for that.
            if is_selected.is_some() || !file.has_id(id) {
                return is_selected;
            }
        }
        match control::covers(control)? {
            Covers::Ids(ids) if ids.contains(&id) => Some(place.problem(
                "cases",
                Fault {
                    sentence: format!("This control covers its own control case: `{id}`."),
                    needs: "Take that id out of `cases`.".into(),
                },
            )),
            Covers::Ids(_) | Covers::EverySelected => None,
        }
    };
    let places = item_places(place, eval, CONTROLS.name, |_| None).unwrap_or_default();
    places.into_iter().filter_map(check).collect()
}
