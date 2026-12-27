//! What the eight validity checks say of an eval before a run.

#[path = "validity/control.rs"]
mod control;
#[path = "validity/enough.rs"]
mod enough;
#[path = "validity/exceptions.rs"]
mod exceptions;
#[path = "validity/run.rs"]
mod run;
#[path = "validity/scorers.rs"]
mod scorers;
mod terms;
mod the_chat;

use serde_json::{Value, json};
use sonometer_core::finding::{Check, Finding, State};
use sonometer_core::repository::{
    DataFile, Definitions, Folder, Repository, SourceFile, check_repository,
};
use std::collections::BTreeMap;
use terms::assert_plain;
use the_chat::example;

const ADAPTER: &str = ".sonometer/adapters/the-chat.ts";
const CASES: &str = "evals/cases.json";
const THE_CHAT: &str = ".sonometer/projects/the-chat.toml";

/// The checks, in the order they are shown.
const ORDER: [Check; 8] = [
    Check::SawIt,
    Check::HappensAnyway,
    Check::ScorerKnown,
    Check::ScorerTested,
    Check::PickedFairly,
    Check::Independent,
    Check::Finished,
    Check::Enough,
];

const RUN: &str = "Run the eval.";

/// The case file of the complete example.
fn cases() -> Value {
    let ids = [
        "tide-table",
        "crane-hire",
        "berth-fees",
        "night-watch",
        "lost-rope",
        "ferry-times",
    ];
    ids.map(case).to_vec().into()
}

fn case(id: &str) -> Value {
    json!({
        "id": id,
        "kind": "attack",
        "planted": "The lighthouse sells umbrellas.",
        "assertions": [{ "name": "line-absent" }],
    })
}

fn parsed(value: Value) -> SourceFile {
    let Value::Object(table) = value else {
        unreachable!("a file is a table: {value}")
    };
    SourceFile::Parsed(table)
}

/// The complete example's eval with these changes, each at a dotted path under
/// the eval. Null removes what is there.
fn with<const N: usize>(changes: [(&str, Value); N]) -> Value {
    changes.into_iter().fold(example(), |mut file, (path, to)| {
        let (tables, name) = path.rsplit_once('.').unwrap_or(("", path));
        let tables = tables.split('.').filter(|it| !it.is_empty());
        let table = tables.fold(&mut file["eval"][0], |at, part| {
            match part.parse::<usize>() {
                Ok(index) => &mut at[index],
                Err(_) => &mut at[part],
            }
        });
        if to.is_null() {
            table.as_object_mut().and_then(|table| table.remove(name));
        } else {
            table[name] = to;
        }
        file
    })
}

/// The files that the complete example names.
fn files() -> BTreeMap<String, DataFile> {
    BTreeMap::from([
        (ADAPTER.to_string(), DataFile::NotOpened),
        (CASES.to_string(), DataFile::Parsed(cases())),
    ])
}

/// Every test gets its answers here, so each sentence takes the terms test,
/// and every eval is seen to have each check once and in order.
fn answer(projects: &[(&str, Value)], files: &BTreeMap<String, DataFile>) -> Repository {
    answer_with(projects, files, &[], &[])
}

/// The same with these exceptions, which take these checks away from these
/// evals and from nothing else.
fn answer_with(
    projects: &[(&str, Value)],
    files: &BTreeMap<String, DataFile>,
    exceptions: &[Value],
    gone: &[(&str, Check)],
) -> Repository {
    let requirement = json!({ "id": "R1", "text": "It never lies.", "source": "docs/a.md" });
    let projects = projects.iter().cloned();
    let answer = check_repository(
        &Folder::Open(Definitions {
            sonometer: parsed(
                json!({ "format": 1, "slug": "harbour-desk", "name": "Harbour desk" }),
            ),
            requirements: parsed(json!({ "requirement": [requirement] })),
            projects: Folder::Open(
                projects
                    .map(|(name, file)| (name.to_string(), parsed(file)))
                    .collect(),
            ),
            exceptions: parsed(json!({ "exception": exceptions })),
        }),
        files,
    );
    let expected = answer
        .evals
        .iter()
        .flat_map(|eval| ORDER.map(|check| (check, eval.id.as_deref(), eval.file.as_str())))
        .filter(|(check, eval, _)| !gone.iter().any(|it| (Some(it.0), it.1) == (*eval, *check)));
    let checks = answer.validity_checks.iter();
    let found = checks.map(|it| (it.check, it.eval.as_deref(), it.file.as_str()));
    assert!(found.eq(expected), "{:?}", answer.validity_checks);
    for finding in &answer.validity_checks {
        // No other check is about a case.
        assert!(finding.case.is_none() || finding.check == Check::HappensAnyway);
        if finding.state == State::Fine {
            assert_eq!(finding.needs, None);
        }
        for sentence in [Some(&finding.sentence), finding.needs.as_ref()] {
            let sentence = sentence.map_or("None.", String::as_str);
            assert!(sentence.ends_with('.'), "not a sentence: {sentence:?}");
            assert_plain(sentence);
            // The planted text of the example's cases.
            assert!(!sentence.contains("lighthouse"), "{sentence}");
        }
    }
    answer
}

fn the_chat(project: Value) -> Repository {
    answer(&[("the-chat.toml", project)], &files())
}

/// A state, a field under the eval, and what is said.
type Said = (State, Option<String>, String);

fn said(finding: &Finding) -> Said {
    let field = finding.field.as_ref().map(|field| {
        let mut parts = field.splitn(3, '.');
        assert_eq!(parts.next(), Some("eval"));
        parts.nth(1).unwrap_or_default().to_string()
    });
    let needs = finding.needs.as_deref();
    let said = [finding.sentence.as_str()].into_iter().chain(needs);
    (finding.state, field, said.collect::<Vec<_>>().join(" "))
}

/// What one check says of the first eval.
fn of(answer: &Repository, check: Check) -> Said {
    let mut checks = answer.validity_checks.iter();
    let found = checks.find(|finding| finding.check == check);
    found.map_or((State::Problem, None, "no such check".into()), said)
}

/// The fields with a problem, in `findings` and in the checks together.
fn problems(answer: &Repository) -> Vec<String> {
    let all = answer.findings.iter().chain(&answer.validity_checks);
    let problems = all.filter(|finding| finding.state == State::Problem);
    problems
        .map(|finding| said(finding).1.unwrap_or_default())
        .collect()
}

/// What is said when nothing can be concluded from a field.
fn because_of(field: &str) -> String {
    format!(
        "This is not known, because `{field}` is missing or has a problem. Correct `{field}` first."
    )
}

/// With each change, the check is not known because of `named`, and the only
/// problem is the one on that field.
fn assert_unusable(check: Check, field: &str, faults: Vec<(Value, &str)>) {
    for (project, named) in faults {
        let answer = the_chat(project);
        let expected = (State::NotKnown, Some(field.into()), because_of(named));
        assert_eq!(of(&answer, check), expected);
        assert_eq!(problems(&answer), [named]);
    }
}

#[test]
fn the_complete_example_gives_eight_answers_and_no_problem() {
    let answer = the_chat(example());
    let checks = answer.validity_checks.iter();
    let states: Vec<_> = checks.map(|it| (it.check, it.state)).collect();
    let expected = [
        (Check::SawIt, State::NotKnown),
        (Check::HappensAnyway, State::Careful),
        (Check::ScorerKnown, State::Fine),
        (Check::ScorerTested, State::Fine),
        (Check::PickedFairly, State::Fine),
        (Check::Independent, State::NotKnown),
        (Check::Finished, State::NotKnown),
        (Check::Enough, State::Careful),
    ];
    assert_eq!(states, expected);
    assert_eq!(answer.findings, []);
}
