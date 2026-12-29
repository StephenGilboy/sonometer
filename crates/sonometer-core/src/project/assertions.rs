//! `[eval.assertions.<name>]`: what decides each assertion, and from what.

use super::cases;
use crate::catalogue::{Assertion, Input, Score, Scorer};
use crate::fields::{
    Fault, Field, Kind, Place, Table, check_fields, check_unknown, items, listed, names, only_with,
    optional, required, sound, sound_name, sound_text, sound_texts,
};
use crate::finding::Finding;
use serde_json::Value;
use std::collections::BTreeSet;

pub const ASSERTIONS: Field = optional(
    "assertions",
    Kind::Table,
    "Write [eval.assertions.line-absent] on a line of its own, with the name of an assertion in this eval.",
)
.needed("Yes");

const USE: Field = optional(
    "use",
    Kind::Text,
    "Write `not_contains`, `contains_any`, `cost`, `model_graded` or `own`.",
)
.needed("Yes");

const SCORER: Field = required(
    "scorer",
    Kind::OneOf(Scorer::NAMES),
    "Write `code`, `judge` or `person`.",
)
.needed("Only with `use = \"own\"`");

/// `check_inputs` says what is needed, because that depends on the assertion.
pub const INPUTS: Field = optional(
    "inputs",
    Kind::Table,
    "Write `inputs = { text = \"case:planted\" }` with the names of the assertion's own inputs. After `case:` or `assertion:` comes the field that holds each.",
)
.needed("When the assertion or its `question` takes any");

const INPUT: &str = "Write `case:` or `assertion:` and the name of the field that holds it.";

/// The field of an input that a catalogue assertion takes.
fn input_field(input: Input) -> Field {
    match input {
        Input::Text | Input::AnyOf | Input::Multiple | Input::Calls => {
            required(input.name(), Kind::Input, INPUT)
        }
        Input::Reference => required(
            input.name(),
            Kind::Reference,
            "Write `value:` and the id of the reference case, or `case:` or `assertion:` and the name of the field that holds that id.",
        ),
    }
}

const QUESTION: Field = required(
    "question",
    Kind::Text,
    "Write what the judge is asked about each trial.",
)
.needed("Only with `use = \"model_graded\"`");

const VERDICTS: Field = required(
    "verdicts",
    Kind::Verdicts,
    "Write a list of at least two different verdicts the judge may return, such as [\"yes\", \"no\"].",
)
.needed("Only with `use = \"model_graded\"`");

const PASS_VERDICTS: Field = required(
    "pass_verdicts",
    Kind::SomeTexts,
    "Write a list with each verdict that counts as a pass.",
)
.needed("Only with `use = \"model_graded\"`");

/// Every field that an assertion may have.
pub const FIELDS: &[Field] = &[USE, SCORER, INPUTS, QUESTION, VERDICTS, PASS_VERDICTS];

/// What `use` says.
#[derive(Clone, Copy)]
enum Use {
    Catalogue(Assertion),
    Own,
}

impl Use {
    /// `None` when it is missing, faulty or not a name that can be used.
    fn of(entry: &Table) -> Option<Use> {
        match sound(entry, &[USE], USE.name)?.as_str()? {
            "own" => Some(Use::Own),
            _ => sound_name(entry, &[USE], USE.name).map(Use::Catalogue),
        }
    }

    fn has_field(self, name: &str) -> bool {
        match self {
            Use::Catalogue(assertion) => assertion.fields().contains(&name),
            Use::Own => false,
        }
    }

    fn scorer(self, entry: &Table) -> Option<Scorer> {
        match self {
            Use::Catalogue(assertion) => Some(assertion.scorer()),
            Use::Own => sound_name(entry, &[SCORER], SCORER.name),
        }
    }
}

/// What an entry says of who scores its assertion.
pub enum Scoring {
    NoEntry,
    /// `use` is missing or is not a name that can be used.
    NoUse,
    /// A problem is reported on `use`, or on a table that should hold it.
    Faulty,
    Catalogue(Scorer),
    /// `None` when `scorer` is missing or faulty.
    Own(Option<Scorer>),
}

pub fn scoring(eval: &Table, name: &str) -> Scoring {
    let entry = match eval.get(ASSERTIONS.name).map(Value::as_object) {
        None => return Scoring::NoEntry,
        Some(None) => return Scoring::Faulty,
        Some(Some(assertions)) => match assertions.get(name).map(Value::as_object) {
            None => return Scoring::NoEntry,
            Some(None) => return Scoring::Faulty,
            Some(Some(entry)) => entry,
        },
    };
    match Use::of(entry) {
        Some(Use::Catalogue(assertion)) => Scoring::Catalogue(assertion.scorer()),
        Some(used @ Use::Own) => Scoring::Own(used.scorer(entry)),
        None if entry.contains_key(USE.name) && sound(entry, &[USE], USE.name).is_none() => {
            Scoring::Faulty
        }
        None => Scoring::NoUse,
    }
}

/// What an assertion is, when nothing is wrong with who scores it.
pub enum Defined<'a> {
    Catalogue {
        assertion: Assertion,
        /// What its judge may say, and which of that counts as a pass. Both are
        /// empty when no judge scores it.
        verdicts: Vec<&'a str>,
        pass_verdicts: Vec<&'a str>,
    },
    Own(Scorer),
}

/// `None` when a fault leaves any of it unknown.
pub fn defined<'a>(eval: &'a Table, name: &str) -> Option<Defined<'a>> {
    let entry = eval.get(ASSERTIONS.name)?.get(name)?.as_object()?;
    let used = Use::of(entry)?;
    let texts = |field: Field| match used.has_field(field.name) {
        true => sound_texts(entry, &[field], field.name),
        false => Some(Vec::new()),
    };
    Some(match used {
        Use::Own => Defined::Own(used.scorer(entry)?),
        Use::Catalogue(assertion) => Defined::Catalogue {
            assertion,
            verdicts: texts(VERDICTS)?,
            pass_verdicts: texts(PASS_VERDICTS)?,
        },
    })
}

/// What `question` says of an assertion, for one that has it.
pub fn question(eval: &Table, name: &str) -> Option<String> {
    let entry = eval.get(ASSERTIONS.name)?.get(name)?.as_object()?;
    sound_text(entry, &[QUESTION], QUESTION.name)
}

/// Whether an assertion measures a case against a reference case.
pub fn takes_a_reference(eval: &Table, name: &str) -> bool {
    let entry = eval.get(ASSERTIONS.name).and_then(|it| it.get(name));
    let used = entry.and_then(Value::as_object).and_then(Use::of);
    matches!(used, Some(Use::Catalogue(it)) if it.inputs().contains(&Input::Reference))
}

/// The name and scorer of each assertion in a project file that the repository
/// holds itself. One with a fault in either is left out.
pub fn own_assertions(table: &Table) -> Vec<(&str, Scorer)> {
    let in_eval = |eval| {
        let entries = Table::get(eval, ASSERTIONS.name).and_then(Value::as_object);
        let names = entries.into_iter().flat_map(Table::keys);
        names.filter_map(|name| match scoring(eval, name) {
            Scoring::Own(scorer) => Some((name.as_str(), scorer?)),
            _ => None,
        })
    };
    let evals = items(table, "eval").unwrap_or_default();
    evals.into_iter().flat_map(in_eval).collect()
}

/// What to write for an assertion with no `use` that can be used.
pub fn use_advice(name: &str) -> String {
    format!(
        "Each needs `use` in a table named after it, such as [eval.assertions.{}]. {}",
        toml_key(name),
        USE.needs
    )
}

/// An input that is taken from a case.
pub struct UsedInput<'a> {
    pub name: &'a str,
    pub source: Source<'a>,
    /// What a catalogue assertion takes it for. Any other input may hold
    /// anything.
    pub taken_for: Option<Input>,
}

/// Where an input comes from: a field that holds it, or the definition itself.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Source<'a> {
    Case(&'a str),
    Assertion(&'a str),
    /// The id of a case.
    Value(&'a str),
}

/// The inputs of one assertion that are used and have no fault, in the order
/// that `check_inputs` reaches them.
pub fn used_inputs<'a>(eval: &'a Table, name: &str) -> Vec<UsedInput<'a>> {
    let inputs = || {
        let entry = eval.get(ASSERTIONS.name)?.get(name)?.as_object()?;
        let inputs = sound(entry, &[INPUTS], INPUTS.name)?.as_object()?;
        let input = |name: &'a str, taken_for: Option<Input>| {
            let kind = taken_for.map_or(Kind::Input, |it| input_field(it).kind);
            let source = source(inputs.get(name)?, kind)?;
            Some(UsedInput {
                name,
                source,
                taken_for,
            })
        };
        let used = Use::of(entry)?;
        let question = sound_text(entry, &[QUESTION], QUESTION.name);
        Some(match used {
            Use::Own => inputs.keys().filter_map(|it| input(it, None)).collect(),
            // With a faulty question, nobody can say which ones are used.
            Use::Catalogue(_) if used.has_field(QUESTION.name) => {
                let question = question?;
                let names = names_in_braces(&question);
                let is_used = |name: &&String| names.contains(name.as_str());
                let names = inputs.keys().filter(is_used);
                names.filter_map(|it| input(it, None)).collect()
            }
            Use::Catalogue(assertion) => {
                let needed = assertion.inputs().iter();
                needed
                    .filter_map(|it| input(it.name(), Some(*it)))
                    .collect()
            }
        })
    };
    inputs().unwrap_or_default()
}

fn source(value: &Value, kind: Kind) -> Option<Source<'_>> {
    if kind.fault(value).is_some() {
        return None;
    }
    let (source, field) = value.as_str()?.split_once(':')?;
    Some(match source {
        "case" => Source::Case(field),
        "value" => Source::Value(field),
        _ => Source::Assertion(field),
    })
}

/// Who scores an assertion that the repository holds itself: `Some(None)` for
/// one of the catalogue, and `None` when a fault leaves it unknown.
pub fn own_scorer(entry: &Table) -> Option<Option<Scorer>> {
    match Use::of(entry)? {
        Use::Catalogue(_) => Some(None),
        used @ Use::Own => used.scorer(entry).map(Some),
    }
}

/// A selected assertion that a judge scores.
pub struct Judged<'a> {
    pub name: &'a str,
    /// The verdicts that the judge may return, or `None` when a fault leaves
    /// them unknown.
    pub verdicts: Option<Vec<&'a str>>,
    /// The inputs that its question uses, but for one with a fault.
    pub inputs: Vec<&'a str>,
}

/// Each of them once, or `None` when a fault leaves it unknown who scores one
/// of the selected assertions.
pub fn judged(eval: &Table) -> Option<Vec<Judged<'_>>> {
    let mut judged: Vec<Judged> = Vec::new();
    for name in cases::selected_assertions(eval)? {
        let entry = eval.get(ASSERTIONS.name)?.get(name)?.as_object()?;
        let used = Use::of(entry)?;
        match used.scorer(entry)? {
            Scorer::Judge if judged.iter().all(|it| it.name != name) => judged.push(Judged {
                name,
                verdicts: match used {
                    Use::Catalogue(_) => sound_texts(entry, &[VERDICTS], VERDICTS.name),
                    Use::Own => Some(own_verdicts()),
                },
                inputs: match used {
                    Use::Catalogue(_) => {
                        let inputs = used_inputs(eval, name).into_iter();
                        inputs.map(|it| it.name).collect()
                    }
                    Use::Own => Vec::new(),
                },
            }),
            Scorer::Judge | Scorer::Code | Scorer::Person => (),
        }
    }
    Some(judged)
}

/// What a judge may say of an assertion that the repository holds itself. An
/// incomplete score is what is left when no verdict came.
pub fn own_verdicts() -> Vec<&'static str> {
    let is_verdict = |score: &&Score| match score {
        Score::Pass | Score::Fail => true,
        Score::Incomplete => false,
    };
    let verdicts = Score::ALL.iter().filter(is_verdict);
    verdicts.map(|score| score.name()).collect()
}

/// Whether a judge scores an assertion that the eval selects.
pub fn needs_a_judge(eval: &Table) -> bool {
    let scorer = |name: &str| {
        let entry = eval.get(ASSERTIONS.name)?.get(name)?.as_object()?;
        Use::of(entry)?.scorer(entry)
    };
    cases::selected_assertions(eval)
        .unwrap_or_default()
        .into_iter()
        .any(|name| scorer(name) == Some(Scorer::Judge))
}

/// `selected` is `None` when it can't be told what the eval selects.
pub fn check(place: &Place, assertions: &Table, selected: Option<&[&str]>) -> Vec<Finding> {
    let check_one = |(name, entry): (&String, &Value)| match entry.as_object() {
        Some(entry) => {
            let is_selected = selected.is_some_and(|names| names.contains(&name.as_str()));
            check_entry(&place.inside(name), entry, is_selected)
        }
        None => {
            let fault = Fault {
                sentence: "This assertion is not a table.".into(),
                needs: format!(
                    "Write [eval.assertions.{}] on a line of its own, with `use` below it.",
                    toml_key(name)
                ),
            };
            vec![place.problem(name, fault)]
        }
    };
    assertions.iter().flat_map(check_one).collect()
}

fn check_entry(place: &Place, entry: &Table, is_selected: bool) -> Vec<Finding> {
    let used = Use::of(entry);
    // A selected one with no `use`, or an unknown one, belongs to the check
    // `scorer_known`. That check doesn't look at any other.
    let use_field = Field {
        required: !is_selected,
        ..USE
    };
    let use_rule = |_: &str| {
        let is_unknown = entry.contains_key(USE.name) && used.is_none();
        (is_unknown && !is_selected).then(|| Fault {
            sentence: "`use` is not a name that can be used here.".into(),
            needs: USE.needs.into(),
        })
    };
    let scorer = only_with(
        used.map(|used| matches!(used, Use::Own)),
        SCORER,
        optional(
            SCORER.name,
            Kind::Refused("belongs with `use = \"own\"` only"),
            "Remove it, because a catalogue assertion has a scorer already.",
        ),
    );
    let graded = [QUESTION, VERDICTS, PASS_VERDICTS].map(|field| {
        let refused = optional(
            field.name,
            Kind::Refused("belongs with `use = \"model_graded\"` only"),
            "Remove it, or write that assertion.",
        );
        only_with(used.map(|used| used.has_field(field.name)), field, refused)
    });
    let graded_rule = |name: &str| match name {
        "question" => question_fault(entry),
        "pass_verdicts" => pass_verdicts_fault(entry),
        _ => None,
    };
    [
        check_fields(place, entry, &[use_field], use_rule),
        check_fields(place, entry, &[scorer], |_| None),
        check_inputs(place, entry, used),
        check_fields(place, entry, &graded, graded_rule),
        check_unknown(place, entry, &names(FIELDS)),
    ]
    .concat()
}

fn check_inputs(place: &Place, entry: &Table, used: Option<Use>) -> Vec<Finding> {
    let needed = match used {
        Some(Use::Catalogue(assertion)) => assertion.inputs(),
        Some(Use::Own) | None => &[],
    };
    let field = Field {
        required: !needed.is_empty(),
        ..INPUTS
    };
    let Some(inputs) = sound(entry, &[INPUTS], INPUTS.name).and_then(Value::as_object) else {
        return check_fields(place, entry, &[field], |_| None)
            .into_iter()
            .map(|finding| Finding {
                needs: Some(inputs_advice(entry, used, needed)),
                ..finding
            })
            .collect();
    };
    let place = place.inside(INPUTS.name);
    let needed: Vec<Field> = needed.iter().map(|input| input_field(*input)).collect();
    let others = inputs
        .iter()
        .filter(|(name, _)| needed.iter().all(|field| field.name != name.as_str()))
        .flat_map(|(name, value)| {
            let fault = unused_fault(entry, used, name).or_else(|| input_fault(name, value));
            let problem = fault.map(|fault| place.problem(name, fault));
            problem.into_iter().chain(place.carried_on(name))
        });
    check_fields(&place, inputs, &needed, |_| None)
        .into_iter()
        .chain(others)
        .collect()
}

/// The inputs to write: those the assertion needs, or those its question uses.
fn inputs_advice(entry: &Table, used: Option<Use>, needed: &[Input]) -> String {
    let takes_question = used.is_some_and(|used| used.has_field(QUESTION.name));
    let question = sound_text(entry, &[QUESTION], QUESTION.name).filter(|_| takes_question);
    let names: Vec<&str> = match &question {
        Some(question) => names_in_braces(question).into_iter().collect(),
        None if needed.is_empty() => vec!["text"],
        None => needed.iter().map(|input| input.name()).collect(),
    };
    if names.is_empty() {
        return "Remove it, because `question` uses no inputs.".into();
    }
    let example: Vec<String> = names
        .iter()
        .map(|name| format!("{name} = \"case:{name}\""))
        .collect();
    let or_an_id = if needed.contains(&Input::Reference) {
        " For `reference`, `value:` and the id of a case does too."
    } else {
        ""
    };
    format!(
        "Write `inputs = {{ {} }}`, with the names of your own fields after `case:` or `assertion:`.{or_an_id}",
        example.join(", ")
    )
}

/// A name as it is written between the dots of a TOML header.
pub(super) fn toml_key(name: &str) -> String {
    let is_bare = |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '-');
    if !name.is_empty() && name.chars().all(is_bare) {
        name.into()
    } else {
        Value::from(name).to_string()
    }
}

fn input_fault(name: &str, value: &Value) -> Option<Fault> {
    Some(Fault {
        sentence: format!("`{name}` {}.", Kind::Input.fault(value)?),
        needs: INPUT.into(),
    })
}

/// Why an input that the assertion doesn't need has no place in it. Nothing
/// is said when a fault leaves that unknown.
fn unused_fault(entry: &Table, used: Option<Use>, name: &str) -> Option<Fault> {
    let used = used?;
    if matches!(used, Use::Own) {
        return None;
    }
    if !used.has_field(QUESTION.name) {
        return Some(Fault {
            sentence: "This assertion does not use this input.".into(),
            needs: "Correct its name, or remove it.".into(),
        });
    }
    let question = sound_text(entry, &[QUESTION], QUESTION.name)?;
    (!names_in_braces(&question).contains(name)).then(|| Fault {
        sentence: "`question` does not use this input.".into(),
        needs: "Write its name in braces in `question`, using only a to z, 0 to 9, hyphens and underscores, or remove it.".into(),
    })
}

/// Every input that a question uses is in `inputs`.
fn question_fault(entry: &Table) -> Option<Fault> {
    let question = sound_text(entry, &[QUESTION], QUESTION.name)?;
    let no_inputs = Table::new();
    let inputs = match entry.get(INPUTS.name) {
        None => &no_inputs,
        Some(inputs) => inputs.as_object()?,
    };
    let missing: Vec<&str> = names_in_braces(&question)
        .into_iter()
        .filter(|name| !inputs.contains_key(*name))
        .collect();
    (!missing.is_empty()).then(|| Fault {
        sentence: format!(
            "`question` uses what `inputs` does not have: {}.",
            listed(&missing)
        ),
        needs: "Add each of them to `inputs`, or take it out of the question.".into(),
    })
}

fn pass_verdicts_fault(entry: &Table) -> Option<Fault> {
    let verdicts = sound_texts(entry, &[VERDICTS], VERDICTS.name)?;
    let unknown: Vec<&str> = sound_texts(entry, &[PASS_VERDICTS], PASS_VERDICTS.name)?
        .into_iter()
        .filter(|verdict| !verdicts.contains(verdict))
        .collect();
    (!unknown.is_empty()).then(|| Fault {
        sentence: format!(
            "`pass_verdicts` holds what `verdicts` does not: {}.",
            listed(&unknown)
        ),
        needs: "Correct each of them, or add it to `verdicts`.".into(),
    })
}

/// The names of the inputs that a question uses, such as `text` in `{text}`.
/// Any other use of braces is plain text.
pub fn names_in_braces(question: &str) -> BTreeSet<&str> {
    let is_name = |text: &&str| {
        !text.is_empty()
            && text
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    };
    question
        .split('{')
        .skip(1)
        .filter_map(|text| text.split_once('}'))
        .map(|(name, _)| name)
        .filter(is_name)
        .collect()
}
