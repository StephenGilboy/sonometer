//! The assertions of a run, with the inputs that a case gives them.

use super::assertions::{Defined, defined, used_inputs};
use super::case_file::{self, CaseFile};
use super::{Known, inputs};
use crate::cases::Case;
use crate::catalogue::{Assertion, Input, Scorer};
use crate::fields::Table;
use crate::scoring::{Answer, Filled, Reference};
use serde_json::Value;
use std::collections::BTreeMap;

/// By the case's id and the assertion's name. `None` when a part can't be told.
pub fn filled(eval: &Table, known: &Known) -> Option<BTreeMap<(String, String), Filled>> {
    let file = case_file::of(eval, known)?;
    let of_case = |case: &Case| {
        let names = file.selection.scored_on(case).into_iter();
        let of_name = |name: &str| {
            let key = (case.own_id()?.to_string(), name.to_string());
            Some((key, assertion(eval, &file, case, name)?))
        };
        names.map(of_name).collect::<Vec<_>>()
    };
    file.selected().into_iter().flat_map(of_case).collect()
}

/// Where a case has each of its selected assertions: the field of the list, and
/// the place in it from 0. By the case's id and the assertion's name.
pub fn places(eval: &Table, known: &Known) -> Option<BTreeMap<(String, String), (String, usize)>> {
    let file = case_file::of(eval, known)?;
    let of_case = |case: &Case| {
        let names = file.selection.scored_on(case).into_iter();
        let of_name = |name: &str| {
            let mut all = case.assertions.iter().flatten();
            let place = all.position(|it| it.name == Some(name))?;
            let key = (case.own_id()?.to_string(), name.to_string());
            Some((key, (file.shape.assertions.to_string(), place)))
        };
        names.map(of_name).collect::<Vec<_>>()
    };
    file.selected().into_iter().flat_map(of_case).collect()
}

fn assertion(eval: &Table, file: &CaseFile, case: &Case, name: &str) -> Option<Filled> {
    // A trial has one score for it, so two entries can't both be told.
    if case.named(name).len() != 1 {
        return None;
    }
    let used = used_inputs(eval, name);
    let value = |input: Input| {
        let input = used.iter().find(|it| it.taken_for == Some(input))?;
        *inputs::held(input.source, name, case).first()?
    };
    let texts = |all: Vec<&str>| all.into_iter().map(str::to_string).collect();
    Some(match defined(eval, name)? {
        Defined::Own(Scorer::Code) => Filled::OwnByCode { passed: None },
        Defined::Own(Scorer::Person) => Filled::OwnByPerson,
        Defined::Own(Scorer::Judge) => Filled::OwnByJudge {
            answer: Answer::RunEnded,
        },
        Defined::Catalogue {
            assertion,
            verdicts,
            pass_verdicts,
        } => match assertion {
            Assertion::NotContains => Filled::NotContains {
                text: sound(Input::Text, value(Input::Text)?)?.as_str()?.into(),
            },
            Assertion::ContainsAny => Filled::ContainsAny {
                any_of: {
                    let texts = sound(Input::AnyOf, value(Input::AnyOf)?)?.as_array()?;
                    let texts = texts.iter().map(|text| Some(text.as_str()?.to_string()));
                    texts.collect::<Option<_>>()?
                },
            },
            Assertion::Cost => {
                inputs::reference_case(eval, file, name, case)?;
                Filled::Cost {
                    multiple: sound(Input::Multiple, value(Input::Multiple)?)?.as_f64()?,
                    // A whole number may be written as 3.0.
                    calls: sound(Input::Calls, value(Input::Calls)?)?.as_f64()? as u64,
                    reference: Reference::Waiting,
                }
            }
            Assertion::ModelGraded => Filled::ModelGraded {
                verdicts: texts(verdicts),
                pass_verdicts: texts(pass_verdicts),
                answer: Answer::RunEnded,
            },
        },
    })
}

/// The value, when an assertion can take it for this input.
fn sound(input: Input, value: &Value) -> Option<&Value> {
    inputs::kind(input).fault(value).is_none().then_some(value)
}
