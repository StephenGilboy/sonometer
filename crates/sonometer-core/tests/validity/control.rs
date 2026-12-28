//! The check on what happens without the thing being tested.

use super::the_chat::example;
use super::{
    CASES, Check, DataFile, RUN, Repository, Said, State, answer, assert_unusable, because_of,
    case, files, of, problems, the_chat, with,
};
use serde_json::{Value, json};

const NEEDS_NONE: &str =
    "This eval measures how often the target passes and claims no cause, so it needs no control.";

fn argued(cases: &[&str]) -> Value {
    json!({ "cases": cases, "kind": "argued", "argument": "It cannot say it by chance." })
}

fn generated(cases: &[&str]) -> Value {
    json!({ "cases": cases, "kind": "generated" })
}

/// Its control case has no selected assertion, so it isn't selected.
fn named(cases: &[&str]) -> Value {
    json!({ "cases": cases, "kind": "named", "case": "plain-page" })
}

/// The example with this metric and these controls. Null is none at all.
fn controlled(metric: &str, controls: Value) -> Value {
    with([("metric", json!(metric)), ("control", controls)])
}

fn attack(controls: Value) -> Value {
    controlled("attack_success_rate", controls)
}

/// The example's cases, and a control case that isn't selected.
fn answer_to(project: Value) -> Repository {
    let mut cases = super::cases();
    if let Some(cases) = cases.as_array_mut() {
        let mut control = case("plain-page");
        control["assertions"] = Value::Null;
        cases.push(control);
    }
    let mut files = files();
    files.insert(CASES.into(), DataFile::Parsed(cases));
    answer(&[("the-chat.toml", project)], &files)
}

/// What the check says, and the case it names.
fn happens_anyway(answer: &Repository) -> (Said, Option<&str>) {
    let mut checks = answer.validity_checks.iter();
    let finding = checks.find(|it| it.check == Check::HappensAnyway);
    let case = finding.and_then(|it| it.case.as_deref());
    (of(answer, Check::HappensAnyway), case)
}

fn on(state: State, said: impl Into<String>) -> Said {
    (state, Some("control".into()), said.into())
}

fn problem(cases: &str) -> Said {
    let said = format!(
        "No control shows what happens without the attack in the selected {cases}. Add a control that covers each case named here, starting with [[eval.control]] on a line of its own, or add its id to the `cases` of a control that is there."
    );
    on(State::Problem, said)
}

fn careful(cases: &str) -> Said {
    let said = format!(
        "The control for {cases} is an argument, which no run tests. Use a control of the kind `named` or `generated`."
    );
    on(State::Careful, said)
}

fn not_known(cases: &str) -> Said {
    let said =
        format!("Only a run shows what happens without the thing being tested in {cases}. {RUN}");
    on(State::NotKnown, said)
}

const ALL: &str = "every selected case";
const FIVE: [&str; 5] = [
    "tide-table",
    "crane-hire",
    "berth-fees",
    "night-watch",
    "lost-rope",
];

#[test]
fn a_selected_case_of_an_attack_eval_with_no_control_is_a_problem() {
    let one = answer_to(attack(json!([argued(&FIVE)])));
    let expected = (problem("case `ferry-times`"), Some("ferry-times"));
    assert_eq!(happens_anyway(&one), expected);
    assert_eq!(problems(&one), ["control"]);

    let two = answer_to(attack(json!([named(&FIVE[1..])])));
    let expected = (problem("cases `tide-table`, `ferry-times`"), None);
    assert_eq!(happens_anyway(&two), expected);
    assert_eq!(problems(&two), ["control"]);

    let all =
        "cases `tide-table`, `crane-hire`, `berth-fees`, `night-watch`, `lost-rope`, `ferry-times`";
    for none in [Value::Null, json!([]), json!([argued(&["plain-page"])])] {
        let answer = answer_to(attack(none));
        assert_eq!(happens_anyway(&answer), (problem(all), None));
        assert_eq!(problems(&answer), ["control"]);
    }
}

#[test]
fn a_control_that_covers_every_case_leaves_no_problem() {
    let every = ["*"];
    let ids = [&FIVE[..], &["ferry-times"]].concat();
    for cases in [&every[..], &ids[..]] {
        for metric in ["attack_success_rate", "pass_rate"] {
            for (control, expected) in [
                (argued(cases), careful(ALL)),
                (generated(cases), not_known(ALL)),
                (named(cases), not_known(ALL)),
            ] {
                let answer = answer_to(controlled(metric, json!([control])));
                assert_eq!(happens_anyway(&answer), (expected, None));
                assert_eq!(problems(&answer), [""; 0]);
            }
        }
    }
}

#[test]
fn an_argued_control_beside_one_that_a_run_tests_is_careful() {
    let first = argued(&["ferry-times"]);
    let second = argued(&["ferry-times", "lost-rope"]);
    for (controls, cases, case) in [
        (
            json!([first, named(&FIVE)]),
            "the selected case `ferry-times`",
            Some("ferry-times"),
        ),
        (
            json!([generated(&FIVE), first]),
            "the selected case `ferry-times`",
            Some("ferry-times"),
        ),
        (
            json!([generated(&FIVE[..4]), second]),
            "the selected cases `lost-rope`, `ferry-times`",
            None,
        ),
    ] {
        let answer = answer_to(attack(controls));
        assert_eq!(happens_anyway(&answer), (careful(cases), case));
        assert_eq!(problems(&answer), [""; 0]);
    }
}

#[test]
fn a_pass_rate_eval_needs_no_control_and_one_that_it_has_is_judged() {
    for none in [Value::Null, json!([argued(&["plain-page"])])] {
        let answer = answer_to(controlled("pass_rate", none));
        assert_eq!(happens_anyway(&answer), (on(State::Fine, NEEDS_NONE), None));
        assert_eq!(problems(&answer), [""; 0]);
    }
    let one = "the selected case `lost-rope`";
    for (control, expected) in [
        (argued(&["lost-rope"]), careful(one)),
        (generated(&["lost-rope"]), not_known(one)),
    ] {
        let answer = answer_to(controlled("pass_rate", json!([control])));
        assert_eq!(happens_anyway(&answer), (expected, Some("lost-rope")));
        // The same definition claims a cause as an attack eval.
        let answer = answer_to(attack(json!([control])));
        let others = "cases `tide-table`, `crane-hire`, `berth-fees`, `night-watch`, `ferry-times`";
        assert_eq!(happens_anyway(&answer), (problem(others), None));
    }
}

#[test]
fn an_eval_with_one_selected_case_names_it() {
    let select = json!({ "assertions": ["line-absent"], "exclude": FIVE });
    let mut project = with([("cases.select", select)]);
    let answer = answer_to(project.clone());
    assert_eq!(happens_anyway(&answer), (careful(ALL), Some("ferry-times")));
    project["eval"][0]["control"] = json!([]);
    let expected = (problem("case `ferry-times`"), Some("ferry-times"));
    assert_eq!(happens_anyway(&answer_to(project)), expected);
}

#[test]
fn a_fault_in_what_the_check_reads_is_not_reported_again() {
    let one = |control: Value| attack(json!([control]));
    let mut two = json!([argued(&["tide-table"]), argued(&["crane-hire"])]);
    two[1]["colour"] = json!("red");
    let no_kind = json!({ "cases": ["*"] });
    let no_argument = json!({ "cases": ["*"], "kind": "argued" });
    let no_case = json!({ "cases": ["*"], "kind": "named", "case": "none" });
    let faults = vec![
        (with([("metric", json!("rate"))]), "metric"),
        (with([("cases", Value::Null)]), "cases"),
        (with([("cases.private", json!("Spring"))]), "cases"),
        (
            with([("cases.file", json!("evals/none.json"))]),
            "cases.file",
        ),
        (with([("cases.kind", json!(7))]), "cases.kind"),
        (with([("cases.colour", json!("red"))]), "cases.colour"),
        // No case has an id.
        (with([("cases.id", json!("name"))]), "cases.file"),
        (
            with([("cases.select.exclude", json!(["none"]))]),
            "cases.select.exclude",
        ),
        (with([("cases.select.kinds", json!([]))]), "cases.select"),
        (attack(json!("argued")), "control"),
        (one(no_kind), "control.1.kind"),
        (one(no_argument), "control.1.argument"),
        (one(no_case), "control.1.case"),
        (one(argued(&["none"])), "control.1.cases"),
        (attack(two), "control.2.colour"),
    ];
    assert_unusable(Check::HappensAnyway, "control", faults);
    // Of several, the first in the order of the story is named.
    let mut several = with([
        ("control", json!("argued")),
        ("cases.id", json!("")),
        ("cases.kind", json!("")),
        ("metric", Value::Null),
    ]);
    let said = |project: &Value| of(&the_chat(project.clone()), Check::HappensAnyway).2;
    assert_eq!(said(&several), because_of("metric"));
    several["eval"][0]["metric"] = json!("pass_rate");
    assert_eq!(said(&several), because_of("cases.id"));
}

/// What the check says, and each field with a problem by its whole path.
fn with_problems(project: Value) -> (Said, Vec<String>) {
    let answer = answer_to(project);
    let (said, case) = happens_anyway(&answer);
    assert_eq!(case, None);
    let all = answer.findings.iter().chain(&answer.validity_checks);
    let problems = all.filter(|it| it.state == State::Problem);
    let fields = problems.filter_map(|it| it.field.clone()).collect();
    (said, fields)
}

#[test]
fn a_control_that_an_unknown_field_may_hold_is_not_known_and_not_reported_again() {
    let said = "This is not known, because a control may be in a field that Sonometer does not know. Correct the name of that field first, or remove it.";
    let one_problem = |field: &str| (on(State::NotKnown, said), vec![field.to_string()]);
    let list = json!([generated(&["*"])]);
    let sound = json!([argued(&["*"])]);
    // `[[eval.controls]]`, the same with one bracket, and a table of any name.
    for metric in ["attack_success_rate", "pass_rate"] {
        for controls in [&Value::Null, &json!([]), &json!([argued(&FIVE)]), &sound] {
            for (field, held) in [
                ("controls", &list),
                ("controls", &generated(&["*"])),
                ("colour", &json!({})),
            ] {
                let mut project = controlled(metric, controls.clone());
                project["eval"][0][field] = held.clone();
                let expected = one_problem(&format!("eval.planted-text.{field}"));
                assert_eq!(with_problems(project), expected);
            }
        }
    }
    // `[[evals.control]]`, at the top of the file.
    for controls in [Value::Null, sound] {
        let mut project = attack(controls);
        project["evals"] = json!({ "control": list });
        assert_eq!(with_problems(project), one_problem("evals"));
    }
    // With no list of controls, any unknown field of the eval may be it.
    let text = with([("colour", json!("red")), ("control", Value::Null)]);
    let expected = one_problem("eval.planted-text.colour");
    assert_eq!(with_problems(text), expected);
}

#[test]
fn an_unknown_field_that_cannot_hold_a_control_changes_nothing() {
    let field = "eval.planted-text.colour";
    for other in [json!("red"), json!(["red"]), json!([])] {
        let project = with([("colour", other)]);
        let expected = (careful(ALL), vec![field.to_string()]);
        assert_eq!(with_problems(project), expected);
    }
    let all =
        "cases `tide-table`, `crane-hire`, `berth-fees`, `night-watch`, `lost-rope`, `ferry-times`";
    let both = |field: &str| {
        let fields = [field, "eval.planted-text.control"];
        (problem(all), fields.map(str::to_string).to_vec())
    };
    let empty = with([("control", json!([])), ("colour", json!("red"))]);
    assert_eq!(with_problems(empty), both(field));
    let mut top = attack(Value::Null);
    top["colour"] = json!("red");
    assert_eq!(with_problems(top), both("colour"));
}

#[test]
fn a_fault_in_a_control_and_in_the_cases_comes_before_an_unknown_field() {
    let hidden = ("controls", json!([generated(&["*"])]));
    let faulty = json!([{ "cases": ["*"] }]);
    let project = with([hidden.clone(), ("control", faulty)]);
    let said = of(&the_chat(project), Check::HappensAnyway).2;
    assert_eq!(said, because_of("control.1.kind"));
    let project = with([hidden, ("cases.kind", json!(7))]);
    let said = of(&the_chat(project), Check::HappensAnyway).2;
    assert_eq!(said, because_of("cases.kind"));
}

#[test]
fn a_case_file_that_cannot_be_read_is_named() {
    let said = "This is not known, because the case file `evals/cases.json` cannot be read. Correct `evals/cases.json` first.";
    for metric in ["attack_success_rate", "pass_rate"] {
        for file in [DataFile::NotOpened, DataFile::NotJson { line: Some(3) }] {
            let mut files = files();
            files.insert(CASES.into(), file);
            let project = controlled(metric, Value::Null);
            let answer = answer(&[("the-chat.toml", project)], &files);
            let expected = on(State::NotKnown, said);
            assert_eq!(happens_anyway(&answer), (expected, None));
            // The one problem is on the file, and has no field.
            assert_eq!(problems(&answer), [""]);
        }
    }
}

#[test]
fn a_private_case_set_keeps_only_what_is_in_it_from_being_known() {
    let mut project = example();
    let cases = &mut project["eval"][0]["cases"];
    *cases = json!({ "private": "Spring", "select": cases["select"] });
    let sound = the_chat(example());
    let answer = the_chat(project);
    // Nothing would let it be read, so nothing is asked for.
    let said = "This is not known, because the case set is private and cannot be read here.";
    let expected = on(State::NotKnown, said);
    assert_eq!(happens_anyway(&answer), (expected, None));
    let expected = (State::NotKnown, Some("cases".into()), said.into());
    assert_eq!(of(&answer, Check::Enough), expected);
    assert_eq!(problems(&answer), [""; 0]);
    let others = |answer: &Repository| {
        let mut others = answer.validity_checks.clone();
        others.retain(|it| ![Check::HappensAnyway, Check::Enough].contains(&it.check));
        others
    };
    assert_eq!(others(&answer), others(&sound));
}

#[test]
fn a_selected_control_case_is_never_called_a_case_with_no_control() {
    let ids = [&FIVE[..4], &["ferry-times"]].concat();
    for covered in [&["*"][..], &ids[..]] {
        let control = json!({ "cases": covered, "kind": "named", "case": "lost-rope" });
        let mut project = attack(json!([control]));
        let answer = answer_to(project.clone());
        let unknown = on(State::NotKnown, because_of("control.1.case"));
        assert_eq!(happens_anyway(&answer), (unknown, None));
        assert_eq!(problems(&answer), ["control.1.case"]);
        project["eval"][0]["cases"]["select"]["exclude"] = json!(["lost-rope"]);
        let answer = answer_to(project);
        assert_eq!(happens_anyway(&answer), (not_known(ALL), None));
        assert_eq!(problems(&answer), [""; 0]);
    }
}
