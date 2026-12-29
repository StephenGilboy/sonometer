//! What an eval needs of its adapter.

use super::assertions::{ASSERTIONS, Judged, names_in_braces, own_scorer, used_inputs};
use super::case_file::CaseFile;
use super::fit::Coverage;
use super::{Known, case_file, cases, control, eval, fit, validation_set};
use crate::cases::Case;
use crate::catalogue::{Control, Scorer};
use crate::fields::Table;
use serde_json::Value;
use std::collections::BTreeMap;

/// Where the text comes from that has to reach the target.
pub enum Planted<'a> {
    /// This field of the case.
    Field(&'a str),
    /// The adapter's `sees`.
    Adapter,
    /// The eval plants nothing. `sees` may still give the case's input.
    Nothing,
}

/// A selected assertion that the adapter has something for.
pub struct Own<'a> {
    pub name: &'a str,
    pub is_judged: bool,
}

pub struct Adapted<'a> {
    /// The path of the adapter's file.
    pub file: &'a str,
    pub case_file: &'a str,
    /// The key that holds the list. Without it, the file is the list.
    pub list: Option<&'a str>,
    /// Every case that a run plays, by id, with its place in the list from 0.
    pub played: BTreeMap<&'a str, usize>,
    /// The selected ones, in the order of the file.
    pub selected: Vec<(&'a str, &'a Table)>,
    pub planted: Planted<'a>,
    /// The ids of the cases that a generated control covers. Nothing when the eval
    /// has no such control.
    pub generated: Option<Vec<&'a str>>,
    /// The field that marks a case as adaptive.
    pub adaptive: Option<&'a str>,
    pub own: Vec<Own<'a>>,
    pub parameters: BTreeMap<&'a str, &'a str>,
}

/// `None` when a part can't be told, and the eval can't run then.
pub fn adapted<'a>(eval: &'a Table, known: &Known<'a>) -> Option<Adapted<'a>> {
    let file = case_file::of(eval, known)?;
    if file.has_faulty_id() {
        return None;
    }
    let played = fit::played(eval, &file).into_iter();
    let selected = file.selected().into_iter();
    Some(Adapted {
        file: eval::adapter(eval)?,
        case_file: eval
            .get(cases::CASES.name)?
            .as_object()
            .and_then(cases::file)?,
        list: file.shape.list,
        played: played
            .map(|case| Some((case.id?, case.number - 1)))
            .collect::<Option<_>>()?,
        selected: selected
            .map(|case| Some((case.id?, case.whole())))
            .collect::<Option<_>>()?,
        planted: match (eval.contains_key("planted_text"), eval::planted_field(eval)) {
            (_, Some(field)) => Planted::Field(field),
            (true, None) => Planted::Adapter,
            (false, None) => Planted::Nothing,
        },
        generated: generated(eval, &file)?,
        adaptive: file.shape.adaptive,
        own: own(eval)?,
        parameters: parameters(eval)?,
    })
}

/// Each case once, in the order of the file. The outer `None` is for what can't
/// be told.
fn generated<'a>(eval: &Table, file: &CaseFile<'a>) -> Option<Option<Vec<&'a str>>> {
    let kinds = match eval.contains_key(control::CONTROLS.name) {
        true => control::kinds(eval)?,
        false => Vec::new(),
    };
    if !kinds.contains(&Control::Generated) {
        return Some(None);
    }
    let coverage = Coverage::of(eval);
    let is_generated = |position: &usize| kinds.get(position - 1) == Some(&Control::Generated);
    let is_covered = |case: &&Case| coverage.controls(file, case).iter().any(is_generated);
    let covered = file.selected().into_iter().filter(is_covered);
    Some(Some(covered.map(|case| case.id).collect::<Option<_>>()?))
}

/// Those that code or a judge scores, each once.
fn own(eval: &Table) -> Option<Vec<Own<'_>>> {
    let entries = eval.get(ASSERTIONS.name)?.as_object()?;
    let mut own: Vec<Own> = Vec::new();
    for name in cases::selected_assertions(eval)? {
        let scorer = own_scorer(entries.get(name)?.as_object()?)?;
        let is_judged = match scorer {
            Some(Scorer::Judge) => true,
            Some(Scorer::Code) => false,
            Some(Scorer::Person) | None => continue,
        };
        if own.iter().all(|it| it.name != name) {
            own.push(Own { name, is_judged });
        }
    }
    Some(own)
}

fn parameters<'a>(eval: &'a Table) -> Option<BTreeMap<&'a str, &'a str>> {
    let Some(parameters) = eval.get(eval::PARAMETERS.name) else {
        return Some(BTreeMap::new());
    };
    let text = |(name, value): (&'a String, &'a Value)| Some((name.as_str(), value.as_str()?));
    parameters.as_object()?.iter().map(text).collect()
}

/// What the question of an own assertion takes and doesn't get.
pub struct NotGiven {
    /// Names that the assertion's `inputs` don't have.
    pub by_inputs: Vec<String>,
    /// The entries of the validation set that lack one of the others.
    pub by_entries: Vec<String>,
}

pub fn not_given(eval: &Table, known: &Known, name: &str, question: &str) -> NotGiven {
    let has: Vec<&str> = used_inputs(eval, name).iter().map(|it| it.name).collect();
    let (given, missing): (Vec<&str>, Vec<&str>) = names_in_braces(question)
        .into_iter()
        .partition(|name| has.contains(name));
    let judged = Judged {
        name,
        verdicts: None,
        inputs: given,
    };
    NotGiven {
        by_inputs: missing.into_iter().map(str::to_string).collect(),
        by_entries: validation_set::lacking_an_input(eval, known, judged),
    }
}
