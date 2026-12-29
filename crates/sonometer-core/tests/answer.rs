//! The whole answer that `sonometer check` prints.

mod harbour_desk;
mod terms;
mod the_chat;

use harbour_desk::{
    ADAPTER, CASES, cases, changed, definitions, eval_with, files, parsed, sonometer,
};
use schemars::schema_for;
use serde_json::{Value, json};
use sonometer_core::answer::{CheckAnswer, RunStanding, Status, Unreadable, answer};
use sonometer_core::catalogue::Role;
use sonometer_core::finding::{Check, State};
use sonometer_core::records::Model;
use sonometer_core::repository::{Blocked, DataFile, Definitions, Folder, SourceFile};
use std::collections::{BTreeMap, BTreeSet};
use terms::assert_plain;
use the_chat::example;

const SONOMETER: &str = ".sonometer/sonometer.toml";
const REQUIREMENTS: &str = ".sonometer/requirements.toml";
const EXCEPTIONS: &str = ".sonometer/exceptions.toml";
const PROJECTS: &str = ".sonometer/projects";
const THE_CHAT: &str = ".sonometer/projects/the-chat.toml";
const A_FORM: &str = ".sonometer/projects/a-form.toml";
const NONE: [&str; 0] = [];

fn ask(definitions: Definitions) -> CheckAnswer {
    let files = files(DataFile::Parsed(cases()));
    let answer = answer(&Folder::Open(definitions), &files);
    // One can't be told exactly when something hides it.
    let is_known = answer.requirements_not_tested.is_some();
    assert_eq!(is_known, answer.files_hiding_requirements.is_empty());
    for finding in &answer.findings {
        assert_plain(&finding.sentence);
        assert_plain(finding.needs.as_deref().unwrap_or_default());
    }
    answer
}

fn requirement(id: &str) -> Value {
    json!({ "id": id, "text": "It never lies.", "source": "docs/a.md" })
}

fn requirements(ids: &[&str]) -> SourceFile {
    let requirements: Vec<Value> = ids.iter().map(|id| requirement(id)).collect();
    parsed(json!({ "requirement": requirements }))
}

fn projects<const N: usize>(
    files: [(&str, SourceFile); N],
) -> Folder<BTreeMap<String, SourceFile>> {
    Folder::Open(files.map(|(name, file)| (name.to_string(), file)).into())
}

/// A second project, whose one eval names these requirements.
fn a_form(requirements: Value) -> SourceFile {
    let project = eval_with(&[("requirements", requirements)]);
    parsed(changed(project, &[("project.slug", json!("a-form"))]))
}

/// The fields with a problem, and the path of a file that has one as a whole.
fn problems(answer: &CheckAnswer) -> Vec<&str> {
    let problems = answer.findings.iter();
    problems
        .filter(|finding| finding.state == State::Problem)
        .map(|finding| finding.field.as_deref().unwrap_or(&finding.file))
        .collect()
}

fn ids(answer: &CheckAnswer) -> Vec<&str> {
    answer.evals.iter().map(|eval| eval.id.as_str()).collect()
}

/// `None` when nobody can tell.
fn not_tested(answer: &CheckAnswer) -> Option<Vec<&str>> {
    let ids = answer.requirements_not_tested.as_ref()?;
    Some(ids.iter().map(String::as_str).collect())
}

fn unread() -> [SourceFile; 3] {
    [
        SourceFile::Blocked(Blocked::CannotOpen),
        SourceFile::Blocked(Blocked::LeadsOutside),
        SourceFile::NotToml { line: Some(2) },
    ]
}

fn json_of(answer: &CheckAnswer) -> Value {
    serde_json::to_value(answer).unwrap_or_default()
}

#[test]
fn the_complete_example_gives_the_whole_answer() {
    let answer = ask(definitions(example()));
    let mut found = json_of(&answer);
    let findings = found["findings"].take();
    let checks: Vec<Value> = findings
        .as_array()
        .unwrap()
        .iter()
        .map(|it| it["check"].clone())
        .collect();
    let expected = json!([
        "saw_it",
        "happens_anyway",
        "scorer_known",
        "scorer_tested",
        "picked_fairly",
        "independent",
        "finished",
        "enough",
    ]);
    assert_eq!(Value::from(checks), expected);
    let expected = json!({
        "format": 1,
        "exit_code": 0,
        "findings": null,
        "evals": [{
            "id": "the-chat/planted-text",
            "cases": "evals/cases.json",
            "status": "Not run yet",
            "run": null,
            "others": [],
            "unreadable": [],
            "remarks": [],
            "estimated_cost": 0.03168,
        }],
        "runs_not_looked_at": null,
        "files_hiding_evals": [],
        "requirements_not_tested": [],
        "files_hiding_requirements": [],
        "exceptions": [],
    });
    assert_eq!(found, expected);
}

#[test]
fn the_text_holds_the_fields_in_their_order() {
    let text = serde_json::to_string(&ask(definitions(example()))).unwrap();
    let names = [
        "format",
        "exit_code",
        "findings",
        "evals",
        "files_hiding_evals",
        "requirements_not_tested",
        "files_hiding_requirements",
        "exceptions",
    ];
    let places = names.map(|name| text.find(&format!("\"{name}\":")).unwrap());
    assert!(places.is_sorted(), "{text}");
}

/// Every field name in a schema, the types it refers to included.
fn names_in(schema: &Value) -> BTreeSet<String> {
    let inside = |value: &Value| names_in(value);
    match schema {
        Value::Object(fields) => {
            let own = fields.get("properties").and_then(Value::as_object);
            let own = own.into_iter().flat_map(|own| own.keys().cloned());
            own.chain(fields.values().flat_map(inside)).collect()
        }
        Value::Array(items) => items.iter().flat_map(inside).collect(),
        _ => BTreeSet::new(),
    }
}

fn names_of(value: &Value) -> BTreeSet<String> {
    match value {
        Value::Object(fields) => {
            let inside = fields.values().flat_map(names_of);
            fields.keys().cloned().chain(inside).collect()
        }
        Value::Array(items) => items.iter().flat_map(names_of).collect(),
        _ => BTreeSet::new(),
    }
}

#[test]
fn the_schema_has_the_fields_that_the_answer_has() {
    let schema = serde_json::to_value(schema_for!(CheckAnswer)).unwrap();
    let mut planted = cases();
    planted[0]["planted"] = Value::Null;
    let with_exceptions = Definitions {
        exceptions: parsed(json!({ "exception": [wider(), removes()] })),
        ..definitions(example())
    };
    // A finding about one case has every field that a finding may have.
    let mut found = answer(
        &Folder::Open(with_exceptions),
        &files(DataFile::Parsed(planted)),
    );
    let model = Model {
        provider: "example".into(),
        model: "model-a".into(),
    };
    found.evals[0].others.push(RunStanding {
        run: "20261228T190200Z-kqzm".into(),
        started: "2026-12-28T19:02:00Z".into(),
        roles: Role::ALL
            .iter()
            .map(|role| (*role, model.clone()))
            .collect(),
        parameters_that_differ: None,
        status: Status::ReadWithCare,
        remarks: Vec::new(),
    });
    found.evals[0].unreadable.push(Unreadable {
        folder: ".sonometer/results/the-chat/planted-text/torn".into(),
        run: None,
        sentence: "Nobody knows.".into(),
        may_be_live: true,
    });
    assert_eq!(names_in(&schema), names_of(&json_of(&found)));
    // What a finding doesn't have is left out, and never null.
    let findings = json_of(&found)["findings"].to_string();
    assert!(!findings.contains("null"), "{findings}");
}

#[test]
fn findings_come_from_the_definitions_first_and_then_from_the_checks() {
    let mut project = eval_with(&[("name", Value::Null), ("planted_text", Value::Null)]);
    let second = changed(project["eval"][0].clone(), &[("slug", json!("second"))]);
    project["eval"] = json!([project["eval"][0], second]);
    let answer = ask(Definitions {
        exceptions: parsed(json!({ "colour": "red" })),
        ..definitions(project)
    });
    let expected = [
        "eval.planted-text.name",
        "eval.second.name",
        "colour",
        "eval.planted-text.planted_text",
        "eval.second.planted_text",
    ];
    assert_eq!(problems(&answer), expected);
    let checks: Vec<Check> = answer.findings.iter().map(|it| it.check).collect();
    assert_eq!(
        checks[..4],
        [
            Check::Definition,
            Check::Definition,
            Check::Definition,
            Check::SawIt
        ]
    );
    assert_eq!(checks.len(), 3 + 16);
}

#[test]
fn a_problem_anywhere_gives_exit_code_1() {
    let project = |changes: &[(&str, Value)]| ask(definitions(eval_with(changes)));
    let from_a_definition = project(&[("name", Value::Null)]);
    assert_eq!(from_a_definition.exit_code, 1);
    let from_a_check = project(&[("planted_text", Value::Null)]);
    assert_eq!(problems(&from_a_check), ["eval.planted-text.planted_text"]);
    assert_eq!(from_a_check.exit_code, 1);
    // It isn't there, so nothing kept it from being read.
    let missing = |sonometer, requirements| {
        ask(Definitions {
            sonometer,
            requirements,
            ..definitions(example())
        })
    };
    let no_sonometer = missing(SourceFile::Missing, requirements(&["R1"]));
    assert_eq!(
        (problems(&no_sonometer), no_sonometer.exit_code),
        (vec![SONOMETER], 1)
    );
    let no_requirements = missing(parsed(sonometer()), SourceFile::Missing);
    assert_eq!(
        (problems(&no_requirements), no_requirements.exit_code),
        (vec![REQUIREMENTS], 1)
    );
    let no_cases = answer(
        &Folder::Open(definitions(example())),
        &BTreeMap::from([(ADAPTER.to_string(), DataFile::NotOpened)]),
    );
    assert_eq!(problems(&no_cases), ["eval.planted-text.cases.file"]);
    assert_eq!(no_cases.exit_code, 1);
}

#[test]
fn careful_and_not_known_give_exit_code_0() {
    let private = json!({ "private": "spring", "select": { "assertions": ["line-absent"] } });
    let answer = ask(definitions(eval_with(&[("cases", private)])));
    let has = |state| answer.findings.iter().any(|it| it.state == state);
    assert!(has(State::NotKnown));
    assert_eq!(answer.exit_code, 0);
    let answer = ask(definitions(example()));
    assert!(answer.findings.iter().any(|it| it.state == State::Careful));
    assert_eq!(answer.exit_code, 0);
}

#[test]
fn a_file_that_cannot_be_read_gives_exit_code_2_and_the_rest_is_still_checked() {
    // Each beside a problem in the project file, or in `sonometer.toml`.
    let faulty = || definitions(eval_with(&[("name", Value::Null)]));
    let name = "eval.planted-text.name";
    for file in unread() {
        let answer = ask(Definitions {
            sonometer: file,
            ..faulty()
        });
        assert_eq!(
            (problems(&answer), answer.exit_code),
            (vec![SONOMETER, name], 2)
        );
    }
    for file in unread() {
        let answer = ask(Definitions {
            requirements: file,
            ..faulty()
        });
        assert_eq!(
            (problems(&answer), answer.exit_code),
            (vec![REQUIREMENTS, name], 2)
        );
    }
    for file in unread() {
        let answer = ask(Definitions {
            exceptions: file,
            ..faulty()
        });
        assert_eq!(
            (problems(&answer), answer.exit_code),
            (vec![name, EXCEPTIONS], 2)
        );
    }
    for file in unread() {
        let the_chat = parsed(eval_with(&[("name", Value::Null)]));
        let projects = projects([("a-form.toml", file), ("the-chat.toml", the_chat)]);
        let answer = ask(Definitions {
            projects,
            ..faulty()
        });
        assert_eq!(
            (problems(&answer), answer.exit_code),
            (vec![A_FORM, name], 2)
        );
    }
    for why in [Blocked::CannotOpen, Blocked::LeadsOutside] {
        let sonometer = parsed(changed(sonometer(), &[("name", Value::Null)]));
        let projects = Folder::Blocked(why);
        let answer = ask(Definitions {
            sonometer,
            projects,
            ..faulty()
        });
        assert_eq!(
            (problems(&answer), answer.exit_code),
            (vec!["name", PROJECTS], 2)
        );
    }
}

#[test]
fn a_case_file_or_validation_set_that_cannot_be_read_gives_exit_code_2() {
    let unread = || {
        [
            DataFile::NotOpened,
            DataFile::Blocked(Blocked::LeadsOutside),
            DataFile::NotJson { line: None },
        ]
    };
    let root = |project| Folder::Open(definitions(project));
    for file in unread() {
        let answer = answer(&root(example()), &files(file));
        assert_eq!((problems(&answer), answer.exit_code), (vec![CASES], 2));
        // Nothing hides the eval itself.
        assert_eq!(ids(&answer), ["the-chat/planted-text"]);
        assert_eq!(answer.files_hiding_evals, NONE);
    }
    let set = "evals/judge.json";
    for file in unread() {
        let mut files = files(DataFile::Parsed(cases()));
        files.insert(set.to_string(), file);
        let judge = json!({ "validation_set": set });
        let answer = answer(&root(eval_with(&[("judge", judge)])), &files);
        assert_eq!((problems(&answer), answer.exit_code), (vec![set], 2));
    }
    // An adapter only has to be there.
    let mut files = files(DataFile::Parsed(cases()));
    files.insert(
        ADAPTER.to_string(),
        DataFile::Blocked(Blocked::LeadsOutside),
    );
    assert_eq!(answer(&root(example()), &files).exit_code, 0);
}

#[test]
fn without_a_sonometer_folder_nothing_is_known() {
    let blocked = || Folder::Blocked(Blocked::LeadsOutside);
    for root in [Folder::Missing, blocked()] {
        let answer = answer(&root, &BTreeMap::new());
        assert_eq!(
            (problems(&answer), answer.exit_code),
            (vec![".sonometer"], 2)
        );
        assert_eq!(answer.evals, []);
        assert_eq!(answer.exceptions, []);
        assert_eq!(answer.requirements_not_tested, None);
        assert_eq!(answer.files_hiding_evals, [".sonometer"]);
        assert_eq!(answer.files_hiding_requirements, [".sonometer"]);
    }
    let missing = answer(&Folder::Missing, &BTreeMap::new());
    let needs = missing.findings[0].needs.as_deref();
    assert_eq!(needs, Some("Run `sonometer init` to set one up."));
}

#[test]
fn each_requirement_that_no_eval_names_is_listed_and_is_no_problem() {
    let with = |ids: &[&str], projects| {
        let answer = ask(Definitions {
            requirements: requirements(ids),
            projects,
            ..definitions(example())
        });
        assert_eq!((problems(&answer), answer.exit_code), (vec![], 0));
        not_tested(&answer).map(|ids| ids.join(" "))
    };
    let the_chat = || ("the-chat.toml", parsed(example()));
    let one = || projects([the_chat()]);
    let two = |named| projects([("a-form.toml", a_form(named)), the_chat()]);
    assert_eq!(with(&["R1"], one()), Some("".into()));
    // In the order of the file.
    assert_eq!(
        with(&["R9", "R1", "R10", "R2"], one()),
        Some("R9 R10 R2".into())
    );
    assert_eq!(
        with(&["R9", "R1", "R2"], two(json!(["R9"]))),
        Some("R2".into())
    );
    assert_eq!(with(&["R9", "R1"], two(json!(["R1"]))), Some("R9".into()));
    assert_eq!(
        with(&["R1", "R2"], two(json!(["R2", "R1"]))),
        Some("".into())
    );
    assert_eq!(with(&["R2", "R1"], Folder::Missing), Some("R2 R1".into()));
    assert_eq!(with(&["R2", "R1"], projects([])), Some("R2 R1".into()));
}

#[test]
fn a_requirement_with_an_id_used_twice_is_listed_once() {
    let answer = ask(Definitions {
        requirements: requirements(&["R2", "R1", "R2"]),
        ..definitions(example())
    });
    assert_eq!(not_tested(&answer), Some(vec!["R2"]));
}

#[test]
fn an_eval_with_a_fault_still_names_what_is_written_there() {
    let with = |changes: &[(&str, Value)]| {
        let answer = ask(Definitions {
            requirements: requirements(&["R1", "R2"]),
            ..definitions(eval_with(changes))
        });
        assert_eq!(problems(&answer).len(), 1);
        not_tested(&answer).map(|ids| ids.join(" "))
    };
    assert_eq!(with(&[("requirements", Value::Null)]), Some("R1 R2".into()));
    assert_eq!(with(&[("requirements", json!([]))]), Some("R1 R2".into()));
    assert_eq!(
        with(&[("requirements", json!(["R1", " "]))]),
        Some("R2".into())
    );
    assert_eq!(
        with(&[("requirements", json!(["R1", "R7"]))]),
        Some("R2".into())
    );
    assert_eq!(with(&[("slug", json!("Planted text"))]), Some("R2".into()));
}

/// The files that hide an eval, then those that hide which requirements are
/// not tested.
fn hiding(definitions: Definitions) -> (Vec<String>, Vec<String>) {
    let answer = ask(definitions);
    assert_ne!(answer.exit_code, 0);
    (answer.files_hiding_evals, answer.files_hiding_requirements)
}

fn paths(paths: &[&str]) -> Vec<String> {
    paths.iter().map(ToString::to_string).collect()
}

#[test]
fn a_project_file_that_hides_something_is_named() {
    let with = |project: Value| hiding(definitions(project));
    let top = |changes: &[(&str, Value)]| with(changed(example(), changes));
    let evals_and_requirements = (paths(&[THE_CHAT]), paths(&[THE_CHAT]));
    let evals_only = (paths(&[THE_CHAT]), paths(&[]));
    let requirements_only = (paths(&[]), paths(&[THE_CHAT]));
    let nothing = (paths(&[]), paths(&[]));

    assert_eq!(top(&[("eval", json!("x"))]), evals_and_requirements);
    assert_eq!(
        top(&[("eval", json!([example()["eval"][0], 3]))]),
        evals_and_requirements
    );
    // A list with its name misspelt.
    let misspelt = [("eval", Value::Null), ("evals", example()["eval"].clone())];
    assert_eq!(top(&misspelt), evals_and_requirements);
    // The same, with one bracket too few on each side.
    let one = [
        ("eval", Value::Null),
        ("evals", example()["eval"][0].clone()),
    ];
    assert_eq!(top(&one), evals_and_requirements);
    let text = [("eval", Value::Null), ("evals", json!("x"))];
    assert_eq!(top(&text), evals_and_requirements);
    let misspelt = |name| {
        with(eval_with(&[
            ("requirements", Value::Null),
            (name, json!(["R1"])),
        ]))
    };
    assert_eq!(misspelt("requirement"), requirements_only);
    // One header of two is misspelt.
    let mut both = example();
    let second = [("slug", json!("second")), ("requirements", json!(["R2"]))];
    both["evals"] = json!([changed(example()["eval"][0].clone(), &second)]);
    assert_eq!(with(both), evals_and_requirements);
    let one = [("evals", example()["eval"][0].clone())];
    assert_eq!(top(&one), evals_and_requirements);
    for other in [json!(["red"]), json!([])] {
        assert_eq!(top(&[("colour", other)]), nothing);
    }
    // A misspelt list of controls holds no requirement.
    let controls = json!([{ "cases": ["*"], "kind": "generated" }]);
    assert_eq!(with(eval_with(&[("controls", controls)])), nothing);
    // What is there has its own name.
    assert_eq!(top(&[("colour", json!("red"))]), nothing);
    assert_eq!(with(eval_with(&[("colour", json!("red"))])), nothing);
    assert_eq!(
        top(&[("eval", Value::Null), ("project.name", Value::Null)]),
        nothing
    );
    assert_eq!(with(eval_with(&[("requirements", Value::Null)])), nothing);

    assert_eq!(with(eval_with(&[("slug", Value::Null)])), evals_only);
    assert_eq!(
        with(eval_with(&[("slug", json!("Planted text"))])),
        evals_only
    );
    let no_slug = changed(example()["eval"][0].clone(), &[("slug", Value::Null)]);
    assert_eq!(top(&[("eval", json!([no_slug, no_slug]))]), evals_only);

    assert_eq!(
        with(eval_with(&[("requirements", json!("R1"))])),
        requirements_only
    );
    assert_eq!(
        with(eval_with(&[("requirements", json!(["R1", 3]))])),
        requirements_only
    );
    assert_eq!(with(eval_with(&[("requirements", json!([" "]))])), nothing);
}

#[test]
fn an_eval_in_a_file_whose_name_is_no_short_name_is_hidden() {
    let file = || ("The chat.toml", parsed(example()));
    let answer = ask(Definitions {
        projects: projects([file()]),
        ..definitions(example())
    });
    assert_eq!(answer.evals, []);
    assert_eq!(
        answer.files_hiding_evals,
        [".sonometer/projects/The chat.toml"]
    );
    assert_eq!(not_tested(&answer), Some(vec![]));
}

#[test]
fn an_eval_that_is_hidden_does_not_hide_the_others() {
    let mut project = example();
    let hidden = changed(project["eval"][0].clone(), &[("slug", json!("NO"))]);
    project["eval"] = json!([hidden, project["eval"][0]]);
    let answer = ask(definitions(project));
    assert_eq!(ids(&answer), ["the-chat/planted-text"]);
    assert_eq!(
        answer.evals[0].estimated_cost,
        ask(definitions(example())).evals[0].estimated_cost
    );
    assert_eq!(answer.files_hiding_evals, [THE_CHAT]);
}

#[test]
fn a_project_that_cannot_be_read_is_named_among_those_that_hide() {
    let both = |path: &[&str]| (paths(path), paths(path));
    for file in unread() {
        let projects = projects([("a-form.toml", file), ("the-chat.toml", parsed(example()))]);
        let found = hiding(Definitions {
            projects,
            ..definitions(example())
        });
        assert_eq!(found, both(&[A_FORM]));
    }
    let projects_folder = Folder::Blocked(Blocked::LeadsOutside);
    let found = hiding(Definitions {
        projects: projects_folder,
        ..definitions(example())
    });
    assert_eq!(found, both(&[PROJECTS]));
    // Two together, by name.
    let [_, _, broken] = unread();
    let wrong = parsed(changed(example(), &[("eval", json!("x"))]));
    let projects = projects([("the-chat.toml", wrong), ("a-form.toml", broken)]);
    let found = hiding(Definitions {
        projects,
        ..definitions(example())
    });
    assert_eq!(found, both(&[A_FORM, THE_CHAT]));
}

#[test]
fn requirements_that_cannot_be_told_are_not_listed() {
    let with = |requirements| {
        hiding(Definitions {
            requirements,
            ..definitions(example())
        })
    };
    let expected = (paths(&[]), paths(&[REQUIREMENTS]));
    let sound = requirement("R1");
    let no_id = changed(requirement("R2"), &[("id", Value::Null)]);
    let blank = requirement(" ");
    for file in unread().into_iter().chain([
        SourceFile::Missing,
        parsed(json!({ "requirement": "R1" })),
        parsed(json!({ "requirement": [sound, "R2"] })),
        parsed(json!({ "requirement": [sound, no_id] })),
        parsed(json!({ "requirement": [sound, blank] })),
        parsed(json!({ "requirements": [sound] })),
        parsed(json!({ "requirements": "R1" })),
        parsed(json!({ "requirement": [sound], "requirements": [requirement("R2")] })),
        parsed(json!({ "requirement": [sound], "requirements": requirement("R2") })),
    ]) {
        assert_eq!(with(file), expected);
    }
    let nothing = (paths(&[]), paths(&[]));
    assert_eq!(
        with(parsed(json!({ "requirement": [sound], "colour": "red" }))),
        nothing
    );
    let no_text = changed(sound, &[("text", Value::Null)]);
    assert_eq!(with(parsed(json!({ "requirement": [no_text] }))), nothing);
    // It comes before the project files.
    let found = hiding(Definitions {
        requirements: SourceFile::Missing,
        ..definitions(eval_with(&[("requirements", json!("R1"))]))
    });
    assert_eq!(found, (paths(&[]), paths(&[REQUIREMENTS, THE_CHAT])));
}

#[test]
fn a_repository_with_no_evals_gets_a_valid_answer() {
    let no_evals = || changed(example(), &[("eval", Value::Null)]);
    for projects in [
        Folder::Missing,
        projects([]),
        projects([("the-chat.toml", parsed(no_evals()))]),
        projects([(
            "the-chat.toml",
            parsed(changed(no_evals(), &[("eval", json!([]))])),
        )]),
    ] {
        let expected = json!({
            "format": 1, "exit_code": 0, "findings": [], "evals": [], "files_hiding_evals": [],
            "runs_not_looked_at": null,
            "requirements_not_tested": ["R1"], "files_hiding_requirements": [], "exceptions": [],
        });
        assert_eq!(
            json_of(&ask(Definitions {
                projects,
                ..definitions(example())
            })),
            expected
        );
    }
    // A fault elsewhere hides no eval.
    let answer = ask(Definitions {
        sonometer: SourceFile::Missing,
        projects: Folder::Missing,
        ..definitions(example())
    });
    assert_eq!(answer.exit_code, 1);
    assert_eq!(answer.files_hiding_evals, NONE);
}

#[test]
fn an_eval_says_where_its_cases_are() {
    let with = |cases: Value| {
        let cases = changed(
            cases,
            &[("select", json!({ "assertions": ["line-absent"] }))],
        );
        json_of(&ask(definitions(eval_with(&[("cases", cases)]))))["evals"][0].clone()
    };
    let not_recorded = |cases: Value| {
        json!({
            "id": "the-chat/planted-text", "cases": cases, "status": "Not run yet",
            "run": null, "others": [], "unreadable": [], "remarks": [],
            "estimated_cost": "not recorded",
        })
    };
    assert_eq!(
        with(json!({ "private": "Spring cases" })),
        not_recorded(json!("private:Spring cases"))
    );
    let not_there = "evals/none.json";
    assert_eq!(
        with(json!({ "file": not_there })),
        not_recorded(json!(not_there))
    );
    for unclear in [
        json!({}),
        json!({ "file": CASES, "private": "spring" }),
        json!({ "file": "/etc/passwd" }),
        json!({ "file": 3 }),
        json!({ "file": 3, "private": "spring" }),
        json!({ "private": " " }),
    ] {
        assert_eq!(with(unclear), not_recorded(Value::Null));
    }
    let none = ask(definitions(eval_with(&[("cases", Value::Null)])));
    assert_eq!(none.evals[0].cases, None);
}

#[test]
fn each_eval_has_its_own_cost_with_that_of_its_own_controls() {
    let mut project = example();
    let eval = |changes: &[(&str, Value)]| changed(example()["eval"][0].clone(), changes);
    let generated = json!([{ "cases": ["*"], "kind": "generated" }]);
    project["eval"] = json!([
        eval(&[("slug", json!("one-trial")), ("trials_per_case", json!(1))]),
        eval(&[("slug", json!("NO")), ("trials_per_case", json!(2))]),
        eval(&[
            ("slug", json!("two-trials")),
            ("trials_per_case", json!(2)),
            ("control", generated)
        ]),
        eval(&[
            ("slug", json!("no-price")),
            ("roles.target.model", json!("model-b"))
        ]),
        eval(&[]),
    ]);
    let answer = json_of(&ask(definitions(project)));
    let evals = answer["evals"].as_array().cloned().unwrap_or_default();
    let found: Vec<Value> = evals
        .iter()
        .map(|it| json!([it["id"], it["estimated_cost"]]))
        .collect();
    let expected = json!([
        ["the-chat/one-trial", 0.00792],
        ["the-chat/two-trials", 0.03168],
        ["the-chat/no-price", "not recorded"],
        ["the-chat/planted-text", 0.03168],
    ]);
    assert_eq!(Value::from(found), expected);
}

fn removes() -> Value {
    json!({
        "eval": "the-chat/planted-text", "check": "saw_it", "change": "does_not_apply",
        "reason": "The adapter shows it.", "approved_by": "Ada",
    })
}

fn wider() -> Value {
    json!({
        "eval": "the-chat/planted-text", "check": "enough", "change": "threshold",
        "threshold": "fine_width", "value": 50.0,
        "reason": "Six are all there are.", "approved_by": "Ada",
    })
}

#[test]
fn the_exceptions_that_count_are_listed_with_the_fields_of_the_file() {
    let with = |exceptions: Value| {
        ask(Definitions {
            exceptions: parsed(json!({ "exception": exceptions })),
            ..definitions(example())
        })
    };
    let both = with(json!([wider(), removes()]));
    assert_eq!(json_of(&both)["exceptions"], json!([wider(), removes()]));
    assert_eq!(both.exit_code, 0);
    assert_eq!(both.findings.len(), 7);
    let awaiting = changed(removes(), &[("approved_by", Value::Null)]);
    let faulty = changed(wider(), &[("reason", Value::Null)]);
    let answer = with(json!([awaiting, faulty]));
    assert_eq!(answer.exceptions, []);
    assert_eq!(
        problems(&answer),
        ["exception.1.approved_by", "exception.2.reason"]
    );
}

#[test]
fn the_same_input_gives_the_same_text_in_whatever_order_it_is_handed_over() {
    let text = |projects| {
        let requirements = requirements(&["R3", "R1", "R2"]);
        let answer = ask(Definitions {
            requirements,
            projects,
            ..definitions(example())
        });
        assert_eq!(
            ids(&answer),
            ["a-form/planted-text", "the-chat/planted-text"]
        );
        serde_json::to_string(&answer).unwrap()
    };
    let the_chat = || ("the-chat.toml", parsed(eval_with(&[("name", Value::Null)])));
    let form = || ("a-form.toml", a_form(json!(["R2"])));
    let one = text(projects([the_chat(), form()]));
    assert_eq!(one, text(projects([form(), the_chat()])));
}
