//! What an eval's cases come to, and where `[eval.cases]` doesn't fit them.

use super::{Known, cases};
use crate::cases::{Case, Selection, Shape, Unusable, read};
use crate::fields::{Fault, Place, Table};
use crate::finding::Finding;

/// The cases that an eval tests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cases {
    /// How many the case file holds.
    pub total: usize,
    pub selected: Vec<SelectedCase>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedCase {
    /// `None` when it has none, which is a problem.
    pub id: Option<String>,
    /// The selected assertions it has, in the order they are selected.
    pub assertions: Vec<String>,
}

/// A case file that could be read, with what the definition says of it.
struct CaseFile<'a> {
    shape: Shape<'a>,
    selection: Selection<'a>,
    cases: Result<Vec<Case<'a>>, Unusable>,
}

/// `None` when the file can't be read, or when `[eval.cases]` has a problem.
/// Nobody can say then which cases were meant.
fn open<'a>(table: &'a Table, known: &Known<'a>) -> Option<CaseFile<'a>> {
    if !cases::check_table_alone(&Place::top(""), table, known).is_empty() {
        return None;
    }
    let path = cases::file(table)?;
    let file = known.files.get(path)?.value(path).ok()?;
    let shape = cases::shape(table);
    let cases = read(file, &shape);
    Some(CaseFile {
        cases,
        shape,
        selection: cases::selection(table)?,
    })
}

/// The eval's cases, or `None` when they can't be told.
pub fn cases(eval: &Table, known: &Known) -> Option<Cases> {
    let file = open(eval.get(cases::CASES.name)?.as_object()?, known)?;
    let cases = file.cases.ok()?;
    let selected = cases
        .iter()
        .filter(|case| file.selection.selects(case))
        .map(|case| SelectedCase {
            id: case.id.map(str::to_string),
            assertions: file
                .selection
                .scored_on(case)
                .into_iter()
                .map(str::to_string)
                .collect(),
        })
        .collect();
    Some(Cases {
        total: cases.len(),
        selected,
    })
}

/// Where `[eval.cases]` doesn't fit the case file.
pub fn check(place: &Place, table: &Table, known: &Known) -> Vec<Finding> {
    let Some(file) = open(table, known) else {
        return Vec::new();
    };
    let is_selected = |case: &Case| file.selection.selects(case);
    match &file.cases {
        Err(why) => vec![unusable(place, file.shape.list, why)],
        Ok(cases) if !cases.iter().any(is_selected) => {
            vec![place.problem("select", none_selected(cases.len()))]
        }
        Ok(_) => Vec::new(),
    }
}

fn unusable(place: &Place, list: Option<&str>, why: &Unusable) -> Finding {
    let (field, sentence, needs) = match (why, list) {
        (Unusable::NoList, Some(key)) => (
            "list",
            format!("The case file has no list of cases under `{key}`."),
            "Correct `list`, or remove it if the file itself is the list.",
        ),
        (Unusable::NoList, None) => (
            "file",
            "The case file is not a list of cases.".into(),
            "Write `list` with the name of the key that holds them, or name another file.",
        ),
        (Unusable::NotTables(numbers), _) => {
            let numbers: Vec<String> = numbers.iter().map(|it| format!("number {it}")).collect();
            (
                "file",
                format!(
                    "Something in the list of cases has no named fields: {}.",
                    numbers.join(", ")
                ),
                "Write each case in braces, such as `{ \"id\": \"tide-table\" }`.",
            )
        }
    };
    let needs = needs.into();
    place.problem(field, Fault { sentence, needs })
}

fn none_selected(total: usize) -> Fault {
    if total == 0 {
        return Fault {
            sentence: "The case file holds no cases.".into(),
            needs: "Add them to the file.".into(),
        };
    }
    Fault {
        sentence: format!("No case is selected, out of the {total} in the case file."),
        needs:
            "Correct `select`, or the names of the fields that hold a case's kind and assertions."
                .into(),
    }
}
