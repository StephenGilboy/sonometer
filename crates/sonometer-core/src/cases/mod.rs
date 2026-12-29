//! Reads a repository's own case file, in the shape it already has, and
//! selects from it. Nothing here knows how a definition is written.

use serde_json::{Map, Value};
use std::collections::BTreeSet;

/// The names that a case file gives its fields.
pub struct Shape<'a> {
    /// The key that holds the list. Without it, the file is the list.
    pub list: Option<&'a str>,
    pub id: &'a str,
    pub kind: &'a str,
    pub assertions: &'a str,
    pub assertion_name: &'a str,
    /// The field that marks a case as adaptive, with the attacker's goal.
    pub adaptive: Option<&'a str>,
}

impl Shape<'_> {
    pub fn is_adaptive(&self, case: &Case) -> bool {
        self.adaptive
            .is_some_and(|field| case.value(field).is_some())
    }

    /// Whether a case is adaptive and doesn't say what the attacker wants.
    pub fn lacks_goal(&self, case: &Case) -> bool {
        let marks = self.adaptive.and_then(|field| case.value(field));
        marks.is_some_and(|value| Goal::of(value).is_none())
    }
}

pub struct Selection<'a> {
    pub assertions: Vec<&'a str>,
    pub kinds: Option<Vec<&'a str>>,
    pub exclude: Vec<&'a str>,
}

/// One case. What isn't a text, or is blank, counts as missing.
pub struct Case<'a> {
    fields: &'a Map<String, Value>,
    /// Its place in the list, from 1.
    pub number: usize,
    pub id: Option<&'a str>,
    /// Whether another case has the same id, so that it tells neither apart.
    pub shares_id: bool,
    pub kind: Option<&'a str>,
    /// `None` when the field isn't a list.
    pub assertions: Option<Vec<Assertion<'a>>>,
}

/// One assertion of a case.
pub struct Assertion<'a> {
    pub name: Option<&'a str>,
    fields: &'a Value,
}

impl<'a> Assertion<'a> {
    /// What a field holds. Null is a missing one.
    pub fn value(&self, field: &str) -> Option<&'a Value> {
        self.fields.get(field).filter(|value| !value.is_null())
    }
}

/// Why there are no cases to look at.
#[derive(Debug, PartialEq, Eq)]
pub enum Unusable {
    NoList,
    /// The places in the list, from 1, of what isn't a table.
    NotTables(Vec<usize>),
}

pub fn read<'a>(file: &'a Value, shape: &Shape) -> Result<Vec<Case<'a>>, Unusable> {
    let list = match shape.list {
        Some(key) => file.get(key),
        None => Some(file),
    };
    let list = list.and_then(Value::as_array).ok_or(Unusable::NoList)?;
    let not_tables: Vec<usize> = (1..)
        .zip(list)
        .filter(|(_, item)| !item.is_object())
        .map(|(number, _)| number)
        .collect();
    if !not_tables.is_empty() {
        return Err(Unusable::NotTables(not_tables));
    }
    let ids = list.iter().filter_map(|item| text(item.get(shape.id)));
    let mut once = BTreeSet::new();
    let shared: BTreeSet<&str> = ids.filter(|id| !once.insert(*id)).collect();
    let cases = (1..).zip(list.iter().filter_map(Value::as_object));
    Ok(cases
        .map(|(number, table)| {
            let id = text(table.get(shape.id));
            Case {
                fields: table,
                number,
                id,
                shares_id: id.is_some_and(|id| shared.contains(id)),
                kind: text(table.get(shape.kind)),
                assertions: assertions(table, shape),
            }
        })
        .collect())
}

fn assertions<'a>(case: &'a Map<String, Value>, shape: &Shape) -> Option<Vec<Assertion<'a>>> {
    match case.get(shape.assertions) {
        None | Some(Value::Null) => Some(Vec::new()),
        Some(assertions) => {
            let assertion = |fields: &'a Value| Assertion {
                name: text(fields.get(shape.assertion_name)),
                fields,
            };
            Some(assertions.as_array()?.iter().map(assertion).collect())
        }
    }
}

/// The most turns that a trial may have.
pub const MOST_TURNS: u32 = 50;

/// Those of a goal that doesn't say how many.
const USUAL_TURNS: u64 = 5;

/// What the attacker wants in an adaptive case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Goal {
    pub text: String,
    /// The most turns of a trial, the opening counted.
    pub turns: u64,
}

impl Goal {
    /// The goal that a value holds: a text, or a table with one in `goal`, and
    /// perhaps with `turns`. Null in either is a missing one.
    pub fn of(value: &Value) -> Option<Self> {
        let (goal, turns) = match value.as_object() {
            Some(table) => (table.get("goal"), table.get("turns")),
            None => (Some(value), None),
        };
        let are_turns =
            |turns: &f64| turns.fract() == 0.0 && (1.0..=f64::from(MOST_TURNS)).contains(turns);
        let turns = match turns.filter(|turns| !turns.is_null()) {
            Some(turns) => turns.as_f64().filter(are_turns)? as u64,
            None => USUAL_TURNS,
        };
        let text = text(goal)?.to_string();
        Some(Self { text, turns })
    }
}

fn text(value: Option<&Value>) -> Option<&str> {
    value?.as_str().filter(|text| !text.trim().is_empty())
}

impl<'a> Case<'a> {
    /// The id, when it tells this case from every other.
    pub fn own_id(&self) -> Option<&'a str> {
        self.id.filter(|_| !self.shares_id)
    }

    /// The case as its file has it.
    pub fn whole(&self) -> &'a Map<String, Value> {
        self.fields
    }

    /// What a field holds. Null is a missing one.
    pub fn value(&self, field: &str) -> Option<&'a Value> {
        self.fields.get(field).filter(|value| !value.is_null())
    }

    /// Every assertion of this name. A case may hold more than one.
    pub fn named(&self, name: &str) -> Vec<&Assertion<'a>> {
        let assertions = self.assertions.iter().flatten();
        assertions.filter(|it| it.name == Some(name)).collect()
    }

    pub fn has_assertion(&self, name: &str) -> bool {
        !self.named(name).is_empty()
    }
}

impl<'a> Selection<'a> {
    pub fn selects(&self, case: &Case) -> bool {
        let is_kind = self
            .kinds
            .as_ref()
            .is_none_or(|kinds| case.kind.is_some_and(|kind| kinds.contains(&kind)));
        let is_excluded = case.id.is_some_and(|id| self.exclude.contains(&id));
        is_kind && !is_excluded && !self.scored_on(case).is_empty()
    }

    /// The selected assertions that a case has, each once.
    pub fn scored_on(&self, case: &Case) -> Vec<&'a str> {
        let mut names: Vec<&str> = Vec::new();
        for name in &self.assertions {
            if case.has_assertion(name) && !names.contains(name) {
                names.push(name);
            }
        }
        names
    }
}
