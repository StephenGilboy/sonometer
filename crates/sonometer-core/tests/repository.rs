//! What `check_repository` says about the files that describe a repository.

mod exceptions_toml;
mod sonometer_toml;
mod terms;
mod the_chat;
mod unread;

use serde_json::{Value, json};
use sonometer_core::finding::{Check, Finding, State};
use sonometer_core::repository::{
    Blocked, Definitions, Folder, Repository, SourceFile, named_files,
};
use std::collections::BTreeMap;
use terms::{assert_plain, replaced_words};
use unread::check_unread;

const REQUIREMENTS: &str = ".sonometer/requirements.toml";
const PROJECTS: &str = ".sonometer/projects";

const ID: &str = "Write the name this repository gives the requirement, such as `R1`.";
const TEXT: &str = "Write one sentence that says what the system must do or must never do.";
const SOURCE: &str = "Write the path or link that this requirement comes from.";
const UNKNOWN: &str = "Sonometer does not know this field. Correct its name, or remove it.";

fn valid_requirement(id: &str) -> Value {
    json!({ "id": id, "text": "It never lies.", "source": "docs/requirements.md" })
}

fn parsed(value: Value) -> SourceFile {
    let Value::Object(table) = value else {
        unreachable!("a file is a table: {value}")
    };
    SourceFile::Parsed(table)
}

fn projects(files: &[(&str, Value)]) -> Folder<BTreeMap<String, SourceFile>> {
    let files = files.iter().cloned();
    Folder::Open(
        files
            .map(|(name, file)| (name.to_string(), parsed(file)))
            .collect(),
    )
}

fn valid() -> Definitions {
    Definitions {
        sonometer: parsed(sonometer_toml::valid()),
        requirements: parsed(json!({ "requirement": [valid_requirement("R1")] })),
        projects: projects(&[("the-chat.toml", the_chat::example())]),
        exceptions: parsed(exceptions_toml::valid()),
    }
}

/// The answer when every file that the definitions name was found.
fn repository(root: &Folder<Definitions>) -> Repository {
    let found: Vec<String> = named_files(root).into_iter().map(|it| it.path).collect();
    check_unread(root, &found)
}

/// Every test gets its findings here, so every sentence any test reaches
/// takes the terms test, and says what it needs.
fn check(root: Folder<Definitions>) -> Vec<Finding> {
    let findings = repository(&root).findings;
    for finding in &findings {
        assert_eq!(
            (finding.check, finding.state),
            (Check::Definition, State::Problem)
        );
        assert_eq!(finding.case, None);
        if finding.file != exceptions_toml::EXCEPTIONS {
            assert_eq!(finding.eval, None);
        }
        let needs = finding.needs.as_deref().unwrap_or_default();
        for sentence in [finding.sentence.as_str(), needs] {
            assert!(sentence.ends_with('.'), "not a sentence: {sentence:?}");
            assert_plain(sentence);
        }
    }
    findings
}

/// What a finding tells a person: what is wrong, then what to do.
fn said(finding: &Finding) -> String {
    let needs = finding.needs.as_deref().unwrap_or_default();
    format!("{} {needs}", finding.sentence)
}

/// Each finding's field and what it says, all of them in `requirements.toml`.
fn check_requirements(file: Value) -> Vec<(String, String)> {
    let findings = check(Folder::Open(Definitions {
        requirements: parsed(file),
        // No eval names one of them.
        projects: Folder::Missing,
        exceptions: SourceFile::Missing,
        ..valid()
    }));
    findings
        .into_iter()
        .map(|finding| {
            assert_eq!(finding.file, REQUIREMENTS);
            let said = said(&finding);
            (finding.field.unwrap_or_default(), said)
        })
        .collect()
}

fn fields(file: Value) -> Vec<String> {
    check_requirements(file)
        .into_iter()
        .map(|(field, _)| field)
        .collect()
}

/// A valid requirement with one field changed, or removed.
fn changed(id: &str, field: &str, value: Option<Value>) -> Value {
    let mut requirement = valid_requirement(id);
    if let Some(fields) = requirement.as_object_mut() {
        fields.remove(field);
        fields.extend(value.map(|value| (field.to_string(), value)));
    }
    requirement
}

#[test]
fn valid_files_give_no_findings() {
    assert_eq!(check(Folder::Open(valid())), []);
    let two = json!({ "requirement": [valid_requirement("R1"), valid_requirement("R2")] });
    assert!(fields(two).is_empty());
}

#[test]
fn a_file_with_no_requirements_gives_no_findings() {
    assert!(fields(json!({})).is_empty());
    assert!(fields(json!({ "requirement": [] })).is_empty());
}

#[test]
fn a_missing_wrong_or_blank_value_is_one_problem_on_its_field() {
    for (name, needs) in [("id", ID), ("text", TEXT), ("source", SOURCE)] {
        // Without a valid id, a requirement is named by its position.
        let field = if name == "id" {
            "requirement.1.id"
        } else {
            &format!("requirement.R1.{name}")
        };
        for (value, wrong) in [
            (None, "is missing"),
            (Some(json!(7)), "is not text in quotes"),
            (Some(json!(true)), "is not text in quotes"),
            (Some(json!(["R1"])), "is not text in quotes"),
            (Some(json!({ "R1": "R1" })), "is not text in quotes"),
            (Some(Value::Null), "is not text in quotes"),
            (Some(json!("")), "is blank"),
            (Some(json!(" \t")), "is blank"),
        ] {
            let file = json!({ "requirement": [changed("R1", name, value)] });
            let expected = (field.to_string(), format!("`{name}` {wrong}. {needs}"));
            assert_eq!(check_requirements(file), [expected]);
        }
    }
}

#[test]
fn a_requirement_with_no_valid_id_is_named_by_its_position() {
    let requirement = [
        valid_requirement("R1"),
        json!({ "id": 2, "text": "", "source": "a" }),
        changed("R3", "source", None),
    ];
    let expected = [
        "requirement.2.id",
        "requirement.2.text",
        "requirement.R3.source",
    ];
    assert_eq!(fields(json!({ "requirement": requirement })), expected);
}

#[test]
fn an_unknown_field_is_one_problem_after_the_known_ones_beside_it() {
    let requirement = json!({ "id": "R1", "text": "", "zebra": 1, "colour": "red" });
    let file =
        json!({ "aside": 1, "zoo": {}, "requirement": [requirement, changed("R2", "text", None)] });
    let expected = [
        "requirement.R1.text",
        "requirement.R1.source",
        "requirement.R1.colour",
        "requirement.R1.zebra",
        "requirement.R2.text",
        "aside",
        "zoo",
    ];
    assert_eq!(fields(file), expected);
}

#[test]
fn two_requirements_with_one_id_are_one_problem() {
    let file = |ids: &[&str]| json!({ "requirement": ids.iter().map(|id| valid_requirement(id)).collect::<Vec<_>>() });
    let repeated = |id: &str| {
        let sentence =
            "More than one requirement has this `id`. Give each requirement an `id` of its own."
                .to_string();
        (format!("requirement.{id}.id"), sentence)
    };
    assert_eq!(check_requirements(file(&["R1", "R1"])), [repeated("R1")]);
    assert_eq!(
        check_requirements(file(&["R1", "R1", "R1"])),
        [repeated("R1")]
    );
    assert_eq!(
        check_requirements(file(&["R1", "R2", "R2", "R1"])),
        [repeated("R2"), repeated("R1")]
    );
    assert!(fields(file(&["R1", "r1", "R1 "])).is_empty());
}

#[test]
fn a_repeat_is_reported_in_its_place_among_other_faults() {
    let requirement = [
        changed("R1", "text", None),
        changed("R1", "source", None),
        changed("R2", "text", None),
    ];
    let expected = [
        "requirement.R1.text",
        "requirement.R1.id",
        "requirement.R1.source",
        "requirement.R2.text",
    ];
    assert_eq!(fields(json!({ "requirement": requirement })), expected);
}

#[test]
fn two_faulty_ids_are_not_also_a_repeat() {
    let faulty = changed("R1", "id", Some(json!("")));
    let expected = ["requirement.1.id", "requirement.2.id"]
        .map(|field| (field.to_string(), format!("`id` is blank. {ID}")));
    assert_eq!(
        check_requirements(json!({ "requirement": [faulty, faulty] })),
        expected
    );
}

#[test]
fn something_that_is_not_a_list_of_tables_is_one_problem() {
    for value in [
        json!("R1"),
        valid_requirement("R1"),
        json!([{}, 3]),
        json!(["R1"]),
    ] {
        let expected = (
            "requirement".to_string(),
            "`requirement` is not a list of tables. Start each one with [[requirement]] on a line of its own.".to_string(),
        );
        assert_eq!(
            check_requirements(json!({ "requirement": value })),
            [expected]
        );
    }
}

/// Each way a file can fail to be read, and what is said about it.
fn unreadable(path: &str) -> Vec<(SourceFile, String)> {
    let not_toml = |line| SourceFile::NotToml { line };
    vec![
        (
            SourceFile::Missing,
            format!("`{path}` is missing. Create this file."),
        ),
        (
            SourceFile::Blocked(Blocked::CannotOpen),
            format!(
                "`{path}` cannot be opened, so nothing in it was checked. Make sure it is a file that you have permission to read."
            ),
        ),
        (
            SourceFile::Blocked(Blocked::LeadsOutside),
            format!(
                "`{path}` is a link that leads outside the repository, so it was not opened. Replace the link with what it leads to."
            ),
        ),
        (
            not_toml(None),
            format!("`{path}` is not valid TOML, so nothing in it was checked. Correct the TOML."),
        ),
        (
            not_toml(Some(3)),
            format!(
                "`{path}` is not valid TOML on line 3, so nothing in it was checked. Correct the TOML."
            ),
        ),
    ]
}

fn places(findings: &[Finding]) -> Vec<(&str, Option<&str>, String)> {
    findings
        .iter()
        .map(|finding| {
            (
                finding.file.as_str(),
                finding.field.as_deref(),
                said(finding),
            )
        })
        .collect()
}

#[test]
fn a_requirements_file_that_cannot_be_read_is_one_problem_with_no_field() {
    for (requirements, sentence) in unreadable(REQUIREMENTS) {
        let findings = check(Folder::Open(Definitions {
            requirements,
            ..valid()
        }));
        assert_eq!(places(&findings), [(REQUIREMENTS, None, sentence)]);
    }
}

#[test]
fn a_project_file_that_cannot_be_read_is_one_problem_and_the_rest_are_still_checked() {
    let path = format!("{PROJECTS}/the-chat.toml");
    let project = json!({ "slug": "a-fine-one", "name": "A fine one" });
    for (file, sentence) in unreadable(&path) {
        let projects = BTreeMap::from([
            ("zoo.toml".to_string(), SourceFile::Missing),
            ("the-chat.toml".to_string(), file),
            (
                "a-fine-one.toml".to_string(),
                parsed(json!({ "project": project })),
            ),
        ]);
        let findings = check(Folder::Open(Definitions {
            requirements: parsed(json!({ "colour": 1 })),
            projects: Folder::Open(projects),
            ..valid()
        }));
        let expected = [
            (REQUIREMENTS, Some("colour"), UNKNOWN.into()),
            (path.as_str(), None, sentence),
            (
                ".sonometer/projects/zoo.toml",
                None,
                "`.sonometer/projects/zoo.toml` is missing. Create this file.".into(),
            ),
        ];
        assert_eq!(places(&findings), expected);
    }
}

#[test]
fn a_projects_folder_that_cannot_be_read_is_one_problem_and_a_missing_one_is_none() {
    let with = |projects| {
        check(Folder::Open(Definitions {
            projects,
            exceptions: SourceFile::Missing,
            ..valid()
        }))
    };
    assert_eq!(with(Folder::Missing), []);
    let cannot_open = "`.sonometer/projects` cannot be opened, so nothing in it was checked. Make sure it is a folder that you have permission to read.";
    let outside = "`.sonometer/projects` is a link that leads outside the repository, so it was not opened. Replace the link with what it leads to.";
    for (why, sentence) in [
        (Blocked::CannotOpen, cannot_open),
        (Blocked::LeadsOutside, outside),
    ] {
        assert_eq!(
            places(&with(Folder::Blocked(why))),
            [(PROJECTS, None, sentence.into())]
        );
    }
}

#[test]
fn a_sonometer_folder_that_is_missing_or_cannot_be_read_is_one_problem() {
    let missing = check(Folder::Missing);
    assert_eq!(
        places(&missing),
        [(
            ".sonometer",
            None,
            "There is no `.sonometer` folder here. Run `sonometer init` to set one up.".into()
        )]
    );
    let cannot_open = "`.sonometer` cannot be opened, so nothing in it was checked. Make sure it is a folder that you have permission to read.";
    let outside = "`.sonometer` is a link that leads outside the repository, so it was not opened. Replace the link with what it leads to.";
    for (why, sentence) in [
        (Blocked::CannotOpen, cannot_open),
        (Blocked::LeadsOutside, outside),
    ] {
        assert_eq!(
            places(&check(Folder::Blocked(why))),
            [(".sonometer", None, sentence.into())]
        );
    }
    for root in [Folder::Missing, Folder::Blocked(Blocked::CannotOpen)] {
        let repository = repository(&root);
        assert_eq!(repository.results, None);
        assert_eq!(repository.exceptions, []);
    }
}

#[test]
fn faults_in_every_file_come_out_together_in_the_order_of_the_files() {
    let project = |name: &str| (name.to_string(), SourceFile::NotToml { line: None });
    let root = Folder::Open(Definitions {
        sonometer: parsed(json!({ "format": 1, "slug": "a", "name": "" })),
        requirements: parsed(json!({ "requirement": [changed("R1", "text", None)] })),
        projects: Folder::Open(BTreeMap::from([project("b.toml"), project("a.toml")])),
        exceptions: parsed(json!({ "exception": 3 })),
    });
    let findings = check(root);
    let expected = [
        (".sonometer/sonometer.toml", Some("name")),
        (REQUIREMENTS, Some("requirement.R1.text")),
        (".sonometer/projects/a.toml", None),
        (".sonometer/projects/b.toml", None),
        (exceptions_toml::EXCEPTIONS, Some("exception")),
    ];
    let found: Vec<_> = places(&findings)
        .into_iter()
        .map(|(file, field, _)| (file, field))
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn a_finding_is_written_with_the_names_in_the_story() {
    let text = |text: &str| Some(text.to_string());
    let whole = Finding {
        check: Check::SawIt,
        state: State::NotKnown,
        eval: text("the-chat/planted-text"),
        case: text("tide-table"),
        file: ".sonometer/projects/the-chat.toml".into(),
        field: text("eval.planted-text.planted_text"),
        sentence: "Only a run shows this.".into(),
        needs: text("Run the eval."),
    };
    let least = Finding {
        check: Check::Definition,
        state: State::Fine,
        eval: None,
        case: None,
        field: None,
        needs: None,
        ..whole.clone()
    };
    let expected = json!([
        {
            "check": "saw_it",
            "state": "not known",
            "eval": "the-chat/planted-text",
            "case": "tide-table",
            "file": ".sonometer/projects/the-chat.toml",
            "field": "eval.planted-text.planted_text",
            "sentence": "Only a run shows this.",
            "needs": "Run the eval.",
        },
        {
            "check": "definition",
            "state": "fine",
            "file": ".sonometer/projects/the-chat.toml",
            "sentence": "Only a run shows this.",
        },
    ]);
    assert_eq!(json!([whole, least]), expected);
}

#[test]
fn every_check_and_state_is_written_as_the_story_names_it() {
    use Check::*;
    let checks = [
        Definition,
        SawIt,
        HappensAnyway,
        ScorerKnown,
        ScorerTested,
        PickedFairly,
        Independent,
        Finished,
        Enough,
    ];
    let names = json!([
        "definition",
        "saw_it",
        "happens_anyway",
        "scorer_known",
        "scorer_tested",
        "picked_fairly",
        "independent",
        "finished",
        "enough",
    ]);
    assert_eq!(json!(checks), names);
    let states = [State::Fine, State::Careful, State::Problem, State::NotKnown];
    assert_eq!(
        json!(states),
        json!(["fine", "careful", "problem", "not known"])
    );
}

#[test]
fn the_terms_test_catches_replaced_words_and_no_others() {
    for (text, term) in [
        ("An actor is missing.", "actor"),
        ("ACTOR", "actor"),
        ("Two Actors.", "actor"),
        ("These criteria differ.", "criterion"),
        ("One criterion's name.", "criterion"),
        ("Its plausible\nranges", "plausible range"),
        ("The Judge Test failed.", "judge test"),
        ("Unfinished", "unfinished"),
        ("a variant", "variant"),
        ("Before you believe it", "before you believe it"),
    ] {
        assert_eq!(replaced_words(text), [term], "in: {text}");
    }
    for text in [
        "",
        "factor",
        "factors",
        "a judge, a test",
        "a plausible wide range",
        "finished",
    ] {
        assert_plain(text);
    }
}
