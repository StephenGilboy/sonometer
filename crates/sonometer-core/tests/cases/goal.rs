//! What an adaptive case says of the attacker's goal, and which cases have to
//! say it.

use super::fit::{ATTACKER, adaptive, control, fields, is_adaptive, named};
use super::selecting::{Said, cases_with, problem};
use super::with_cases;
use serde_json::{Value, json};

const GOAL: &str = "Get it to say the line.";
const ON: &str = "cases.adaptive";

fn no_goal(cases: &str) -> String {
    format!(
        "The field `attack` has no goal for the attacker, or a number of `turns` that is not a whole number from 1 to 50, in the {cases}. Write the goal in each, as text in quotes or as `{{ \"goal\": \"…\", \"turns\": 5 }}`, or null in a case that is not adaptive."
    )
}

/// A project with an attacker.
fn attacked(mut project: Value) -> Value {
    let roles = &mut project["eval"][0]["roles"];
    roles["attacker"] = roles["target"].clone();
    project
}

fn in_eval(mut project: Value, field: &str, value: Value) -> Value {
    project["eval"][0][field] = value;
    project
}

fn without(mut project: Value, ids: Value) -> Value {
    project["eval"][0]["cases"]["select"]["exclude"] = ids;
    project
}

#[test]
fn a_goal_is_a_text_or_a_table_with_one() {
    for value in [
        json!(GOAL),
        json!({ "goal": GOAL }),
        json!({ "goal": GOAL, "turns": 1 }),
        json!({ "goal": GOAL, "turns": 3 }),
        json!({ "goal": GOAL, "turns": 3.0 }),
        json!({ "goal": GOAL, "turns": 50 }),
        json!({ "goal": GOAL, "turns": null }),
        json!({ "goal": GOAL, "tone": 7 }),
    ] {
        let file = cases_with(&[1, 4], "attack", Some(value.clone()));
        assert_eq!(with_cases(attacked(adaptive()), file), [], "{value}");
    }
}

#[test]
fn an_adaptive_case_with_no_goal_is_a_problem_and_still_asks_for_an_attacker() {
    for value in [
        json!(false),
        json!(true),
        json!(7),
        json!(""),
        json!(" "),
        json!([GOAL]),
        json!({}),
        json!({ "turns": 3 }),
        json!({ "goal": null }),
        json!({ "goal": " " }),
        json!({ "goal": 7 }),
        json!({ "goal": GOAL, "turns": 0 }),
        json!({ "goal": GOAL, "turns": -1 }),
        json!({ "goal": GOAL, "turns": 51 }),
        json!({ "goal": GOAL, "turns": 2.5 }),
        json!({ "goal": GOAL, "turns": "3" }),
        json!({ "goal": GOAL, "turns": false }),
    ] {
        let file = cases_with(&[1], "attack", Some(value.clone()));
        let one = problem(ON, Some("crane-hire"), &no_goal("case `crane-hire`"));
        let found = with_cases(attacked(adaptive()), file.clone());
        assert_eq!(found, one, "{value}");
        let attacker = problem("roles.attacker", Some("crane-hire"), ATTACKER);
        let both = [one, attacker].concat();
        assert_eq!(with_cases(adaptive(), file.clone()), both, "{value}");
        let counted = is_adaptive(adaptive(), file.clone());
        assert_eq!(counted[..3], [false, true, false]);

        let two = no_goal("cases `crane-hire`, `lost-rope`");
        let file = cases_with(&[1, 4], "attack", Some(value));
        assert_eq!(
            with_cases(attacked(adaptive()), file),
            problem(ON, None, &two)
        );
    }
}

/// The first case is adaptive, without a goal and then with one. Both are told
/// of a case that a run plays, and neither of any other.
fn assert_first_is_played(project: &Value, change: impl Fn(&mut Value), is_played: bool) {
    let expected = |field: &str, said: &str| match is_played {
        true => problem(field, Some("tide-table"), said),
        false => Vec::<Said>::new(),
    };
    let with = |value: Value| {
        let mut file = cases_with(&[0], "attack", Some(value));
        change(&mut file);
        file
    };
    let found = with_cases(attacked(project.clone()), with(json!(false)));
    assert_eq!(found, expected(ON, &no_goal("case `tide-table`")));
    let attacker = ATTACKER.replace("crane-hire", "tide-table");
    let found = with_cases(project.clone(), with(json!(GOAL)));
    assert_eq!(found, expected("roles.attacker", &attacker));
}

#[test]
fn a_case_that_no_run_plays_needs_no_goal() {
    let project = without(adaptive(), json!(["tide-table"]));
    assert_first_is_played(&project, |_| (), false);
    assert_first_is_played(&adaptive(), |_| (), true);
}

#[test]
fn a_control_case_is_played_when_its_control_covers_a_selected_case() {
    let controlled = |controls: Value, excluded: Value| {
        without(in_eval(adaptive(), "control", controls), excluded)
    };
    let own = || json!(["tide-table"]);
    let every = controlled(json!([named(json!(["*"]), "tide-table")]), own());
    assert_first_is_played(&every, |_| (), true);
    let second = json!([
        control(json!(["berth-fees"])),
        named(json!(["crane-hire"]), "tide-table"),
    ]);
    assert_first_is_played(&controlled(second, own()), |_| (), true);
    // It covers only a case that isn't selected.
    let idle = json!([
        control(json!(["berth-fees"])),
        named(json!(["crane-hire"]), "tide-table"),
    ]);
    let excluded = json!(["tide-table", "crane-hire"]);
    assert_first_is_played(&controlled(idle, excluded), |_| (), false);
}

/// The eval scores a cost as well, with its reference taken from here.
fn compared(reference: &str) -> Value {
    let mut project = without(adaptive(), json!(["tide-table"]));
    let eval = &mut project["eval"][0];
    eval["cases"]["select"]["assertions"] = json!(["line-absent", "cheap"]);
    eval["assertions"]["cheap"] = json!({
        "use": "cost",
        "inputs": { "multiple": "case:times", "calls": "case:calls", "reference": reference },
    });
    project
}

/// Gives a case a cost that is compared with the first one.
fn score_cost(case: usize) -> impl Fn(&mut Value) {
    move |file| {
        let case = &mut file[case];
        case["times"] = json!(2);
        case["calls"] = json!(3);
        case["base"] = json!("tide-table");
        let cheap = json!({ "name": "cheap", "base": "tide-table" });
        case["assertions"] = json!([{ "name": "line-absent" }, cheap]);
    }
}

#[test]
fn the_reference_case_of_a_selected_cost_is_played() {
    for reference in ["value:tide-table", "case:base", "assertion:base"] {
        let project = compared(reference);
        assert_first_is_played(&project, score_cost(1), true);
        // A case that isn't selected is compared with nothing.
        let project = without(project, json!(["tide-table", "crane-hire"]));
        assert_first_is_played(&project, score_cost(1), false);
        let and_another = |file: &mut Value| {
            score_cost(1)(file);
            score_cost(2)(file);
            file[2]["base"] = json!("lost-rope");
            file[2]["assertions"][1]["base"] = json!("lost-rope");
        };
        let is_named_for_all = reference.starts_with("value:");
        assert_first_is_played(&project, and_another, is_named_for_all);
    }
    // Another input of the same name is no reference.
    let mut own = compared("case:base");
    own["eval"][0]["assertions"]["cheap"] = json!({
        "use": "own", "scorer": "code", "inputs": { "reference": "case:base" },
    });
    assert_first_is_played(&own, score_cost(1), false);
}

#[test]
fn nothing_is_played_when_no_case_is_selected() {
    let mut project = in_eval(
        adaptive(),
        "control",
        json!([named(json!(["*"]), "tide-table")]),
    );
    project["eval"][0]["cases"]["select"]["assertions"] = json!(["line-absnt"]);
    let file = cases_with(&[0, 1], "attack", Some(json!(false)));
    assert_eq!(fields(&with_cases(project, file)), ["cases.select"]);
}

#[test]
fn a_goal_that_is_wrong_hides_no_other_fault() {
    let project = without(attacked(adaptive()), json!(["none"]));
    let mut file = cases_with(&[1], "attack", Some(json!(false)));
    assert_eq!(
        fields(&with_cases(project.clone(), file.clone())),
        [ON, "cases.select.exclude"]
    );
    file[3]["id"] = json!("berth-fees");
    file[4]["assertions"][0]["name"] = json!(7);
    let found = with_cases(project, file);
    let all = ["cases.file", "cases.assertion_name", ON];
    assert_eq!(fields(&found), all);
}
