//! What an eval's cases come to, and where `[eval.cases]` doesn't fit them.

use super::assertions::toml_key;
use super::fit::{self, Coverage};
use super::{Known, cases};
use crate::cases::{Case, Selection, Shape, Unusable, read};
use crate::fields::{Fault, Place, Table, listed};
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
    pub is_adaptive: bool,
    /// The first control that covers it, by its position from 1.
    pub control: Option<usize>,
}

/// A case file that holds cases, with what the definition says of it.
pub struct CaseFile<'a> {
    pub shape: Shape<'a>,
    pub selection: Selection<'a>,
    pub cases: Vec<Case<'a>>,
}

impl<'a> CaseFile<'a> {
    pub fn selected(&self) -> Vec<&Case<'a>> {
        self.cases
            .iter()
            .filter(|case| self.selects(case))
            .collect()
    }

    pub fn selects(&self, case: &Case) -> bool {
        self.selection.selects(case)
    }

    pub fn has_id(&self, id: &str) -> bool {
        self.cases.iter().any(|case| case.id == Some(id))
    }

    /// Whether exactly one case has this id.
    pub fn has_one(&self, id: &str) -> bool {
        self.cases.iter().any(|case| case.own_id() == Some(id))
    }

    /// Whether `check` reports an id. What isn't found may be that very one.
    pub fn has_faulty_id(&self) -> bool {
        let selected = self.selected();
        let is_missing = selected.iter().any(|case| case.id.is_none());
        !selected.is_empty() && (is_missing || used_twice(&self.cases).is_some())
    }
}

/// `None` when the file can't be read, or when `[eval.cases]` has a problem.
/// Nobody can say then which cases were meant.
fn open<'a>(table: &'a Table, known: &Known<'a>) -> Option<Result<CaseFile<'a>, Unusable>> {
    if !cases::check_table_alone(&Place::top(""), table, known).is_empty() {
        return None;
    }
    let path = cases::file(table)?;
    let file = known.files.get(path)?.value(path).ok()?;
    let shape = cases::shape(table);
    let selection = cases::selection(table)?;
    Some(read(file, &shape).map(|cases| CaseFile {
        shape,
        selection,
        cases,
    }))
}

/// The eval's case file, or `None` when its cases can't be told.
pub fn of<'a>(eval: &'a Table, known: &Known<'a>) -> Option<CaseFile<'a>> {
    open(eval.get(cases::CASES.name)?.as_object()?, known)?.ok()
}

/// The eval's cases, or `None` when they can't be told.
pub fn cases(eval: &Table, known: &Known) -> Option<Cases> {
    let file = of(eval, known)?;
    let coverage = Coverage::of(eval);
    let texts = |names: Vec<&str>| names.into_iter().map(str::to_string).collect();
    let selected = file.selected().into_iter().map(|case| SelectedCase {
        id: case.id.map(str::to_string),
        assertions: texts(file.selection.scored_on(case)),
        is_adaptive: file.shape.is_adaptive(case),
        control: coverage.controls(&file, case).first().copied(),
    });
    Some(Cases {
        total: file.cases.len(),
        selected: selected.collect(),
    })
}

/// Where `[eval.cases]` doesn't fit the case file, in the order of its fields.
pub fn check(place: &Place, eval: &Table, table: &Table, known: &Known) -> Vec<Finding> {
    match open(table, known) {
        None => Vec::new(),
        Some(Err(why)) => vec![unusable(place, cases::shape(table).list, &why)],
        Some(Ok(file)) => check_cases(place, eval, &file),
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

fn check_cases(place: &Place, eval: &Table, file: &CaseFile) -> Vec<Finding> {
    let CaseFile {
        shape,
        selection,
        cases,
    } = file;
    let selected = file.selected();
    if selected.is_empty() {
        return vec![place.problem("select", none_selected(cases.len()))];
    }
    let faulty = |is_faulty: fn(&Case) -> bool| cases.iter().filter(|it| is_faulty(it)).collect();
    let missing = "is missing, blank or not text in";

    let no_id = selected.into_iter().filter(|it| it.id.is_none()).collect();
    let id = about(place, "file", no_id, |cases| Fault {
        sentence: format!("The field `{}` {missing} the selected {cases}.", shape.id),
        needs: write_text("an id", "id"),
    });
    let twice = used_twice(cases).map(|fault| place.problem("file", fault));
    let ids: Vec<Finding> = id.into_iter().chain(twice).collect();

    let no_kind = match selection.kinds {
        Some(_) => faulty(|case| case.kind.is_none()),
        None => Vec::new(),
    };
    let kind = about(place, "kind", no_kind, |cases| Fault {
        sentence: format!("The field `{}` {missing} the {cases}.", shape.kind),
        needs: write_text("a kind", "kind"),
    });

    let no_list = faulty(|case| case.assertions.is_none());
    let list = about(place, "assertions", no_list, |cases| {
        Fault {
        sentence: format!("The field `{}` is not a list in the {cases}.", shape.assertions),
        needs: "Write a list of assertions there, or write `assertions` with the name of the field that holds them.".into(),
    }
    });
    let no_name = faulty(|case| {
        let mut assertions = case.assertions.iter().flatten();
        assertions.any(|assertion| assertion.name.is_none())
    });
    let name = about(place, "assertion_name", no_name, |cases| Fault {
        sentence: format!(
            "The field `{}` {missing} an assertion of the {cases}.",
            shape.assertion_name
        ),
        needs: write_text("a name", "assertion_name"),
    });

    let repeated = selection.assertions.iter().enumerate();
    let repeated = repeated.filter(|(index, name)| !selection.assertions[..*index].contains(name));
    let repeated = repeated.filter_map(|(_, name)| {
        let is_repeated = |case: &&Case| case.named(name).len() > 1;
        let cases = file.selected().into_iter().filter(is_repeated).collect();
        about(place, "assertions", cases, |cases| {
            twice_in_one_case(name, cases)
        })
    });

    let mut no_goal = fit::played(eval, file);
    no_goal.retain(|case| shape.lacks_goal(case));
    let goal = shape.adaptive.and_then(|field| {
        about(place, "adaptive", no_goal, |cases| Fault {
            sentence: format!(
                "The field `{field}` has no goal for the attacker, or a number of `turns` that is not a whole number from 1 to 50, in the {cases}."
            ),
            needs: "Write the goal in each, as text in quotes or as `{ \"goal\": \"…\", \"turns\": 5 }`, or null in a case that is not adaptive.".into(),
        })
    });

    // What isn't found may be the very one that has a fault, so it is said
    // only when none has.
    let select = place.inside("select");
    let unused = |name: &&str| !cases.iter().any(|case| case.has_assertion(name));
    let names = selection.assertions.iter().copied().filter(unused);
    let names = absent("assertions", "name", names.collect())
        .filter(|_| list.is_none() && name.is_none())
        .map(|fault| select.problem("assertions", fault));
    let no_case = |id: &&str| !file.has_id(id);
    let exclude = selection.exclude.iter().copied().filter(no_case);
    let exclude = absent("exclude", "id", exclude.collect())
        .filter(|_| !file.has_faulty_id())
        .map(|fault| select.problem("exclude", fault));

    ids.into_iter()
        .chain(kind)
        .chain(list)
        .chain(name)
        .chain(repeated)
        .chain(goal)
        .chain(names)
        .chain(exclude)
        .collect()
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

fn used_twice(cases: &[Case]) -> Option<Fault> {
    let ids: Vec<&str> = cases.iter().filter_map(|case| case.id).collect();
    let is_repeat = |(index, id): &(usize, &&str)| ids[..*index].contains(id);
    let repeats = ids.iter().enumerate().filter(is_repeat);
    let repeats: Vec<&str> = repeats.map(|(_, id)| *id).collect();
    (!repeats.is_empty()).then(|| Fault {
        sentence: format!(
            "The case file uses an id more than once: {}.",
            listed(&repeats)
        ),
        needs: "Give each case an id of its own.".into(),
    })
}

fn twice_in_one_case(assertion: &str, cases: &str) -> Fault {
    let another = format!("{assertion}-2");
    let table = toml_key(&another);
    Fault {
        sentence: format!(
            "The assertion `{assertion}` is more than once in the selected {cases}, and a trial has only one score for each assertion."
        ),
        needs: format!(
            "Keep only one of them if they look for the same thing. If not, give each its own name in the case file, such as `{another}`. In every eval that uses this case file, add [eval.assertions.{table}] with the same fields, and add that name to `assertions` in `select`."
        ),
    }
}

pub fn absent(field: &str, what: &str, names: Vec<&str>) -> Option<Fault> {
    (!names.is_empty()).then(|| Fault {
        sentence: format!(
            "`{field}` names what no case in the case file has: {}.",
            listed(&names)
        ),
        needs: format!("Correct each {what}, or remove it."),
    })
}

fn write_text(what: &str, field: &str) -> String {
    format!(
        "Write {what} in each, as text in quotes, or write `{field}` with the name of the field that holds it."
    )
}

/// One problem for all the cases that share a fault. `fault` is given their
/// names, such as "case `a`" or "cases `a`, number 2".
pub fn about(
    place: &Place,
    field: &str,
    cases: Vec<&Case>,
    fault: impl Fn(&str) -> Fault,
) -> Option<Finding> {
    let name = |case: &&Case| match case.own_id() {
        Some(id) => format!("`{id}`"),
        None => format!("number {}", case.number),
    };
    let names: Vec<String> = cases.iter().map(name).collect();
    let (what, case) = match cases[..] {
        [] => return None,
        [case] => ("case", case.own_id().map(str::to_string)),
        _ => ("cases", None),
    };
    let fault = fault(&format!("{what} {}", names.join(", ")));
    Some(Finding {
        case,
        ..place.problem(field, fault)
    })
}
