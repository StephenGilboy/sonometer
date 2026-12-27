//! Reads a repository's own case file, in the shape it already has, and
//! selects from it. Nothing here knows how a definition is written.

use serde_json::{Map, Value};

/// The names that a case file gives its fields.
pub struct Shape<'a> {
    /// The key that holds the list. Without it, the file is the list.
    pub list: Option<&'a str>,
    pub id: &'a str,
    pub kind: &'a str,
    pub assertions: &'a str,
    pub assertion_name: &'a str,
}

pub struct Selection<'a> {
    pub assertions: Vec<&'a str>,
    pub kinds: Option<Vec<&'a str>>,
    pub exclude: Vec<&'a str>,
}

/// One case. What isn't a text, or is blank, counts as missing.
pub struct Case<'a> {
    /// Its place in the list, from 1.
    pub number: usize,
    pub id: Option<&'a str>,
    pub kind: Option<&'a str>,
    /// The name of each assertion. `None` when the field isn't a list.
    pub assertions: Option<Vec<Option<&'a str>>>,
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
    let cases = (1..).zip(list.iter().filter_map(Value::as_object));
    Ok(cases
        .map(|(number, table)| Case {
            number,
            id: text(table.get(shape.id)),
            kind: text(table.get(shape.kind)),
            assertions: names(table, shape),
        })
        .collect())
}

fn names<'a>(case: &'a Map<String, Value>, shape: &Shape) -> Option<Vec<Option<&'a str>>> {
    match case.get(shape.assertions) {
        None | Some(Value::Null) => Some(Vec::new()),
        Some(assertions) => {
            let name = |assertion: &'a Value| text(assertion.get(shape.assertion_name));
            Some(assertions.as_array()?.iter().map(name).collect())
        }
    }
}

fn text(value: Option<&Value>) -> Option<&str> {
    value?.as_str().filter(|text| !text.trim().is_empty())
}

impl Case<'_> {
    pub fn has_assertion(&self, name: &str) -> bool {
        self.assertions
            .as_ref()
            .is_some_and(|names| names.contains(&Some(name)))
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
