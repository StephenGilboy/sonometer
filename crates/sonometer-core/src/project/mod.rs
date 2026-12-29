//! A project file: a project and its evals.

mod about;
mod adapted;
mod asks;
mod assertions;
mod case_file;
mod cases;
mod configured;
mod control;
mod definition;
mod digested;
mod eval;
mod files;
mod filled;
mod fit;
mod inputs;
mod judge;
mod made;
mod questions;
mod roles;
mod shown;
mod validation_set;

use crate::fields::{
    Fault, Field, Kind, Place, Table, check_fields, check_items, check_table, check_unknown,
    is_short_name, item_places, items, may_miss_items, names, optional, required, sound,
};
use crate::finding::Finding;
use crate::repository::{DataFile, Exception};
pub use about::{About, Entry, about};
pub use adapted::{Adapted, NotGiven, Own, Planted, adapted, not_given};
pub use asks::{Asks, asks};
pub use assertions::{names_in_braces, own_assertions, use_advice};
pub use case_file::{Cases, SelectedCase};
pub(crate) use configured::{Configured, configured};
pub use definition::{Definition, Scoring, Unusable};
pub use digested::{Digested, digested};
pub use files::{FileKind, NamedFile, files_of, named_files};
pub use filled::{filled, places};
pub use made::{Faulty, made_goal};
pub use questions::{Judging, Questions, Tested, questions};
use serde_json::Value;
pub use shown::{ShownField, ShownTable, shown_tables};
use std::collections::{BTreeMap, BTreeSet};

const PROJECT: Field = required(
    "project",
    Kind::Table,
    "Write [project] on a line of its own, with `slug` and `name` below it.",
);

const FIELDS: &[Field] = &[
    SLUG,
    required(
        "name",
        Kind::Text,
        "Write the project's name as people know it.",
    ),
    optional(
        "description",
        Kind::AnyText,
        "Write what this project is about, or remove this field.",
    ),
];

/// A project's, and an eval's.
const SLUG: Field = required(
    "slug",
    Kind::ShortName,
    "Write a name made of a to z, 0 to 9 and hyphens that starts with a letter.",
);

const EVALS: Field = optional(
    "eval",
    Kind::Tables,
    "Start each one with [[eval]] on a line of its own.",
);

/// The fields at the top of the file.
const TOP: &[Field] = &[PROJECT, EVALS];

/// What a project file is compared with.
pub struct Known<'a> {
    /// The ids that exist, or `None` when they can't be told.
    pub requirements: Option<BTreeSet<&'a str>>,
    /// The files that the caller found.
    pub files: &'a BTreeMap<String, DataFile>,
    /// The ones that count, for any eval.
    pub exceptions: &'a [Exception],
}

/// The full id of every eval, or `None` when a fault leaves some of them
/// unknown.
pub fn evals(file_name: &str, table: &Table) -> Option<Vec<String>> {
    let project = table.get(PROJECT.name)?.as_object().and_then(slug)?;
    if short_name(file_name) != Some(project) {
        return None;
    }
    full_ids(file_name, table)
}

/// Which cases an eval tests.
#[derive(Debug)]
pub struct Eval {
    /// The path of its project file.
    pub file: String,
    /// Its own path in that file, such as `eval.planted-text`.
    pub field: String,
    /// The full id, or `None` when a fault leaves it unknown.
    pub id: Option<String>,
    /// The case file's path, or `private:` and the name of a private set.
    /// `None` when neither can be told.
    pub case_set: Option<String>,
    /// `None` when they can't be told, because they can't be read or a problem
    /// was found first.
    pub cases: Option<Cases>,
    /// What a run of it would be about. `None` when a part of that can't be told.
    pub about: Option<About>,
    /// Whether it names a validation set that is there and can't be read. The
    /// finding about that is on the file, so it names no eval.
    pub has_unreadable_validation_set: bool,
    /// Whether an unknown field, its own or at the top of its file, may hold a
    /// control of it.
    pub may_miss_controls: bool,
}

/// Every eval in a project file, in its order, each with its table.
pub fn evals_with_cases<'a>(
    file: &str,
    file_name: &str,
    table: &'a Table,
    known: &Known,
) -> Vec<(Eval, &'a Table)> {
    let places = item_places(&Place::top(file), table, "eval", slug);
    let may_miss_evals = may_miss_items(table, EVALS.name, &names(TOP));
    let eval = |(place, table): (Place, &'a Table)| {
        let eval = Eval {
            file: file.to_string(),
            field: place.path,
            id: full_id(file_name, table),
            case_set: table
                .get(cases::CASES.name)
                .and_then(Value::as_object)
                .and_then(cases::case_set),
            cases: case_file::cases(table, known),
            about: about(table, known),
            has_unreadable_validation_set: validation_set::is_unreadable(table, known),
            may_miss_controls: may_miss_evals || eval::may_miss_controls(table),
        };
        (eval, table)
    };
    places.unwrap_or_default().into_iter().map(eval).collect()
}

/// The full id of each eval, by the file's name, or `None` when one has none
/// or when the file may hold an eval that can't be seen.
pub fn full_ids(file_name: &str, table: &Table) -> Option<Vec<String>> {
    let evals = all_evals(table)?.into_iter();
    evals.map(|eval| full_id(file_name, eval)).collect()
}

/// The eval with this full id, when exactly one has it.
pub fn eval_of<'a>(file_name: &str, table: &'a Table, id: &str) -> Option<&'a Table> {
    let mut evals = items(table, EVALS.name)?;
    evals.retain(|eval| full_id(file_name, eval).as_deref() == Some(id));
    match evals[..] {
        [eval] => Some(eval),
        _ => None,
    }
}

/// The requirements that the evals name, or `None` when they may name more
/// than can be seen.
pub fn named_requirements(table: &Table) -> Option<Vec<&str>> {
    let evals = all_evals(table)?.into_iter();
    let named: Option<Vec<_>> = evals.map(eval::named_requirements).collect();
    Some(named?.concat())
}

/// `None` when the list has a fault, or may have its name misspelt.
fn all_evals(table: &Table) -> Option<Vec<&Table>> {
    if may_miss_items(table, EVALS.name, &names(TOP)) {
        return None;
    }
    items(table, "eval")
}

fn full_id(file_name: &str, eval: &Table) -> Option<String> {
    Some(format!("{}/{}", short_name(file_name)?, slug(eval)?))
}

pub fn check(file: &str, file_name: &str, table: &Table, known: &Known) -> Vec<Finding> {
    let top = Place::top(file);
    let project = short_name(file_name);
    let slugs: Vec<Option<&str>> = items(table, "eval")
        .unwrap_or_default()
        .into_iter()
        .map(slug)
        .collect();
    let check_eval = |place: &Place, index: usize, eval: &Table| {
        let slug = slugs[index];
        let place = Place {
            path: place.path.clone(),
            eval: full_id(file_name, eval),
            ..*place
        };
        // Every repeat has the same `field`, so only the first one is reported.
        let uses_before = slugs[..index].iter().filter(|it| **it == slug).count();
        let carried = [
            fit::check(&place, eval, known),
            validation_set::check(&place, eval, known),
        ]
        .concat();
        let place = Place {
            carried: &carried,
            ..place
        };
        eval::check(&place, eval, uses_before == 1, known)
    };
    [
        check_table(&top, table, &PROJECT, |place, table| {
            check_project(place, project, table)
        }),
        check_items(&top, table, &EVALS, slug, check_eval),
        check_unknown(&top, table, &names(TOP)),
    ]
    .concat()
}

/// The project's part of its evals' full ids, from the name of its file.
fn short_name(file_name: &str) -> Option<&str> {
    file_name
        .strip_suffix(".toml")
        .filter(|name| is_short_name(name))
}

fn slug(table: &Table) -> Option<&str> {
    sound(table, &[SLUG], SLUG.name)?.as_str()
}

fn check_project(place: &Place, file_name: Option<&str>, project: &Table) -> Vec<Finding> {
    let slug = slug(project);
    let rule = |name: &str| {
        let file_name = file_name.filter(|_| name == SLUG.name)?;
        (slug != Some(file_name)).then(|| Fault {
            sentence: "`slug` is not the same as this file's name.".into(),
            needs: format!("Write `slug = \"{file_name}\"`, or rename the file."),
        })
    };
    let own = match file_name {
        Some(_) => check_fields(place, project, FIELDS, rule),
        // No slug could be right, so what is there is not looked at.
        None => {
            let fault = Fault {
                sentence: "This file's name is not a short name.".into(),
                needs: "Rename the file with a to z, 0 to 9 and hyphens, starting with a letter, such as `the-chat.toml`.".into(),
            };
            let others = check_fields(place, project, &FIELDS[1..], rule);
            [vec![place.problem(SLUG.name, fault)], others].concat()
        }
    };
    [own, check_unknown(place, project, &names(FIELDS))].concat()
}
