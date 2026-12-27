//! What TypeScript passes reaches the core as what it is.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use sonometer_core::repository::{self as core, Repository, check_repository};
use sonometer_wasm::question::{DataFile, Reading, definitions, files};

/// A path that anything which tidies paths would change.
const CASES: &str = "evals\\ cases.json ";

/// Three sound files and one project that names every kind of file. `changed`
/// replaces one value, which is found by its path.
fn check(path: &str, changed: Value) -> Repository {
    let project = json!({
        "project": { "slug": "a", "name": "A" },
        "eval": [{
            "slug": "b", "name": "B", "question": "Is it so?", "metric": "pass_rate",
            "requirements": ["R1"], "trials_per_case": 1, "stopping_rule": "fixed",
            "budget": { "amount": 1, "unit": "tokens" }, "adapter": "a.ts",
            "cases": { "file": CASES, "select": { "assertions": ["x"] } },
            "assertions": { "x": { "use": "own", "scorer": "code" } },
            "judge": { "validation_set": "set.json" },
        }],
    });
    let mut reading = json!({
        "root": { "open": {
            "sonometer": { "json": r#"{"format":1,"slug":"s","name":"S"}"# },
            "requirements": { "json": r#"{"requirement":[{"id":"R1","text":"T.","source":"s"}]}"# },
            "projects": { "open": { "a.toml": { "json": project.to_string() } } },
            "exceptions": "missing",
        }},
        "files": {
            "a.ts": "not_opened",
            CASES: { "text": r#"[{"id":"c","kind":"k","assertions":[{"name":"x"}]}]"# },
            "set.json": { "text": "[]" },
        },
    });
    match reading.pointer_mut(path) {
        Some(value) => *value = changed,
        None => unreachable!("there is nothing at {path}"),
    }
    match serde_json::from_value::<Reading>(reading) {
        Ok(reading) => check_repository(&definitions(reading.root), &files(reading.files)),
        Err(error) => unreachable!("not a reading: {error}"),
    }
}

/// The sentences about files and folders as a whole, each after its path.
fn about_files(path: &str, changed: Value) -> Vec<String> {
    let findings = check(path, changed).findings;
    let whole = findings.iter().filter(|finding| finding.field.is_none());
    whole.map(|finding| finding.sentence.clone()).collect()
}

const CANNOT_OPEN: &str = "cannot be opened, so nothing in it was checked.";
const OUTSIDE: &str = "is a link that leads outside the repository, so it was not opened.";

#[test]
fn sound_files_reach_the_core_whole_and_each_in_its_own_place() {
    let repository = check("/files/a.ts", json!("not_opened"));
    assert_eq!(repository.evals.len(), 1);
    let eval = &repository.evals[0];
    assert_eq!(eval.id.as_deref(), Some("a/b"));
    assert_eq!(eval.cases.as_ref().map(|cases| cases.total), Some(1));
    let whole = about_files("/files/a.ts", json!("not_opened"));
    assert_eq!(whole, [""; 0]);
    // With two of them swapped, the first would have a fault.
    let faults: Vec<_> = repository
        .findings
        .iter()
        .map(|finding| finding.file.as_str())
        .filter(|file| *file != ".sonometer/projects/a.toml")
        .collect();
    assert_eq!(faults, [""; 0]);
}

#[test]
fn each_state_of_a_file_reaches_the_core_as_itself() {
    let sources = [
        ("sonometer", ".sonometer/sonometer.toml"),
        ("requirements", ".sonometer/requirements.toml"),
        ("exceptions", ".sonometer/exceptions.toml"),
        ("projects/open/a.toml", ".sonometer/projects/a.toml"),
    ];
    for (place, path) in sources {
        let rows = [
            (json!({ "blocked": "cannot_open" }), CANNOT_OPEN),
            (json!({ "blocked": "leads_outside" }), OUTSIDE),
            (
                json!({ "not_toml": { "line": 3 } }),
                "is not valid TOML on line 3, so nothing in it was checked.",
            ),
            (
                json!({ "not_toml": { "line": null } }),
                "is not valid TOML, so nothing in it was checked.",
            ),
        ];
        for (state, says) in rows {
            let said = about_files(&format!("/root/open/{place}"), state);
            assert_eq!(said, [format!("`{path}` {says}")]);
        }
    }
    let missing = about_files("/root/open/requirements", json!("missing"));
    assert_eq!(missing, ["`.sonometer/requirements.toml` is missing."]);
    let missing = about_files("/root/open/exceptions", json!("missing"));
    assert_eq!(missing, [""; 0]);
}

#[test]
fn each_state_of_a_folder_reaches_the_core_as_itself() {
    let blocked = |why| json!({ "blocked": why });
    let rows = [
        (
            "/root",
            json!("missing"),
            "There is no `.sonometer` folder here.".to_string(),
        ),
        (
            "/root",
            blocked("cannot_open"),
            format!("`.sonometer` {CANNOT_OPEN}"),
        ),
        (
            "/root",
            blocked("leads_outside"),
            format!("`.sonometer` {OUTSIDE}"),
        ),
        (
            "/root/open/projects",
            blocked("cannot_open"),
            format!("`.sonometer/projects` {CANNOT_OPEN}"),
        ),
        (
            "/root/open/projects",
            blocked("leads_outside"),
            format!("`.sonometer/projects` {OUTSIDE}"),
        ),
    ];
    for (path, state, says) in rows {
        assert_eq!(about_files(path, state), [says]);
    }
    for nothing in [json!("missing"), json!({ "open": {} })] {
        let repository = check("/root/open/projects", nothing);
        assert!(repository.findings.is_empty() && repository.evals.is_empty());
    }
}

#[test]
fn each_state_of_a_case_file_and_a_validation_set_reaches_the_core_as_itself() {
    for name in [CASES, "set.json"] {
        let not_valid =
            |place: &str| format!("is not valid JSON{place}, so nothing in it was checked.");
        let rows = [
            (json!({ "blocked": "cannot_open" }), CANNOT_OPEN.to_string()),
            (json!({ "blocked": "leads_outside" }), OUTSIDE.to_string()),
            (json!("not_opened"), CANNOT_OPEN.to_string()),
            (json!("not_text"), not_valid("")),
            (json!({ "text": "[\n1,\n]" }), not_valid(" on line 3")),
            (json!({ "text": "" }), not_valid(" on line 1")),
            // JavaScript would take these, and pass on something else.
            (json!({ "text": "[\n1e999]" }), not_valid(" on line 2")),
            (json!({ "text": "[\"\\ud800\"]" }), not_valid(" on line 1")),
            (
                json!({ "text": "[".repeat(200) + &"]".repeat(200) }),
                not_valid(" on line 1"),
            ),
        ];
        for (state, says) in rows {
            let said = about_files(&format!("/files/{name}"), state);
            assert_eq!(said, [format!("`{name}` {says}")]);
        }
        for json in ["null", "[]", "{}"] {
            assert_eq!(
                about_files(&format!("/files/{name}"), json!({ "text": json })),
                [""; 0]
            );
        }
    }
}

#[test]
fn a_number_in_a_case_file_reaches_the_core_exactly() {
    let text = "[13.622395623760585, 9007199254740993, 18446744073709551615]";
    let file = DataFile::Text(text.to_string());
    let files = files(BTreeMap::from([(CASES.to_string(), file)]));
    let numbers = json!([13.622_395_623_760_585, 9_007_199_254_740_993_u64, u64::MAX]);
    assert!(matches!(&files[CASES], core::DataFile::Parsed(value) if *value == numbers));
}

#[test]
fn a_table_nested_too_deep_is_one_file_that_is_not_valid_with_no_line() {
    let deep = format!("{{\"a\":\n{}{}}}", "[".repeat(200), "]".repeat(200));
    let said = about_files("/root/open/projects/open/a.toml", json!({ "json": deep }));
    assert_eq!(
        said,
        ["`.sonometer/projects/a.toml` is not valid TOML, so nothing in it was checked."]
    );
}

/// The texts are those that packages/sonometer/src/toml.ts writes for TOML
/// without quotes. Its tests hold them.
#[test]
fn nobody_approves_an_exception_with_a_date_a_time_or_an_odd_number() {
    let exceptions = |approved_by: &str| {
        let exception = json!({
            "eval": "a/b", "check": "enough", "change": "does_not_apply",
            "reason": "Because.", "approved_by": approved_by,
        });
        json!({ "json": json!({ "exception": [exception] }).to_string() })
    };
    let count = |approved_by| {
        let repository = check("/root/open/exceptions", exceptions(approved_by));
        repository.exceptions.len()
    };
    for nobody in [
        "2026-12-26",
        "07:32:00",
        "2026-12-26T07:32:00",
        "2026-12-26T07:32:00+00:00",
        "2026-12-26T07:32:00-06:00",
        "nan",
        "inf",
        "-inf",
    ] {
        assert_eq!(count(nobody), 0, "{nobody}");
    }
    assert_eq!(count("Ada"), 1);
}
