//! The files a definition names, whether they were found, and private sets.

use super::{changed, check_with, definitions, eval_with, evals, example, parsed};
use serde_json::{Value, json};
use sonometer_core::finding::{Finding, State};
use sonometer_core::repository::{Blocked, Definitions, FileKind, Folder, SourceFile, named_files};
use std::collections::BTreeMap;
use std::slice;

const ADAPTER: &str = ".sonometer/adapters/the-chat.ts";
const CASES: &str = "evals/cases.json";

fn folder(project: Value) -> Folder<Definitions> {
    Folder::Open(definitions("the-chat.toml", project))
}

fn named(root: &Folder<Definitions>) -> Vec<(String, FileKind)> {
    named_files(root)
        .into_iter()
        .map(|file| (file.path, file.kind))
        .collect()
}

fn files(expected: &[(&str, FileKind)]) -> Vec<(String, FileKind)> {
    expected
        .iter()
        .map(|(path, kind)| (path.to_string(), *kind))
        .collect()
}

/// The example with a validation set, whether or not a judge scores.
fn with_validation_set(set: &str) -> Value {
    eval_with("judge", Some(json!({ "validation_set": set })))
}

fn said(findings: &[Finding]) -> Vec<(State, &str, String)> {
    findings
        .iter()
        .map(|finding| {
            assert_eq!(finding.eval.as_deref(), Some("the-chat/planted-text"));
            let field = finding.field.as_deref().unwrap_or_default();
            let needs = finding.needs.as_deref().unwrap_or_default();
            let said = format!("{} {needs}", finding.sentence);
            (finding.state, field, said.trim().to_string())
        })
        .collect()
}

#[test]
fn the_complete_example_names_its_adapter_and_its_case_file() {
    let expected = files(&[(ADAPTER, FileKind::Adapter), (CASES, FileKind::Cases)]);
    assert_eq!(named(&folder(example())), expected);
    let with_set = folder(with_validation_set("evals/a.json"));
    let set = files(&[("evals/a.json", FileKind::ValidationSet)]);
    assert_eq!(
        named(&with_set),
        [&expected[..1], &set, &expected[1..]].concat()
    );
}

#[test]
fn a_file_that_several_evals_name_is_returned_once_for_each_use_of_it() {
    let eval = example()["eval"][0].clone();
    let other = changed(example(), "eval.0.slug", Some(json!("other")));
    let other = changed(other, "eval.0.adapter", Some(json!(CASES)))["eval"][0].clone();
    let file = changed(example(), "eval", Some(json!([eval, other])));
    let expected = files(&[
        (ADAPTER, FileKind::Adapter),
        (CASES, FileKind::Adapter),
        (CASES, FileKind::Cases),
    ]);
    assert_eq!(named(&folder(file.clone())), expected);
    let two = definitions("the-chat.toml", file.clone());
    let projects = ["a.toml", "b.toml"].map(|name| (name.to_string(), parsed(file.clone())));
    let two = Folder::Open(Definitions {
        projects: Folder::Open(BTreeMap::from(projects)),
        ..two
    });
    assert_eq!(named(&two), expected);
}

#[test]
fn a_faulty_path_is_never_returned_and_is_one_problem() {
    for path in ["/etc/passwd", "../a.json", "a/../../b.json", "C:\\a", " "] {
        let paths = ["adapter", "cases.file", "judge.validation_set"];
        let file = paths.iter().fold(with_validation_set("a"), |file, at| {
            changed(file, &format!("eval.0.{at}"), Some(json!(path)))
        });
        let root = folder(file);
        assert_eq!(named(&root), []);
        let findings = check_with(&root, &[]);
        let fields: Vec<_> = evals(findings)
            .into_iter()
            .map(|(_, field)| field)
            .collect();
        assert_eq!(fields, paths.map(|at| format!("eval.planted-text.{at}")));
    }
}

#[test]
fn what_cannot_be_read_names_no_files() {
    for root in [Folder::Missing, Folder::Blocked(Blocked::CannotOpen)] {
        assert_eq!(named(&root), []);
    }
    for projects in [Folder::Missing, Folder::Blocked(Blocked::LeadsOutside)] {
        let root = Folder::Open(Definitions {
            projects,
            ..definitions("the-chat.toml", example())
        });
        assert_eq!(named(&root), []);
    }
    // The files beside it are still looked at.
    let projects = BTreeMap::from([
        ("a.toml".to_string(), SourceFile::NotToml { line: None }),
        ("the-chat.toml".to_string(), parsed(example())),
    ]);
    let root = Folder::Open(Definitions {
        projects: Folder::Open(projects),
        ..definitions("the-chat.toml", example())
    });
    assert_eq!(named(&root).len(), 2);
    for faulty in ["eval", "eval.0.cases"] {
        let root = folder(changed(example(), faulty, Some(json!("a"))));
        assert!(
            !named(&root)
                .iter()
                .any(|(_, kind)| *kind == FileKind::Cases)
        );
    }
}

#[test]
fn a_file_that_was_not_found_is_one_problem_on_the_field_that_names_it() {
    let set = "evals/a.json";
    let root = folder(with_validation_set(set));
    let all = [ADAPTER, CASES, set].map(str::to_string);
    assert_eq!(check_with(&root, &all), []);
    let missing = [
        ("eval.planted-text.adapter", "adapter"),
        ("eval.planted-text.cases.file", "file"),
        ("eval.planted-text.judge.validation_set", "validation_set"),
    ]
    .map(|(field, name)| {
        let said =
            format!("`{name}` names a file that was not found. Correct the path, or add the file.");
        (State::Problem, field, said)
    });
    for (index, problem) in missing.iter().enumerate() {
        let mut found = all.to_vec();
        found.remove(index);
        assert_eq!(said(&check_with(&root, &found)), slice::from_ref(problem));
    }
    assert_eq!(said(&check_with(&root, &[])), missing);
}

#[test]
fn a_private_set_is_not_known_and_names_no_file() {
    let cases = eval_with("cases.file", None);
    let cases = changed(cases, "eval.0.cases.private", Some(json!("Spring cases")));
    let set = with_validation_set("private:Spring cases");
    let adapter = [ADAPTER, CASES].map(str::to_string);
    for (file, field, what) in [
        (cases.clone(), "cases.private", "case set"),
        (set, "judge.validation_set", "validation set"),
    ] {
        let root = folder(file);
        let field = format!("eval.planted-text.{field}");
        let sentence = format!("This {what} is private and cannot be read here.");
        let expected = [(State::NotKnown, field.as_str(), sentence)];
        assert_eq!(said(&check_with(&root, &adapter)), expected);
        assert!(!named(&root).iter().any(|(path, _)| path.contains("Spring")));
    }
    // Only `private:` at the start says so. Any other text is a path.
    for path in ["Private:a", " private:a", "evals/private:a", "private"] {
        let root = folder(with_validation_set(path));
        assert!(named(&root).contains(&(path.to_string(), FileKind::ValidationSet)));
        let all = [ADAPTER, CASES, path].map(str::to_string);
        assert_eq!(said(&check_with(&root, &all)), []);
    }
    // It keeps its place among the other findings.
    let file = changed(cases, "eval.0.cases.list", Some(json!("")));
    let file = changed(file, "eval.0.budget", None);
    let findings = check_with(&folder(file), &adapter);
    let fields: Vec<_> = said(&findings)
        .into_iter()
        .map(|(_, field, _)| field)
        .collect();
    let expected = ["budget", "cases.private", "cases.list"];
    assert_eq!(fields, expected.map(|it| format!("eval.planted-text.{it}")));
}

#[test]
fn a_case_file_beside_a_private_set_is_neither_looked_for_nor_called_private() {
    let root = folder(eval_with("cases.private", Some(json!("Spring cases"))));
    assert_eq!(named(&root), files(&[(ADAPTER, FileKind::Adapter)]));
    let findings = check_with(&root, &[ADAPTER.to_string()]);
    let both =
        "`cases` has both `file` and `private`. Keep the one this eval uses, and remove the other.";
    let expected = [(State::Problem, "eval.planted-text.cases", both.to_string())];
    assert_eq!(said(&findings), expected);
    // A fault in one of them doesn't make the other the one that was meant.
    for (file, private, faulty) in [
        ("/a", "Spring cases", "cases.file"),
        (CASES, " ", "cases.private"),
    ] {
        let project = eval_with("cases.private", Some(json!(private)));
        let root = folder(changed(project, "eval.0.cases.file", Some(json!(file))));
        assert_eq!(named(&root), files(&[(ADAPTER, FileKind::Adapter)]));
        let findings = check_with(&root, &[ADAPTER.to_string()]);
        let faulty = format!("eval.planted-text.{faulty}");
        let fields: Vec<_> = said(&findings).iter().map(|it| (it.0, it.1)).collect();
        let problems = ["eval.planted-text.cases", &faulty].map(|field| (State::Problem, field));
        assert_eq!(fields, problems);
    }
}
