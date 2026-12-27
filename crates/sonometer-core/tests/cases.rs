//! What `check_repository` says about case files and validation sets.

mod terms;
mod the_chat;
#[path = "cases/unreadable.rs"]
mod unreadable;

use serde_json::{Value, json};
use sonometer_core::finding::{Check, Finding, State};
use sonometer_core::repository::{DataFile, Definitions, Folder, SourceFile, check_repository};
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
        }
    }
    findings
}
