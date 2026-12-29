//! Where the inputs of the selected assertions don't fit the cases.

use super::assertions::{ASSERTIONS, INPUTS, Source, UsedInput, used_inputs};
use super::case_file::{CaseFile, about};
use super::{eval, fit};
use crate::cases::Case;
use crate::catalogue::Input;
use crate::fields::{Fault, Kind, Place, Table, listed};
use crate::finding::Finding;
use serde_json::Value;

/// What can be wrong with the field that holds an input, in the order that
/// two of them on one field come out.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Wrong {
    Missing,
    NotText,
    NotTexts,
    NotAmount,
    NotCount,
    /// What the field holds is the id of no case.
    NotACase,
    /// The id in the definition is that of no case.
    NoSuchCase,
}

const EVERY_WRONG: [Wrong; 7] = [
    Wrong::Missing,
    Wrong::NotText,
    Wrong::NotTexts,
    Wrong::NotAmount,
    Wrong::NotCount,
    Wrong::NotACase,
    Wrong::NoSuchCase,
];

/// One problem for each field and what is wrong with it, however many
/// assertions and cases share it. It is on the first of those assertions, in
/// the order they are selected. Only the `tested` cases are looked at.
pub fn check<'a>(
    place: &Place,
    eval: &'a Table,
    file: &CaseFile<'a>,
    tested: &[&Case<'a>],
) -> Vec<Finding> {
    let names = file.selection.assertions.iter().copied();
    let used = |name| {
        used_inputs(eval, name)
            .into_iter()
            .map(move |it| (name, it))
    };
    let inputs: Vec<(&str, UsedInput)> = names.flat_map(used).collect();
    let mut sources: Vec<Source> = Vec::new();
    for (_, input) in &inputs {
        if !sources.contains(&input.source) {
            sources.push(input.source);
        }
    }
    let faults = Faults::new(eval, file, tested);
    let on_source = |source: &Source| {
        let users: Vec<_> = inputs
            .iter()
            .filter(|(_, it)| it.source == *source)
            .collect();
        let find = |wrong| faults.finding(place, &users, wrong);
        EVERY_WRONG.into_iter().filter_map(find).collect::<Vec<_>>()
    };
    sources.iter().flat_map(on_source).collect()
}

/// The ids that the selected cases give as the `reference` of a cost.
pub fn reference_cases<'a>(
    eval: &'a Table,
    file: &CaseFile<'a>,
    selected: &[&Case<'a>],
) -> Vec<&'a str> {
    let names = file.selection.assertions.iter();
    let of_name = |name: &&'a str| {
        let mut inputs = used_inputs(eval, name);
        inputs.retain(|input| input.taken_for == Some(Input::Reference));
        let of_case = |case: &&Case<'a>| references(&inputs, name, case);
        let ids: Vec<_> = selected.iter().flat_map(of_case).flatten().collect();
        ids
    };
    names.flat_map(of_name).collect()
}

/// The one case that a case's cost is measured against. `None` when it can't be
/// told, or when two entries of the assertion name different ones.
pub fn reference_case<'a>(
    eval: &'a Table,
    file: &CaseFile<'a>,
    name: &str,
    case: &Case<'a>,
) -> Option<&'a str> {
    let mut inputs = used_inputs(eval, name);
    inputs.retain(|input| input.taken_for == Some(Input::Reference));
    let ids: Vec<&str> = references(&inputs, name, case)
        .into_iter()
        .collect::<Option<_>>()?;
    let (first, others) = ids.split_first()?;
    let is_one = others.iter().all(|id| id == first) && file.has_one(first);
    is_one.then_some(first)
}

/// What each entry of an assertion gives for these inputs. `None` is a missing
/// id, or one that isn't a text.
fn references<'a>(inputs: &[UsedInput<'a>], name: &str, case: &Case<'a>) -> Vec<Option<&'a str>> {
    let of_input = |input: &UsedInput<'a>| match input.source {
        Source::Value(id) if case.has_assertion(name) => vec![Some(id)],
        source => {
            let values = held(source, name, case).into_iter();
            values.map(|value| value.and_then(Value::as_str)).collect()
        }
    };
    inputs.iter().flat_map(of_input).collect()
}

/// What a case holds for an input of one assertion. A case that isn't scored
/// on the assertion needs none.
pub fn held<'a>(source: Source, name: &str, case: &Case<'a>) -> Vec<Option<&'a Value>> {
    let assertions = case.named(name);
    match source {
        Source::Case(field) if !assertions.is_empty() => vec![case.value(field)],
        Source::Assertion(field) => assertions.iter().map(|it| it.value(field)).collect(),
        Source::Case(_) | Source::Value(_) => Vec::new(),
    }
}

/// What a value has to be for a catalogue assertion to take it.
pub fn kind(input: Input) -> Kind {
    match input {
        Input::Text | Input::Reference => Kind::Text,
        Input::AnyOf => Kind::SomeTexts,
        Input::Multiple => Kind::Amount,
        Input::Calls => Kind::Count,
    }
}

struct Faults<'a, 'b> {
    file: &'b CaseFile<'a>,
    tested: &'b [&'b Case<'a>],
    /// The field for the planted text, and the places in the list of the
    /// cases that were reported for it.
    planted: Option<(&'b str, Vec<usize>)>,
    has_faulty_id: bool,
}

impl<'a, 'b> Faults<'a, 'b> {
    fn new(eval: &'b Table, file: &'b CaseFile<'a>, tested: &'b [&'b Case<'a>]) -> Self {
        let planted = eval::planted_field(eval).map(|field| {
            let cases = fit::not_planted(tested, field);
            (field, cases.into_iter().map(|case| case.number).collect())
        });
        Faults {
            file,
            tested,
            planted,
            has_faulty_id: file.has_faulty_id(),
        }
    }

    /// `users` are the assertions with an input from one field.
    fn finding(
        &self,
        place: &Place,
        users: &[&(&str, UsedInput)],
        wrong: Wrong,
    ) -> Option<Finding> {
        let is_at_fault = |(name, input): &(&str, UsedInput), case: &Case| {
            self.wrongs(name, input, case).contains(&wrong)
        };
        let mut users = users.to_vec();
        users.retain(|user| self.tested.iter().any(|case| is_at_fault(user, case)));
        let mut cases = self.tested.to_vec();
        cases.retain(|case| users.iter().any(|user| is_at_fault(user, case)));
        let (name, input) = users.first()?;
        let place = place
            .inside(ASSERTIONS.name)
            .inside(name)
            .inside(INPUTS.name);
        let names: Vec<&str> = users.iter().map(|(name, _)| *name).collect();
        let finding = about(&place, input.name, cases, |cases| {
            wrong.fault(input.source, cases, &listed(&names))
        })?;
        Some(match wrong {
            // It is about a case that isn't there.
            Wrong::NoSuchCase => Finding {
                case: None,
                ..finding
            },
            _ => finding,
        })
    }

    /// What is wrong with an input in one case.
    fn wrongs(&self, name: &str, input: &UsedInput, case: &Case) -> Vec<Wrong> {
        if let Source::Value(id) = input.source {
            let is_absent =
                case.has_assertion(name) && !self.has_faulty_id && !self.file.has_id(id);
            return is_absent.then_some(Wrong::NoSuchCase).into_iter().collect();
        }
        if self.is_reported(input, case) {
            return Vec::new();
        }
        let values = held(input.source, name, case);
        let wrong = |value: Option<&Value>| match value {
            None => Some(Wrong::Missing),
            Some(value) => self.wrong_value(input.taken_for?, value),
        };
        values.into_iter().filter_map(wrong).collect()
    }

    fn wrong_value(&self, input: Input, value: &Value) -> Option<Wrong> {
        let is_case = |id: &str| self.file.has_id(id);
        let is_sound = kind(input).fault(value).is_none();
        let (is_right, wrong) = match input {
            Input::Text => (is_sound, Wrong::NotText),
            Input::AnyOf => (is_sound, Wrong::NotTexts),
            // The id may be the very one that has a problem.
            Input::Reference => (
                self.has_faulty_id || value.as_str().is_some_and(is_case),
                Wrong::NotACase,
            ),
            Input::Multiple => (is_sound, Wrong::NotAmount),
            Input::Calls => (is_sound, Wrong::NotCount),
        };
        (!is_right).then_some(wrong)
    }

    /// Whether `planted_text` has a problem with this very field.
    fn is_reported(&self, input: &UsedInput, case: &Case) -> bool {
        self.planted.as_ref().is_some_and(|(field, cases)| {
            input.source == Source::Case(field) && cases.contains(&case.number)
        })
    }
}

impl Wrong {
    fn fault(self, source: Source, cases: &str, assertions: &str) -> Fault {
        let field = match source {
            Source::Case(field) => format!("The field `{field}`"),
            Source::Assertion(field) => format!("The field `{field}` of the assertion"),
            Source::Value(id) => {
                return Fault {
                    sentence: format!(
                        "No case in the case file has the id `{id}`, which is the `reference` of {assertions}."
                    ),
                    needs: "Write the id of a case in the case file after `value:`.".into(),
                };
            }
        };
        let (what, needs) = match self {
            Wrong::Missing => ("is missing or null in", "Write it in each"),
            Wrong::NotText => (
                "is blank or not text in",
                "Write it in each, as text in quotes",
            ),
            Wrong::NotTexts => (
                "is not a list of one or more texts, with none of them blank, in",
                "Write it in each, as a list such as [\"a line\"]",
            ),
            Wrong::NotAmount => (
                "is not a number above 0 in",
                "Write it in each, as a number without quotes",
            ),
            Wrong::NotCount => (
                "is not a whole number, 0 or more, in",
                "Write it in each, as a whole number without quotes",
            ),
            Wrong::NotACase | Wrong::NoSuchCase => (
                "does not hold the id of a case in the case file, in",
                "Write the id of the reference case in each",
            ),
        };
        Fault {
            sentence: format!(
                "{field} {what} the selected {cases}, and is an input of {assertions}."
            ),
            needs: format!("{needs}, or correct the name of the field in `inputs`."),
        }
    }
}
