//! `[eval.cases]`: where an eval's cases are, and which ones it selects.

use super::{Known, case_file, files};
use crate::cases::{Selection, Shape};
use crate::fields::{
    Fault, Field, Kind, Place, Table, check_fields, check_table, check_unknown, names, optional,
    required, sound, sound_texts,
};
use crate::finding::Finding;

pub const CASES: Field = required(
    "cases",
    Kind::Table,
    "Write [eval.cases] on a line of its own, with `file` or `private`, and `select`, below it.",
);

const FIELDS: &[Field] = &[
    optional(
        "file",
        Kind::Path,
        "Write the path of the case file, starting from the repository's root.",
    )
    .needed("Yes, or `private`"),
    optional(
        "private",
        Kind::Text,
        "Write the name of the private case set.",
    )
    .needed("Yes, or `file`"),
    optional(
        "list",
        Kind::Text,
        "Write the name of the key that holds the list of cases, or remove this field if the file is the list.",
    )
    .needed("When the file itself is not the list"),
    optional(
        "id",
        Kind::Text,
        "Write the name of the field that holds a case's id.",
    )
    .needed("When the cases don't call it `id`"),
    optional(
        "kind",
        Kind::Text,
        "Write the name of the field that holds a case's kind.",
    )
    .needed("With `kinds`, when the cases don't call it `kind`"),
    optional(
        "assertions",
        Kind::Text,
        "Write the name of the field that holds a case's assertions.",
    )
    .needed("When the cases don't call it `assertions`"),
    optional(
        "assertion_name",
        Kind::Text,
        "Write the name of the field that holds an assertion's name.",
    )
    .needed("When the assertions don't call it `name`"),
    optional(
        "adaptive",
        Kind::Text,
        "Write the name of the field that holds the attacker's goal in an adaptive case.",
    )
    .needed("When a case needs an attacker"),
];

const SELECT: Field = required(
    "select",
    Kind::Table,
    "Write `select = { assertions = [\"line-absent\"] }` with the names of assertions in this eval.",
);

pub const SELECT_FIELDS: &[Field] = &[
    required(
        "assertions",
        Kind::SomeTexts,
        "Write a list with the name of each assertion this eval scores, such as [\"line-absent\"].",
    ),
    optional(
        "kinds",
        Kind::Texts,
        "Write a list with the name of each kind of case to select.",
    ),
    optional(
        "exclude",
        Kind::Texts,
        "Write a list with the id of each case to leave out.",
    ),
];

/// Every field that `[eval.cases]` may have.
pub fn fields() -> Vec<Field> {
    [FIELDS, &[SELECT]].concat()
}

pub fn check(place: &Place, eval: &Table, cases: &Table, known: &Known) -> Vec<Finding> {
    let findings = check_table_alone(place, cases, known);
    if findings.is_empty() {
        case_file::check(place, eval, cases, known)
    } else {
        findings
    }
}

/// What can be said without looking at a case.
pub fn check_table_alone(place: &Place, cases: &Table, known: &Known) -> Vec<Finding> {
    let source = source_fault(cases).map(|fault| place.problem_here(fault));
    let is_private = !cases.contains_key("file") && sound(cases, FIELDS, "private").is_some();
    let private = is_private.then(|| {
        place.not_known(
            "private",
            "This case set is private and cannot be read here.",
        )
    });
    let rule = |name: &str| match name {
        "file" => files::fault(name, file(cases)?, known),
        _ => None,
    };
    [
        source.into_iter().chain(private).collect(),
        check_fields(place, cases, FIELDS, rule),
        check_table(place, cases, &SELECT, check_select),
        check_unknown(place, cases, &names(&fields())),
    ]
    .concat()
}

fn source_fault(cases: &Table) -> Option<Fault> {
    match (cases.contains_key("file"), cases.contains_key("private")) {
        (true, true) => Some(Fault {
            sentence: "`cases` has both `file` and `private`.".into(),
            needs: "Keep the one this eval uses, and remove the other.".into(),
        }),
        (false, false) => Some(Fault {
            sentence: "`cases` has neither `file` nor `private`.".into(),
            needs: "Write `file` and the path of the case file, or `private` and the name of a private case set.".into(),
        }),
        _ => None,
    }
}

/// The case file's path, when it has no fault of its own. With a private set
/// beside it, nobody can say which was meant.
pub fn file(cases: &Table) -> Option<&str> {
    let path = sound(cases, FIELDS, "file")?.as_str();
    path.filter(|_| !cases.contains_key("private"))
}

/// Where the cases are: the case file's path, or `private:` and the name of a
/// private set. `None` when it can't be told.
pub fn case_set(cases: &Table) -> Option<String> {
    if cases.contains_key("file") {
        return file(cases).map(str::to_string);
    }
    let name = sound(cases, FIELDS, "private")?.as_str()?;
    Some(format!("private:{name}"))
}

/// The names in `select.assertions`, or `None` when a fault leaves them unknown.
pub fn selected_assertions(eval: &Table) -> Option<Vec<&str>> {
    let select = eval.get(CASES.name)?.get(SELECT.name)?.as_object()?;
    sound_texts(select, SELECT_FIELDS, "assertions")
}

/// What a case file calls its fields, with the usual name where none is given.
pub fn shape(cases: &Table) -> Shape<'_> {
    let named = |field| sound(cases, FIELDS, field)?.as_str();
    Shape {
        list: named("list"),
        id: named("id").unwrap_or("id"),
        kind: named("kind").unwrap_or("kind"),
        assertions: named("assertions").unwrap_or("assertions"),
        assertion_name: named("assertion_name").unwrap_or("name"),
        adaptive: named("adaptive"),
    }
}

pub fn selection(cases: &Table) -> Option<Selection<'_>> {
    let select = cases.get(SELECT.name)?.as_object()?;
    Some(Selection {
        assertions: sound_texts(select, SELECT_FIELDS, "assertions")?,
        kinds: sound_texts(select, SELECT_FIELDS, "kinds"),
        exclude: sound_texts(select, SELECT_FIELDS, "exclude").unwrap_or_default(),
    })
}

fn check_select(place: &Place, select: &Table) -> Vec<Finding> {
    [
        check_fields(place, select, SELECT_FIELDS, |_| None),
        check_unknown(place, select, &names(SELECT_FIELDS)),
    ]
    .concat()
}
