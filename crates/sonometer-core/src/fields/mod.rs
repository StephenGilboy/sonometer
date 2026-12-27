//! Checks a table against a list of fields. Each field gives at most one
//! finding, and findings come out in the order of the list.

mod kind;

use crate::finding::{Check, Finding, State};
pub use kind::{Kind, is_short_name};
use serde::Deserialize;
use serde_json::{Map, Value};
use std::slice;

pub type Table = Map<String, Value>;

#[derive(Clone, Copy)]
pub struct Field {
    pub name: &'static str,
    pub required: bool,
    /// When to write it, for a reader. No check looks at this, and other checks
    /// than that of the fields can ask for one that isn't `required`.
    pub needed: &'static str,
    pub kind: Kind,
    /// One sentence that says what to write.
    pub needs: &'static str,
}

pub const fn required(name: &'static str, kind: Kind, needs: &'static str) -> Field {
    Field {
        name,
        required: true,
        needed: "Yes",
        kind,
        needs,
    }
}

pub const fn optional(name: &'static str, kind: Kind, needs: &'static str) -> Field {
    Field {
        name,
        required: false,
        needed: "No",
        kind,
        needs,
    }
}

impl Field {
    /// The same field, with an answer of its own to when it is needed.
    pub const fn needed(self, when: &'static str) -> Field {
        Field {
            needed: when,
            ..self
        }
    }
}

pub fn names(fields: &[Field]) -> Vec<&'static str> {
    fields.iter().map(|field| field.name).collect()
}

/// A field that belongs only with some value of another field, and is `refused`
/// with the rest. When that other field has a fault, `belongs` is `None`, and
/// the field is neither asked for nor refused.
pub fn only_with(belongs: Option<bool>, field: Field, refused: Field) -> Field {
    match belongs {
        Some(true) => field,
        Some(false) => refused,
        None => optional(field.name, field.kind, field.needs),
    }
}

/// What is wrong with a field, and what to do about it.
pub struct Fault {
    pub sentence: String,
    pub needs: String,
}

/// A table in a file. `path` is empty at the top of the file.
pub struct Place<'a> {
    pub file: &'a str,
    pub path: String,
    /// The full id of the eval that the table is about.
    pub eval: Option<String>,
    /// Findings already made about fields of this table or of one inside it.
    /// `check_fields` puts each out when it reaches its field. Nothing puts out
    /// one about a whole table that is sound.
    pub carried: &'a [Finding],
}

impl<'a> Place<'a> {
    pub fn top(file: &'a str) -> Place<'a> {
        Place {
            file,
            path: String::new(),
            eval: None,
            carried: &[],
        }
    }

    /// The place of a table inside this one.
    pub fn inside(&self, name: &str) -> Place<'a> {
        Place {
            file: self.file,
            path: self.path_to(name),
            eval: self.eval.clone(),
            carried: self.carried,
        }
    }

    /// The findings already made about one field.
    pub fn carried_on(&self, name: &str) -> impl Iterator<Item = Finding> {
        let field = self.path_to(name);
        let is_here = move |finding: &&Finding| finding.field.as_ref() == Some(&field);
        self.carried.iter().filter(is_here).cloned()
    }

    /// The dotted path of a field in this table.
    fn path_to(&self, name: &str) -> String {
        match self.path.as_str() {
            "" => name.to_string(),
            path => format!("{path}.{name}"),
        }
    }

    pub fn problem(&self, name: &str, fault: Fault) -> Finding {
        self.problem_on(self.path_to(name), fault)
    }

    /// A field that says something Sonometer can't look at.
    pub fn not_known(&self, name: &str, sentence: &str) -> Finding {
        let fault = Fault {
            sentence: sentence.into(),
            needs: String::new(),
        };
        Finding {
            state: State::NotKnown,
            needs: None,
            ..self.problem(name, fault)
        }
    }

    /// A problem with this table as a whole.
    pub fn problem_here(&self, fault: Fault) -> Finding {
        self.problem_on(self.path.clone(), fault)
    }

    fn problem_on(&self, field: String, fault: Fault) -> Finding {
        Finding {
            field: Some(field),
            eval: self.eval.clone(),
            ..file_problem(self.file, fault)
        }
    }
}

/// A problem with a whole file or folder.
pub fn file_problem(file: &str, fault: Fault) -> Finding {
    Finding {
        check: Check::Definition,
        state: State::Problem,
        eval: None,
        case: None,
        file: file.to_string(),
        field: None,
        sentence: fault.sentence,
        needs: Some(fault.needs),
    }
}

/// `rule` is asked about each field that has no fault of its own, for rules
/// that look beyond the field's value.
pub fn check_fields(
    place: &Place,
    table: &Table,
    fields: &[Field],
    rule: impl Fn(&str) -> Option<Fault>,
) -> Vec<Finding> {
    fields
        .iter()
        .flat_map(|field| {
            let fault = own_fault(table, field).or_else(|| rule(field.name));
            let problem = fault.map(|fault| place.problem(field.name, fault));
            problem.into_iter().chain(place.carried_on(field.name))
        })
        .collect()
}

fn own_fault(table: &Table, field: &Field) -> Option<Fault> {
    let wrong = match table.get(field.name) {
        Some(value) => field.kind.fault(value)?,
        None if field.required => "is missing",
        None => return None,
    };
    Some(Fault {
        sentence: format!("`{}` {wrong}.", field.name),
        needs: field.needs.into(),
    })
}

/// Checks a table inside a table. When `field` itself has a fault, nothing
/// inside it is looked at.
pub fn check_table(
    place: &Place,
    table: &Table,
    field: &Field,
    check: impl Fn(&Place, &Table) -> Vec<Finding>,
) -> Vec<Finding> {
    let fields = slice::from_ref(field);
    match sound(table, fields, field.name).and_then(Value::as_object) {
        Some(inner) => check(&place.inside(field.name), inner),
        None => check_fields(place, table, fields, |_| None),
    }
}

/// Names to show in a sentence, each once, such as "`a`, `b`".
pub fn listed(names: &[&str]) -> String {
    let is_first = |(index, name): &(usize, &&str)| !names[..*index].contains(name);
    let once = names.iter().enumerate().filter(is_first);
    let quoted: Vec<String> = once.map(|(_, name)| format!("`{name}`")).collect();
    quoted.join(", ")
}

/// One problem for each name that is not `known`, in order of name.
pub fn check_unknown(place: &Place, table: &Table, known: &[&str]) -> Vec<Finding> {
    table
        .keys()
        .filter(|name| !known.contains(&name.as_str()))
        .map(|name| {
            place.problem(
                name,
                Fault {
                    sentence: "Sonometer does not know this field.".into(),
                    needs: "Correct its name, or remove it.".into(),
                },
            )
        })
        .collect()
}

/// Whether a field that isn't there may be one of the unknown ones, with its
/// name misspelt.
pub fn may_be_misspelt(table: &Table, name: &str, known: &[&str]) -> bool {
    let is_unknown = |it: &String| !known.contains(&it.as_str());
    !table.contains_key(name) && table.keys().any(is_unknown)
}

/// Whether an unknown field may hold items of a list of tables, with the list's
/// name misspelt. One header of several may be, so it is asked even when the
/// list is there. Then a table counts, alone or in a list, and nothing else.
pub fn may_miss_items(table: &Table, name: &str, known: &[&str]) -> bool {
    let holds_a_table = |value: &Value| match value {
        Value::Array(list) => list.iter().any(Value::is_object),
        value => value.is_object(),
    };
    let mut fields = table.iter();
    may_be_misspelt(table, name, known)
        || fields.any(|(it, value)| !known.contains(&it.as_str()) && holds_a_table(value))
}

/// A field's value, when it is there and has no fault of its own.
pub fn sound<'a>(table: &'a Table, fields: &[Field], name: &str) -> Option<&'a Value> {
    let field = fields.iter().find(|field| field.name == name)?;
    table
        .get(name)
        .filter(|value| field.kind.fault(value).is_none())
}

pub fn sound_text(table: &Table, fields: &[Field], name: &str) -> Option<String> {
    Some(sound(table, fields, name)?.as_str()?.to_string())
}

/// The texts in a list of them, when it has no fault of its own.
pub fn sound_texts<'a>(table: &'a Table, fields: &[Field], name: &str) -> Option<Vec<&'a str>> {
    let texts = sound(table, fields, name)?.as_array()?;
    Some(texts.iter().filter_map(Value::as_str).collect())
}

/// A field that holds a name from the catalogue, as that name's value.
pub fn sound_name<'a, T: Deserialize<'a>>(
    table: &'a Table,
    fields: &[Field],
    name: &str,
) -> Option<T> {
    T::deserialize(sound(table, fields, name)?).ok()
}

/// The items of a list of tables. No list is an empty one, and `None` is
/// something that is not a list of tables.
pub fn items<'a>(table: &'a Table, name: &str) -> Option<Vec<&'a Table>> {
    match table.get(name) {
        None => Some(Vec::new()),
        Some(Value::Array(list)) => list.iter().map(Value::as_object).collect(),
        Some(_) => None,
    }
}

/// The items of a list of tables, each with its place. `label` names an item,
/// and one with no label is named by its position from 1. `None` is as in
/// `items`.
pub fn item_places<'a, 'b>(
    place: &Place<'b>,
    table: &'a Table,
    name: &str,
    label: impl Fn(&'a Table) -> Option<&'a str>,
) -> Option<Vec<(Place<'b>, &'a Table)>> {
    let with_place = |(index, item): (usize, &'a Table)| {
        let label = label(item).map_or_else(|| (index + 1).to_string(), str::to_string);
        let place = Place {
            file: place.file,
            path: format!("{}.{label}", place.path_to(name)),
            eval: place.eval.clone(),
            carried: place.carried,
        };
        (place, item)
    };
    let items = items(table, name)?.into_iter().enumerate();
    Some(items.map(with_place).collect())
}

/// Checks each item of a list of tables. `label` is as in `item_places`.
pub fn check_items<'a>(
    place: &Place,
    table: &'a Table,
    list: &Field,
    label: impl Fn(&'a Table) -> Option<&'a str>,
    check: impl Fn(&Place, usize, &'a Table) -> Vec<Finding>,
) -> Vec<Finding> {
    let Some(items) = item_places(place, table, list.name, label) else {
        return check_fields(place, table, slice::from_ref(list), |_| None);
    };
    let check_item =
        |(index, (place, item)): (usize, (Place, &'a Table))| check(&place, index, item);
    items.into_iter().enumerate().flat_map(check_item).collect()
}
