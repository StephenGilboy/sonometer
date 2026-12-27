//! What `check_repository` says about a project file.

#[path = "project/assertions.rs"]
mod assertions;
#[path = "project/cases.rs"]
mod cases;
#[path = "project/control.rs"]
mod control;
#[path = "project/eval.rs"]
mod eval;
#[path = "project/files.rs"]
mod files;
#[path = "project/roles.rs"]
mod roles;
mod terms;
mod the_chat;
mod unread;

use serde_json::{Value, json};
use sonometer_core::finding::{Check, Finding, State};
use sonometer_core::repository::{Blocked, Definitions, Folder, SourceFile, named_files};
use std::collections::BTreeMap;
use terms::assert_plain;
use the_chat::example;
use unread::check_unread;

const SHORT_NAME: &str =
    "Write a name made of a to z, 0 to 9 and hyphens that starts with a letter.";
const UNKNOWN: &str = "Sonometer does not know this field. Correct its name, or remove it.";
const NO_REQUIREMENT: &str = "`requirements` names what `.sonometer/requirements.toml` does not have: `R1`. Correct each id, or add the requirement to that file.";

/// The file with one value put at a dotted path, or removed from it.
fn changed(mut file: Value, path: &str, value: Option<Value>) -> Value {
    let (parent, name) = path.rsplit_once('.').unwrap_or(("", path));
    let table = parent
        .split('.')
        .filter(|part| !part.is_empty())
        .fold(&mut file, |at, part| match part.parse::<usize>() {
            Ok(index) => &mut at[index],
            Err(_) => &mut at[part],
        });
    match (table.as_object_mut(), value) {
        (Some(table), Some(value)) => table.insert(name.into(), value),
        (Some(table), None) => table.remove(name),
        (None, _) => unreachable!("no table at {parent:?}"),
    };
    file
}

/// The example with one value of its eval changed or removed.
fn eval_with(path: &str, value: Option<Value>) -> Value {
    changed(example(), &format!("eval.0.{path}"), value)
}

fn parsed(value: Value) -> SourceFile {
    let Value::Object(table) = value else {
        unreachable!("a file is a table: {value}")
    };
    SourceFile::Parsed(table)
}

fn definitions(name: &str, project: Value) -> Definitions {
    let requirement = json!({ "id": "R1", "text": "It never lies.", "source": "docs/a.md" });
    Definitions {
        sonometer: parsed(json!({ "format": 1, "slug": "harbour-desk", "name": "Harbour desk" })),
        requirements: parsed(json!({ "requirement": [requirement] })),
        projects: Folder::Open(BTreeMap::from([(name.to_string(), parsed(project))])),
        exceptions: SourceFile::Missing,
    }
}

/// What is said when every file that the definitions name was found.
fn check(definitions: Definitions) -> Vec<Finding> {
    let root = Folder::Open(definitions);
    let found: Vec<String> = named_files(&root).into_iter().map(|it| it.path).collect();
    check_with(&root, &found)
}

/// Every test gets its findings here, so every sentence takes the terms test.
fn check_with(root: &Folder<Definitions>, found: &[String]) -> Vec<Finding> {
    let findings = check_unread(root, found).findings;
    for finding in &findings {
        assert_eq!((finding.check, &finding.case), (Check::Definition, &None));
        // Nothing would let a private set be read, so nothing is asked for.
        let is_problem = finding.state == State::Problem;
        assert!(is_problem || finding.state == State::NotKnown);
        assert_eq!(finding.needs.is_some(), is_problem);
        let needs = finding.needs.as_deref();
        for sentence in [finding.sentence.as_str()].into_iter().chain(needs) {
            assert!(sentence.ends_with('.'), "not a sentence: {sentence:?}");
            assert_plain(sentence);
        }
    }
    findings
}

/// Each finding's field and what it says, all of them in `the-chat.toml`.
fn found(project: Value) -> Vec<(String, String)> {
    check(definitions("the-chat.toml", project))
        .into_iter()
        .map(|finding| {
            assert_eq!(finding.file, ".sonometer/projects/the-chat.toml");
            let needs = finding.needs.unwrap_or_default();
            (
                finding.field.unwrap_or_default(),
                format!("{} {needs}", finding.sentence),
            )
        })
        .collect()
}

fn fields(project: Value) -> Vec<String> {
    found(project).into_iter().map(|(field, _)| field).collect()
}

/// Each finding's eval and field.
fn evals(findings: Vec<Finding>) -> Vec<(Option<String>, String)> {
    findings
        .into_iter()
        .map(|finding| (finding.eval, finding.field.unwrap_or_default()))
        .collect()
}

/// A field, what its `needs` says, what is wrong with each value it refuses,
/// and values it accepts.
struct Row {
    path: &'static str,
    required: bool,
    needs: &'static str,
    refused: Vec<(Value, &'static str)>,
    accepted: Vec<Value>,
}

const TEXT: &str = "is not text in quotes";

fn text_and(rules: Vec<(Value, &'static str)>) -> Vec<(Value, &'static str)> {
    let types = [json!(7), json!(true), json!(["a"]), json!({ "a": "a" })];
    let blank = [json!(""), json!(" \t")].map(|value| (value, "is blank"));
    let types = types.map(|value| (value, TEXT));
    types.into_iter().chain(blank).chain(rules).collect()
}

/// Checks each row with one value of the eval changed at a time.
fn assert_rows(file: &Value, at: &str, named: &str, rows: Vec<Row>) {
    for row in rows {
        let path = format!("{at}{}", row.path);
        let name = row.path.rsplit('.').next().unwrap_or_default();
        let with = |value| found(changed(file.clone(), &path, value));
        let problem = |wrong: &str| {
            let said = format!("`{name}` {wrong}. {}", row.needs);
            [(format!("{named}{}", row.path), said)]
        };
        for (value, wrong) in row.refused {
            assert_eq!(
                with(Some(value.clone())),
                problem(wrong),
                "{path} = {value}"
            );
        }
        for value in row.accepted {
            assert_eq!(with(Some(value.clone())), [], "{path} = {value}");
        }
        if row.required {
            assert_eq!(with(None), problem("is missing"), "{path} missing");
        } else {
            assert_eq!(with(None), [], "{path} missing");
        }
    }
}

fn assert_eval_rows(rows: Vec<Row>) {
    assert_rows(&example(), "eval.0.", "eval.planted-text.", rows);
}

#[test]
fn the_complete_example_gives_no_findings() {
    assert_eq!(found(example()), []);
}

#[test]
fn a_project_with_no_evals_gives_no_findings() {
    assert_eq!(found(changed(example(), "eval", None)), []);
    assert_eq!(found(changed(example(), "eval", Some(json!([])))), []);
}

#[test]
fn a_fault_in_a_projects_own_field_is_one_problem_that_names_no_eval() {
    let rows = vec![
        Row {
            path: "slug",
            required: true,
            needs: SHORT_NAME,
            refused: text_and(vec![(json!("The-chat"), "is not a short name")]),
            accepted: vec![json!("the-chat")],
        },
        Row {
            path: "name",
            required: true,
            needs: "Write the project's name as people know it.",
            refused: text_and(vec![]),
            accepted: vec![json!("Chat")],
        },
        Row {
            path: "description",
            required: false,
            needs: "Write what this project is about, or remove this field.",
            refused: vec![(json!(7), TEXT), (json!(["a"]), TEXT)],
            accepted: vec![json!("What it is."), json!("")],
        },
    ];
    assert_rows(&example(), "project.", "project.", rows);
    let faulty = changed(example(), "project.name", None);
    let expected = [(None, "project.name".to_string())];
    assert_eq!(evals(check(definitions("the-chat.toml", faulty))), expected);
}

#[test]
fn a_missing_project_table_or_a_text_in_its_place_is_one_problem() {
    let needs = "Write [project] on a line of its own, with `slug` and `name` below it.";
    for (value, wrong) in [
        (None, "is missing"),
        (Some(json!("the-chat")), "is not a table"),
        (Some(json!([{}])), "is not a table"),
    ] {
        let expected = [("project".to_string(), format!("`project` {wrong}. {needs}"))];
        assert_eq!(found(changed(example(), "project", value)), expected);
    }
}

#[test]
fn a_slug_that_is_not_the_files_name_is_a_problem_and_the_full_id_uses_the_files_name() {
    let file = changed(example(), "project.slug", Some(json!("chat")));
    let said = "`slug` is not the same as this file's name. Write `slug = \"the-chat\"`, or rename the file.";
    assert_eq!(
        found(file.clone()),
        [("project.slug".to_string(), said.to_string())]
    );
    let file = changed(file, "eval.0.name", None);
    let expected = [
        (None, "project.slug".to_string()),
        (
            Some("the-chat/planted-text".to_string()),
            "eval.planted-text.name".to_string(),
        ),
    ];
    assert_eq!(evals(check(definitions("the-chat.toml", file))), expected);
}

#[test]
fn a_file_whose_name_is_not_a_short_name_is_one_problem_and_its_evals_have_no_full_id() {
    let said = (
        "This file's name is not a short name.",
        "Rename the file with a to z, 0 to 9 and hyphens, starting with a letter, such as `the-chat.toml`.",
    );
    for name in ["The Chat.toml", "2nd.toml", ".toml", "the-chat"] {
        for slug in [Some(json!("the-chat")), Some(json!(7)), None] {
            let file = changed(example(), "project.slug", slug);
            let file = changed(file, "eval.0.name", None);
            let findings = check(definitions(name, file));
            assert_eq!(findings[0].file, format!(".sonometer/projects/{name}"));
            assert_eq!(
                (
                    findings[0].sentence.as_str(),
                    findings[0].needs.as_deref().unwrap_or_default()
                ),
                said
            );
            let expected = ["project.slug", "eval.planted-text.name"];
            assert_eq!(evals(findings), expected.map(|it| (None, it.to_string())));
        }
    }
    let file = changed(example(), "project.name", None);
    let found = evals(check(definitions("The Chat.toml", file)));
    let expected = ["project.slug", "project.name"];
    assert_eq!(found, expected.map(|it| (None, it.to_string())));
}

#[test]
fn unknown_fields_come_after_the_known_ones_beside_them() {
    let faults = [
        ("zoo", json!(1)),
        ("aside", json!(1)),
        ("project.colour", json!("red")),
        ("project.name", json!("")),
        ("eval.0.colour", json!("red")),
        ("eval.0.name", json!("")),
        ("eval.0.budget.colour", json!("red")),
        ("eval.0.budget.unit", json!("")),
        ("eval.0.cases.colour", json!("red")),
        ("eval.0.cases.id", json!("")),
        ("eval.0.cases.select.colour", json!("red")),
        ("eval.0.cases.select.kinds", json!("")),
        ("eval.0.control.0.colour", json!("red")),
        ("eval.0.control.0.kind", json!("")),
    ];
    let file = faults.into_iter().fold(example(), |file, (path, value)| {
        changed(file, path, Some(value))
    });
    let expected = [
        "project.name",
        "project.colour",
        "eval.planted-text.name",
        "eval.planted-text.budget.unit",
        "eval.planted-text.budget.colour",
        "eval.planted-text.cases.id",
        "eval.planted-text.cases.select.kinds",
        "eval.planted-text.cases.select.colour",
        "eval.planted-text.cases.colour",
        "eval.planted-text.control.1.kind",
        "eval.planted-text.control.1.colour",
        "eval.planted-text.colour",
        "aside",
        "zoo",
    ];
    let found = found(file);
    let fields: Vec<_> = found.iter().map(|(field, _)| field.as_str()).collect();
    assert_eq!(fields, expected);
    assert!(
        found
            .iter()
            .filter(|(field, _)| field.contains("colour") || !field.contains('.'))
            .all(|(_, said)| said == UNKNOWN)
    );
}

fn with_requirements(requirements: SourceFile) -> Vec<String> {
    let findings = check(Definitions {
        requirements,
        ..definitions("the-chat.toml", example())
    });
    findings
        .into_iter()
        .filter(|finding| finding.file.starts_with(".sonometer/projects/"))
        .map(|finding| format!("{} {}", finding.sentence, finding.needs.unwrap_or_default()))
        .collect()
}

#[test]
fn an_eval_is_told_of_a_requirement_that_does_not_exist() {
    let other = json!({ "id": "r1", "text": "a", "source": "b" });
    for file in [
        json!({}),
        json!({ "requirement": [] }),
        json!({ "requirement": [other] }),
    ] {
        assert_eq!(with_requirements(parsed(file)), [NO_REQUIREMENT]);
    }
    let file = eval_with("requirements", Some(json!(["R2", "R1", "R3", "R2"])));
    let said = NO_REQUIREMENT.replace("`R1`", "`R2`, `R3`");
    let field = "eval.planted-text.requirements".to_string();
    assert_eq!(found(file), [(field, said)]);
}

#[test]
fn no_eval_is_told_of_a_requirement_when_the_requirements_cannot_be_told() {
    for requirements in [
        SourceFile::Missing,
        SourceFile::Blocked(Blocked::CannotOpen),
        SourceFile::Blocked(Blocked::LeadsOutside),
        SourceFile::NotToml { line: None },
        parsed(json!({ "requirement": "R1" })),
        parsed(json!({ "requirement": [{ "text": "a", "source": "b" }] })),
        parsed(json!({ "requirement": [{ "id": 1, "text": "a", "source": "b" }] })),
    ] {
        assert_eq!(with_requirements(requirements), [""; 0]);
    }
    // A fault elsewhere in a requirement leaves its id sound.
    let faulty = json!({ "requirement": [{ "id": "R2" }] });
    assert_eq!(with_requirements(parsed(faulty)), [NO_REQUIREMENT]);
}

#[test]
fn a_misspelt_list_of_requirements_is_one_problem() {
    let of = |id: &str| json!({ "id": id, "text": "a", "source": "b" });
    let places = |file: Value| -> Vec<_> {
        let findings = check(Definitions {
            requirements: parsed(file),
            ..definitions("the-chat.toml", example())
        });
        let place = |it: Finding| (it.file, it.field.unwrap_or_default());
        findings.into_iter().map(place).collect()
    };
    let at = |file: &str, field: &str| (file.to_string(), field.to_string());
    let misspelt = at(".sonometer/requirements.toml", "requirements");
    for file in [
        json!({ "requirements": [of("R1")] }),
        json!({ "requirements": of("R1") }),
        json!({ "requirement": [of("R2")], "requirements": [of("R1")] }),
        json!({ "requirement": [of("R2")], "requirements": of("R1") }),
    ] {
        assert_eq!(places(file), std::slice::from_ref(&misspelt));
    }
    // An unknown field that can't be the list is a fault of its own.
    let project = at(
        ".sonometer/projects/the-chat.toml",
        "eval.planted-text.requirements",
    );
    let file = json!({ "requirement": [of("R2")], "requirements": ["R1"] });
    assert_eq!(places(file), [misspelt, project]);
}
