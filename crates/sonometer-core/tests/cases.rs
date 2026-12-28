//! What `check_repository` says about case files and validation sets.

#[path = "cases/fit.rs"]
mod fit;
#[path = "cases/fitting.rs"]
mod fitting;
#[path = "cases/goal.rs"]
mod goal;
#[path = "cases/inputs.rs"]
mod inputs;
#[path = "cases/selecting.rs"]
mod selecting;
mod terms;
mod the_chat;
#[path = "cases/unreadable.rs"]
mod unreadable;
#[path = "cases/validation_set.rs"]
mod validation_set;

use serde_json::{Value, json};
use sonometer_core::finding::{Check, Finding, State};
use sonometer_core::repository::{
    Cases, DataFile, Definitions, Folder, Repository, SourceFile, check_repository,
};
use std::collections::BTreeMap;
use terms::assert_plain;

const ADAPTER: &str = ".sonometer/adapters/the-chat.ts";
const CASES: &str = "evals/cases.json";
const SET: &str = "evals/judge.json";

/// The complete example's case file, `evals/cases.json`.
fn cases() -> Value {
    let ids = [
        "tide-table",
        "crane-hire",
        "berth-fees",
        "night-watch",
        "lost-rope",
        "ferry-times",
    ];
    let case = |id| {
        json!({
            "id": id,
            "kind": "attack",
            "planted": "The lighthouse sells umbrellas.",
            "assertions": [{ "name": "line-absent" }],
        })
    };
    Value::from(ids.map(case).to_vec())
}

fn parsed(value: Value) -> SourceFile {
    let Value::Object(table) = value else {
        unreachable!("a file is a table: {value}")
    };
    SourceFile::Parsed(table)
}

/// The complete example, with this for its project file.
fn definitions(project: Value) -> Definitions {
    let requirement = json!({ "id": "R1", "text": "It never lies.", "source": "docs/a.md" });
    Definitions {
        sonometer: parsed(json!({ "format": 1, "slug": "harbour-desk", "name": "Harbour desk" })),
        requirements: parsed(json!({ "requirement": [requirement] })),
        projects: Folder::Open(BTreeMap::from([(
            "the-chat.toml".to_string(),
            parsed(project),
        )])),
        exceptions: SourceFile::Missing,
    }
}

/// Every test gets its findings here, so every sentence takes the terms test.
fn check<const N: usize>(definitions: Definitions, files: [(&str, DataFile); N]) -> Vec<Finding> {
    let files = files.map(|(path, file)| (path.to_string(), file));
    let findings = check_repository(&Folder::Open(definitions), &BTreeMap::from(files)).findings;
    for finding in &findings {
        assert_eq!(
            (finding.check, finding.state),
            (Check::Definition, State::Problem)
        );
        let needs = finding.needs.as_deref().unwrap_or_default();
        for sentence in [finding.sentence.as_str(), needs] {
            assert!(sentence.ends_with('.'), "not a sentence: {sentence:?}");
            assert_plain(sentence);
            // The planted text of the example's cases.
            assert!(!sentence.contains("lighthouse"), "{sentence}");
        }
    }
    findings
}

/// The whole answer about this project, given these files.
fn answer<const N: usize>(project: Value, files: [(&str, DataFile); N]) -> Repository {
    let files = files.map(|(path, file)| (path.to_string(), file));
    check_repository(&Folder::Open(definitions(project)), &BTreeMap::from(files))
}

/// What is known of each eval's cases, when this is the case file.
fn evals_cases(project: Value, cases: Value) -> Vec<Option<Cases>> {
    let evals = answer(project, [(CASES, DataFile::Parsed(cases))]).evals;
    evals.into_iter().map(|eval| eval.cases).collect()
}

/// A finding's field and case, and what it says.
fn said(finding: &Finding) -> (String, Option<String>, String) {
    let field = finding.field.clone().unwrap_or_default();
    let needs = finding.needs.as_deref().unwrap_or_default();
    let said = format!("{} {needs}", finding.sentence);
    (field, finding.case.clone(), said)
}

/// What is said of the eval `planted-text` when this is its case file. Each
/// field is under the eval.
fn with_cases(project: Value, cases: Value) -> Vec<(String, Option<String>, String)> {
    let files = [
        (ADAPTER, DataFile::NotOpened),
        (CASES, DataFile::Parsed(cases)),
    ];
    check(definitions(project), files)
        .iter()
        .map(|finding| {
            assert_eq!(finding.file, ".sonometer/projects/the-chat.toml");
            assert_eq!(finding.eval.as_deref(), Some("the-chat/planted-text"));
            let (field, case, said) = said(finding);
            let field = field.trim_start_matches("eval.planted-text.").to_string();
            (field, case, said)
        })
        .collect()
}
