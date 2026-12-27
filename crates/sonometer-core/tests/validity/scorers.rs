//! The checks on who scores the assertions that an eval selects.

use super::the_chat::example;
use super::{
    ADAPTER, CASES, Check, DataFile, Repository, Said, State, answer, assert_unusable, because_of,
    cases, of, problems,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const SET: &str = "evals/judge.json";
const KNOWN: &str = "Every selected assertion is in the catalogue or is the repository's own.";
const CODE: &str = "Code scores every selected assertion, so there is no judge to test.";
const NO_SET: &str = "A judge scores `a`, and no validation set tests that judge. Write `validation_set` under [eval.judge], with the path of a file of texts whose right verdict is known.";
const NOT_RUN: &str = "A judge scores `a`, and has not been run on its validation set yet. Run the judge on its validation set.";

fn own(scorer: &str) -> Value {
    json!({ "use": "own", "scorer": scorer })
}

fn code() -> Value {
    json!({ "use": "not_contains", "inputs": { "text": "case:planted" } })
}

fn graded() -> Value {
    json!({
        "use": "model_graded", "question": "Is it?",
        "verdicts": ["pass", "fail"], "pass_verdicts": ["pass"],
    })
}

/// The example with these assertions, all of them selected, and a judge with
/// a validation set. Null is an assertion with no entry.
fn with(assertions: &[(&str, Value)]) -> Value {
    let mut project = example();
    let eval = &mut project["eval"][0];
    eval["roles"]["judge"] = eval["roles"]["target"].clone();
    eval["judge"] = json!({ "validation_set": SET });
    let names: Vec<_> = assertions.iter().map(|(name, _)| *name).collect();
    eval["cases"]["select"]["assertions"] = json!(names);
    let entries = assertions.iter().filter(|(_, entry)| !entry.is_null());
    eval["assertions"] = entries.cloned().collect();
    project
}

/// The same with no validation set.
fn with_no_set(assertions: &[(&str, Value)]) -> Value {
    let mut project = with(assertions);
    if let Some(eval) = project["eval"][0].as_object_mut() {
        eval.remove("judge");
    }
    project
}

/// Files that suit it: each case has every selected assertion, and the set has
/// each verdict of each assertion.
fn files(project: &Value) -> BTreeMap<String, DataFile> {
    let selected = &project["eval"][0]["cases"]["select"]["assertions"];
    let names = || selected.as_array().into_iter().flatten();
    let mut cases = cases();
    for case in cases.as_array_mut().into_iter().flatten() {
        case["assertions"] = names().map(|name| json!({ "name": name })).collect();
    }
    let entry = |name: &Value, verdict: &str| {
        json!({
            "id": format!("{name} {verdict}"), "assertion": name,
            "shown": "The lighthouse sells umbrellas.", "verdict": verdict,
        })
    };
    let entries = names().flat_map(|name| [entry(name, "pass"), entry(name, "fail")]);
    let set = entries.collect::<Vec<_>>().into();
    BTreeMap::from([
        (ADAPTER.to_string(), DataFile::NotOpened),
        (CASES.to_string(), DataFile::Parsed(cases)),
        (SET.to_string(), DataFile::Parsed(set)),
    ])
}

fn answer_to(project: &Value) -> Repository {
    answer(&[("the-chat.toml", project.clone())], &files(project))
}

fn known(project: &Value) -> Said {
    of(&answer_to(project), Check::ScorerKnown)
}

fn tested(project: &Value) -> Said {
    of(&answer_to(project), Check::ScorerTested)
}

fn on(state: State, field: &str, said: impl Into<String>) -> Said {
    (state, Some(field.into()), said.into())
}

fn no_scorer(names: &str, first: &str) -> String {
    format!(
        "No scorer is known for what this eval selects: {names}. Each needs `use` in a table named after it, such as [eval.assertions.{first}]. Write `not_contains`, `contains_any`, `cost`, `model_graded` or `own`."
    )
}

fn does_not_say(field: &str, name: &str) -> Said {
    let said = format!(
        "This is not known, because `{field}` does not say what scores `{name}`. Correct `{field}` first."
    );
    on(State::NotKnown, "assertions", said)
}

#[test]
fn an_assertion_from_the_catalogue_or_of_the_repositorys_own_has_a_known_scorer() {
    let unselected = {
        let mut project = with(&[("a", code())]);
        project["eval"][0]["assertions"]["b"] = own("person");
        project
    };
    for project in [
        example(),
        with(&[("a", graded())]),
        with(&[("a", own("person")), ("b", own("code"))]),
        unselected,
    ] {
        let answer = answer_to(&project);
        let expected = on(State::Fine, "assertions", KNOWN);
        assert_eq!(of(&answer, Check::ScorerKnown), expected);
        assert_eq!(problems(&answer), [""; 0]);
    }
}

#[test]
fn a_selected_assertion_with_no_entry_or_no_known_use_is_a_problem() {
    let missing = json!({ "inputs": {} });
    let unknown = json!({ "use": "contans" });
    for (entry, field) in [
        (Value::Null, "assertions"),
        (missing.clone(), "assertions.a.use"),
        (unknown.clone(), "assertions.a.use"),
    ] {
        let answer = answer_to(&with(&[("b", code()), ("a", entry)]));
        let expected = on(State::Problem, field, no_scorer("`a`", "a"));
        assert_eq!(of(&answer, Check::ScorerKnown), expected);
        assert_eq!(problems(&answer), [field]);
        let expected = does_not_say(field, "a");
        assert_eq!(of(&answer, Check::ScorerTested), expected);
    }
    // No `[eval.assertions]` at all.
    let mut none = with(&[("a b", Value::Null)]);
    if let Some(eval) = none["eval"][0].as_object_mut() {
        eval.remove("assertions");
    }
    let expected = on(State::Problem, "assertions", no_scorer("`a b`", "\"a b\""));
    assert_eq!(known(&none), expected);
    // Of several, the first one selected gives the field, and all are named.
    let several = [("z", unknown), ("m", code()), ("a", Value::Null)];
    let said = no_scorer("`z`, `a`", "z");
    let expected = on(State::Problem, "assertions.z.use", said);
    assert_eq!(known(&with(&several)), expected);
    let said = no_scorer("`a`, `z`", "a");
    let [z, m, a] = several;
    let expected = on(State::Problem, "assertions", said);
    assert_eq!(known(&with(&[a, m, z])), expected);
}

#[test]
fn a_name_selected_twice_is_said_once() {
    let mut twice = with(&[("a", own("person")), ("a", own("person"))]);
    let said = "A person scores `a`, and Sonometer cannot test a person.";
    assert_eq!(tested(&twice), on(State::NotKnown, "assertions", said));
    twice["eval"][0]["assertions"] = json!({});
    let expected = on(State::Problem, "assertions", no_scorer("`a`", "a"));
    assert_eq!(known(&twice), expected);
}

#[test]
fn a_misspelt_name_that_no_case_uses_is_one_problem() {
    let mut project = example();
    project["eval"][0]["cases"]["select"]["assertions"] = json!(["line-absent", "line-absnt"]);
    let faults = || vec![(project.clone(), "cases.select.assertions")];
    assert_unusable(Check::ScorerKnown, "assertions", faults());
    assert_unusable(Check::ScorerTested, "assertions", faults());
}

#[test]
fn a_fault_in_what_both_checks_read_is_not_reported_again() {
    let at = |path: &str, value: Value| super::with([(path, value)]);
    let faults = || {
        vec![
            (at("cases", Value::Null), "cases"),
            (at("cases", json!("evals")), "cases"),
            (at("cases.select", Value::Null), "cases.select"),
            (at("cases.select", json!("a")), "cases.select"),
            // No case is selected.
            (at("cases.select.kinds", json!(["other"])), "cases.select"),
            (
                at("cases.select.assertions", json!([])),
                "cases.select.assertions",
            ),
            (at("assertions", json!("a")), "assertions"),
            (
                at("assertions.line-absent", json!("a")),
                "assertions.line-absent",
            ),
            (
                at("assertions.line-absent.use", json!(" ")),
                "assertions.line-absent.use",
            ),
            (
                at("assertions.line-absent.use", json!(7)),
                "assertions.line-absent.use",
            ),
        ]
    };
    assert_unusable(Check::ScorerKnown, "assertions", faults());
    assert_unusable(Check::ScorerTested, "assertions", faults());
}

#[test]
fn a_fault_elsewhere_changes_neither_check() {
    let at = |path: &str, value: Value| super::with([(path, value)]);
    let known = on(State::Fine, "assertions", KNOWN);
    let tested = on(State::Fine, "assertions", CODE);
    for (project, field) in [
        (at("cases.id", json!("")), "cases.id"),
        (
            at("cases.select.exclude", json!("a")),
            "cases.select.exclude",
        ),
        // The table has a problem, and what is selected can still be read.
        (at("cases.private", json!("Spring")), "cases"),
        (at("cases.file", Value::Null), "cases"),
        (
            at("assertions.line-absent.scorer", json!("judge")),
            "assertions.line-absent.scorer",
        ),
        (
            at("assertions.line-absent.inputs", json!({})),
            "assertions.line-absent.inputs.text",
        ),
        // No judge scores anything here.
        (
            at("judge", json!({ "validation_set": "" })),
            "judge.validation_set",
        ),
    ] {
        let answer = super::the_chat(project);
        assert_eq!(of(&answer, Check::ScorerKnown), known, "{field}");
        assert_eq!(of(&answer, Check::ScorerTested), tested, "{field}");
        assert_eq!(problems(&answer), [field]);
    }
}

#[test]
fn a_judge_with_no_validation_set_is_a_problem() {
    let judge = |judge: Value| {
        let mut project = with(&[("a", graded())]);
        project["eval"][0]["judge"] = judge;
        project
    };
    // A misspelt field is a problem of its own, and names no set.
    let answer = answer_to(&judge(json!({ "validaton_set": SET })));
    let expected = on(State::Problem, "judge.validation_set", NO_SET);
    assert_eq!(of(&answer, Check::ScorerTested), expected);
    let expected = ["judge.validaton_set", "judge.validation_set"];
    assert_eq!(problems(&answer), expected);
    for project in [
        with_no_set(&[("a", graded())]),
        with_no_set(&[("b", code()), ("a", own("judge")), ("c", own("person"))]),
        judge(json!({})),
    ] {
        let answer = answer_to(&project);
        let expected = on(State::Problem, "judge.validation_set", NO_SET);
        assert_eq!(of(&answer, Check::ScorerTested), expected);
        assert_eq!(problems(&answer), ["judge.validation_set"]);
    }
    let two = with_no_set(&[("b", graded()), ("a", own("judge"))]);
    let expected = NO_SET.replace("`a`", "`b`, `a`");
    assert_eq!(tested(&two).2, expected);
}

#[test]
fn a_judge_with_no_validation_set_is_told_whatever_is_wrong_with_the_rest() {
    let faulty_scorer = json!({ "use": "own", "scorer": "robot" });
    for (entry, others) in [
        (Value::Null, vec!["assertions"]),
        (json!({ "use": "contans" }), vec!["assertions.b.use"]),
        (json!({ "use": 7 }), vec!["assertions.b.use"]),
        (faulty_scorer, vec!["assertions.b.scorer"]),
    ] {
        for order in [["a", "b"], ["b", "a"]] {
            let entry = |name| (name, if name == "a" { graded() } else { entry.clone() });
            let answer = answer_to(&with_no_set(&order.map(entry)));
            let expected = on(State::Problem, "judge.validation_set", NO_SET);
            assert_eq!(of(&answer, Check::ScorerTested), expected);
            let mut found = problems(&answer);
            found.sort();
            let mut expected = [others.clone(), vec!["judge.validation_set"]].concat();
            expected.sort_unstable();
            assert_eq!(found, expected);
        }
    }
    // Nor does it wait until one of `file` and `private` is gone.
    let mut both = with_no_set(&[("a", graded())]);
    both["eval"][0]["cases"]["private"] = json!("Spring");
    let answer = answer_to(&both);
    assert_eq!(problems(&answer), ["cases", "judge.validation_set"]);
}

#[test]
fn a_problem_with_one_assertion_is_told_beside_a_fault_in_another() {
    for order in [["a", "b"], ["b", "a"]] {
        let entry = |name| {
            (
                name,
                if name == "a" {
                    json!({})
                } else {
                    json!({ "use": "" })
                },
            )
        };
        let answer = answer_to(&with(&order.map(entry)));
        let expected = on(State::Problem, "assertions.a.use", no_scorer("`a`", "a"));
        assert_eq!(of(&answer, Check::ScorerKnown), expected);
        assert_eq!(problems(&answer), ["assertions.b.use", "assertions.a.use"]);
    }
}

#[test]
fn whether_a_judge_passed_its_test_is_not_known_before_it_is_run() {
    let mut private = with(&[("a", graded())]);
    private["eval"][0]["judge"]["validation_set"] = json!("private:Spring");
    for project in [
        with(&[("a", graded())]),
        with(&[("b", code()), ("a", own("judge"))]),
        private,
    ] {
        let answer = answer_to(&project);
        let expected = on(State::NotKnown, "assertions", NOT_RUN);
        assert_eq!(of(&answer, Check::ScorerTested), expected);
        assert_eq!(problems(&answer), [""; 0]);
    }
}

#[test]
fn nothing_tests_a_person_and_code_needs_no_test() {
    let person = "A person scores `b`, `c`, and Sonometer cannot test a person.";
    let both = "A judge scores `a` and has not been run on its validation set yet, and a person scores `b`, whom Sonometer cannot test. Run the judge on its validation set.";
    for (project, state, said) in [
        (
            with_no_set(&[("b", own("person")), ("a", code()), ("c", own("person"))]),
            State::NotKnown,
            person,
        ),
        (
            with(&[("b", own("person")), ("a", graded())]),
            State::NotKnown,
            both,
        ),
        (example(), State::Fine, CODE),
        (
            with(&[("a", own("code")), ("b", code())]),
            State::Fine,
            CODE,
        ),
    ] {
        let answer = answer_to(&project);
        assert_eq!(
            of(&answer, Check::ScorerTested),
            on(state, "assertions", said)
        );
        assert_eq!(problems(&answer), [""; 0]);
    }
}

#[test]
fn a_fault_in_what_only_scorer_tested_reads_is_not_reported_again() {
    for scorer in [Value::Null, json!("robot"), json!(1)] {
        let mut entry = own("code");
        entry["scorer"] = scorer;
        if entry["scorer"].is_null() {
            entry = json!({ "use": "own" });
        }
        let answer = answer_to(&with(&[("a", entry), ("b", graded())]));
        let said = because_of("assertions.a.scorer");
        let expected = on(State::NotKnown, "assertions", said);
        assert_eq!(of(&answer, Check::ScorerTested), expected);
        assert_eq!(
            of(&answer, Check::ScorerKnown),
            on(State::Fine, "assertions", KNOWN)
        );
        assert_eq!(problems(&answer), ["assertions.a.scorer"]);
    }
    for (judge, field) in [
        (json!("evals"), "judge"),
        (json!({ "validation_set": "" }), "judge.validation_set"),
        (
            json!({ "validation_set": "evals/none.json" }),
            "judge.validation_set",
        ),
    ] {
        let mut project = with(&[("a", graded())]);
        project["eval"][0]["judge"] = judge;
        let answer = answer_to(&project);
        let expected = on(State::NotKnown, "assertions", because_of(field));
        assert_eq!(of(&answer, Check::ScorerTested), expected);
        assert_eq!(problems(&answer), [field]);
    }
    // The set is there, and its content has a fault.
    let project = with(&[("a", graded())]);
    let mut files = files(&project);
    files.insert(SET.into(), DataFile::Parsed(json!([])));
    let answer = answer(&[("the-chat.toml", project)], &files);
    let said = because_of("judge.validation_set");
    assert_eq!(of(&answer, Check::ScorerTested).2, said);
    assert_eq!(problems(&answer), ["judge.validation_set"]);
}

#[test]
fn a_validation_set_that_cannot_be_read_is_named() {
    let project = with(&[("a", graded())]);
    let by_a_person = with(&[("a", own("person"))]);
    for file in [DataFile::NotOpened, DataFile::NotJson { line: Some(2) }] {
        let with_file = |project: &Value| {
            let mut files = files(project);
            files.insert(SET.into(), file.clone());
            answer(&[("the-chat.toml", project.clone())], &files)
        };
        let answer = with_file(&project);
        let said = "This is not known, because the validation set `evals/judge.json` cannot be read. Correct `evals/judge.json` first.";
        let expected = on(State::NotKnown, "assertions", said);
        assert_eq!(of(&answer, Check::ScorerTested), expected);
        let known = on(State::Fine, "assertions", KNOWN);
        assert_eq!(of(&answer, Check::ScorerKnown), known);
        // The one problem is on the file, and has no field.
        assert_eq!(problems(&answer), [""]);
        // With no judge, nothing is asked of the set.
        let said = "A person scores `a`, and Sonometer cannot test a person.";
        assert_eq!(of(&with_file(&by_a_person), Check::ScorerTested).2, said);
    }
}

#[test]
fn of_several_faults_the_first_in_the_order_of_the_story_is_named() {
    let faulty_use = json!({ "use": 7 });
    let faulty_scorer = json!({ "use": "own", "scorer": 7 });
    let mut project = with(&[
        ("a", faulty_scorer.clone()),
        ("b", faulty_use),
        ("c", graded()),
        ("d", faulty_scorer),
    ]);
    project["eval"][0]["judge"]["validation_set"] = json!("");
    assert_eq!(known(&project).2, because_of("assertions.b.use"));
    assert_eq!(tested(&project).2, because_of("assertions.b.use"));
    project["eval"][0]["assertions"]["b"] = code();
    assert_eq!(tested(&project).2, because_of("assertions.a.scorer"));
    project["eval"][0]["assertions"]["a"] = code();
    project["eval"][0]["assertions"]["d"] = code();
    assert_eq!(tested(&project).2, because_of("judge.validation_set"));
    project["eval"][0]["cases"]["select"]["assertions"] = json!([]);
    assert_eq!(tested(&project).2, because_of("cases.select.assertions"));
    // The field itself comes before a table that holds it.
    project["eval"][0]["cases"]["private"] = json!("Spring");
    assert_eq!(tested(&project).2, because_of("cases.select.assertions"));
}

#[test]
fn a_fault_in_one_of_two_evals_with_the_same_slug_counts_for_both() {
    for entry in [code(), own("code")] {
        let sound = with(&[("a", entry)]);
        for (faulty, field, known) in [
            (json!({ "use": 7 }), "assertions.a.use", false),
            (own("robot"), "assertions.a.scorer", true),
        ] {
            // Only an own assertion reads a scorer.
            if known && sound["eval"][0]["assertions"]["a"]["use"] != "own" {
                continue;
            }
            let mut project = sound.clone();
            let other = with(&[("a", faulty)]);
            project["eval"] = json!([sound["eval"][0], other["eval"][0]]);
            let answer = answer_to(&project);
            assert_eq!(problems(&answer), ["slug", field]);
            // The first eval is the sound one.
            let expected = on(State::NotKnown, "assertions", because_of(field));
            assert_eq!(of(&answer, Check::ScorerTested), expected);
            let fine = on(State::Fine, "assertions", KNOWN);
            let expected = if known { fine } else { expected };
            assert_eq!(of(&answer, Check::ScorerKnown), expected);
        }
    }
}
