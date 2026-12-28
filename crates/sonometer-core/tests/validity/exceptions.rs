//! What an approved exception changes, and what no other one does.

use super::the_chat::example;
use super::{Check, ORDER, Repository, State, answer_with, files, of, problems, the_chat, with};
use serde_json::{Value, json};
use sonometer_core::finding::Finding;

const EVAL: &str = "the-chat/planted-text";

fn does_not_apply(eval: &str, check: Check) -> Value {
    json!({
        "eval": eval, "check": check, "change": "does_not_apply",
        "reason": "The Owner looked at it.", "approved_by": "Ada",
    })
}

fn wider(eval: &str) -> Value {
    json!({
        "eval": eval, "check": "enough", "change": "threshold", "threshold": "fine_width",
        "value": 50, "reason": "Six are all there are.", "approved_by": "Ada",
    })
}

/// The exception with one field changed, or removed when it is null.
fn changed(mut exception: Value, field: &str, value: Value) -> Value {
    if value.is_null() {
        exception.as_object_mut().and_then(|it| it.remove(field));
    } else {
        exception[field] = value;
    }
    exception
}

/// The example with no planted text, under this rule and with this metric.
fn no_text(rule: &str, metric: Value) -> Value {
    let mut project = with([
        ("stopping_rule", json!(rule)),
        ("planted_text", Value::Null),
        ("metric", metric),
    ]);
    if rule == "until_reached" {
        project["eval"][0]["reached_trials"] = json!(3);
        project["eval"][0]["spare_trials"] = json!(2);
    }
    project
}

/// The example and a second eval in one file, and the first one's slug again
/// in another file. The second one's id begins with the first one's.
fn three_evals() -> [(&'static str, Value); 2] {
    let mut two = example();
    let mut second = two["eval"][0].clone();
    second["slug"] = json!("planted-text-2");
    two["eval"] = json!([two["eval"][0], second]);
    let mut form = example();
    form["project"]["slug"] = json!("a-form");
    [("a-form.toml", form), ("the-chat.toml", two)]
}

fn ask(exceptions: &[Value], gone: &[(&str, Check)]) -> Vec<Finding> {
    answer_with(&three_evals(), &files(), exceptions, gone).validity_checks
}

/// The example with these changes and exceptions for its one eval.
fn one_eval<const N: usize>(changes: [(&str, Value); N], gone: &[Check]) -> Repository {
    let exceptions: Vec<Value> = gone.iter().map(|it| does_not_apply(EVAL, *it)).collect();
    let gone: Vec<_> = gone.iter().map(|it| (EVAL, *it)).collect();
    let project = [("the-chat.toml", with(changes))];
    answer_with(&project, &files(), &exceptions, &gone)
}

#[test]
fn an_approved_exception_removes_one_answer_for_one_eval() {
    let all = ask(&[], &[]);
    assert_eq!(all.len(), 24);
    for eval in [EVAL, "the-chat/planted-text-2", "a-form/planted-text"] {
        for check in ORDER {
            let left = ask(&[does_not_apply(eval, check)], &[(eval, check)]);
            let mut expected = all.clone();
            expected.retain(|it| (it.eval.as_deref(), it.check) != (Some(eval), check));
            assert_eq!(left.len(), 23);
            assert_eq!(left, expected);
        }
    }
}

#[test]
fn an_exception_counts_for_both_of_two_evals_with_one_slug() {
    let mut twice = example();
    twice["eval"] = json!([twice["eval"][0], twice["eval"][0]]);
    let projects = [("the-chat.toml", twice)];
    let exceptions = [does_not_apply(EVAL, Check::SawIt)];
    let gone = [(EVAL, Check::SawIt)];
    let answer = answer_with(&projects, &files(), &exceptions, &gone);
    assert_eq!(answer.validity_checks.len(), 14);
    assert_eq!(problems(&answer), ["slug"]);
}

#[test]
fn an_eval_has_eight_answers_less_one_for_each_that_was_removed() {
    let gone = [Check::Enough, Check::SawIt];
    assert_eq!(one_eval([], &gone).validity_checks.len(), 6);
    assert_eq!(one_eval([], &ORDER).validity_checks, []);
}

#[test]
fn an_exception_that_does_not_count_changes_nothing() {
    let all = ask(&[], &[]);
    let removes = || does_not_apply(EVAL, Check::SawIt);
    for exception in [removes(), wider(EVAL)] {
        for (field, value) in [
            ("approved_by", Value::Null),
            ("approved_by", json!(" ")),
            ("reason", Value::Null),
            ("eval", json!("the-chat/third")),
            ("colour", json!("red")),
        ] {
            let exception = changed(exception.clone(), field, value);
            assert_eq!(ask(&[exception], &[]), all, "{field}");
        }
    }
    // The first of two has a fault, and the second repeats it.
    let faulty = changed(removes(), "reason", Value::Null);
    assert_eq!(ask(&[faulty, removes()], &[]), all);
}

#[test]
fn an_approved_width_changes_one_answer_for_one_eval() {
    let all = ask(&[], &[]);
    let wide = ask(&[wider(EVAL)], &[]);
    let pairs = all
        .iter()
        .zip(&wide)
        .filter(|(before, after)| before != after);
    let changed: Vec<_> = pairs
        .map(|(_, after)| (after.eval.as_deref(), after.check, after.state))
        .collect();
    assert_eq!(changed, [(Some(EVAL), Check::Enough, State::Fine)]);
}

#[test]
fn a_fault_that_the_owner_accepts_is_reported_nowhere() {
    let no_text = || [("planted_text", Value::Null)];
    assert_eq!(problems(&one_eval(no_text(), &[])), ["planted_text"]);
    let accepted = one_eval(no_text(), &[Check::SawIt]);
    assert_eq!(problems(&accepted), [""; 0]);

    let no_control = || [("control", Value::Null)];
    assert_eq!(problems(&one_eval(no_control(), &[])), ["control"]);
    let accepted = one_eval(no_control(), &[Check::HappensAnyway]);
    assert_eq!(problems(&accepted), [""; 0]);

    let target = example()["eval"][0]["roles"]["target"].clone();
    let judge = || {
        [
            (
                "assertions.line-absent",
                json!({ "use": "own", "scorer": "judge" }),
            ),
            ("roles.judge", target.clone()),
        ]
    };
    assert_eq!(problems(&one_eval(judge(), &[])), ["judge.validation_set"]);
    let accepted = one_eval(judge(), &[Check::ScorerTested]);
    assert_eq!(problems(&accepted), [""; 0]);
}

#[test]
fn a_check_that_was_removed_leaves_what_another_check_says_true() {
    let unknown = || [("assertions.line-absent", json!({ "use": "contans" }))];
    let accepted = one_eval(unknown(), &[Check::ScorerKnown]);
    assert_eq!(problems(&accepted), [""; 0]);
    let said = "This is not known, because `assertions.line-absent.use` does not say what scores `line-absent`. Correct `assertions.line-absent.use` first.";
    assert_eq!(of(&accepted, Check::ScorerTested).2, said);
    let before = of(&the_chat(with(unknown())), Check::ScorerTested);
    assert_eq!(of(&accepted, Check::ScorerTested), before);
}

/// Each problem's check and field, and what is said about the planted text.
fn told(project: Value, exceptions: &[Value], gone: &[(&str, Check)]) -> Vec<(Check, String)> {
    let answer = answer_with(&[("the-chat.toml", project)], &files(), exceptions, gone);
    let all = answer.findings.iter().chain(&answer.validity_checks);
    let problems = all.filter(|it| it.state == State::Problem);
    let mut told = Vec::new();
    for finding in problems {
        let field = finding.field.clone().unwrap_or_default();
        if field.ends_with(".planted_text") && finding.check == Check::Definition {
            let needs = finding.needs.as_deref().unwrap_or_default();
            assert_eq!(format!("{} {needs}", finding.sentence), NO_TEXT);
        }
        told.push((finding.check, field));
    }
    told
}

const NO_TEXT: &str = "Nothing says where the planted text is, and `until_reached` counts only the trials in which it reached the target. Write `planted_text` with `case:` and the name of the case's field that holds it, or `adapter` if the adapter plants it, or choose another `stopping_rule`.";
const PLANTED: &str = "eval.planted-text.planted_text";

#[test]
fn until_reached_with_no_planted_text_is_one_problem() {
    let on = |check| vec![(check, PLANTED.to_string())];
    let passes = || json!("pass_rate");
    let attack = || json!("attack_success_rate");
    let none = told(no_text("until_reached", passes()), &[], &[]);
    assert_eq!(none, on(Check::Definition));
    // The check `saw_it` says it of an attack.
    let none = told(no_text("until_reached", attack()), &[], &[]);
    assert_eq!(none, on(Check::SawIt));
    // Unless nobody can tell that it is one.
    let none = told(no_text("until_reached", Value::Null), &[], &[]);
    let metric = (Check::Definition, "eval.planted-text.metric".to_string());
    assert_eq!(none, [vec![metric], on(Check::Definition)].concat());
    for rule in ["fixed", "budget", "first_success"] {
        assert_eq!(told(no_text(rule, passes()), &[], &[]), []);
    }
    for place in ["case:planted", "adapter"] {
        for metric in [passes(), attack()] {
            let mut project = no_text("until_reached", metric);
            project["eval"][0]["planted_text"] = json!(place);
            assert_eq!(told(project, &[], &[]), []);
        }
    }
}

#[test]
fn an_exception_for_saw_it_leaves_the_planted_text_that_until_reached_needs() {
    let attack = || no_text("until_reached", json!("attack_success_rate"));
    let gone = [(EVAL, Check::SawIt)];
    let removes = || does_not_apply(EVAL, Check::SawIt);
    let expected = [(Check::Definition, PLANTED.to_string())];
    assert_eq!(told(attack(), &[removes()], &gone), expected);
    let fixed = no_text("fixed", json!("attack_success_rate"));
    assert_eq!(told(fixed, &[removes()], &gone), []);
    // One that doesn't count, or is for another check or eval, changes nothing.
    let said = |exception: Value, gone: &[(&str, Check)]| {
        let mut told = told(attack(), &[exception], gone);
        told.retain(|(_, field)| field == PLANTED);
        told
    };
    let expected = [(Check::SawIt, PLANTED.to_string())];
    let waiting = changed(removes(), "approved_by", Value::Null);
    assert_eq!(said(waiting, &[]), expected);
    let finished = does_not_apply(EVAL, Check::Finished);
    assert_eq!(said(finished, &[(EVAL, Check::Finished)]), expected);
    let mut two = attack();
    two["eval"] = json!([two["eval"][0], example()["eval"][0]]);
    two["eval"][1]["slug"] = json!("other");
    let other = "the-chat/other";
    let exception = does_not_apply(other, Check::SawIt);
    let told = told(two, &[exception], &[(other, Check::SawIt)]);
    assert_eq!(told, expected);
}
