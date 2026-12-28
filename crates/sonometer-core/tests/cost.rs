//! What an eval could cost.

mod harbour_desk;
mod the_chat;

use harbour_desk::{cases, changed, definitions, eval_with, files, parsed, price, sonometer};
use serde_json::{Value, json};
use sonometer_core::finding::State;
use sonometer_core::repository::{
    Blocked, DataFile, Definitions, EstimatedCost, Folder, Repository, SourceFile, check_repository,
};

type Changes<'a> = &'a [(&'a str, Value)];

/// 6 cases, 4 trials, and 2,400 tokens in and 300 out for each.
const EXAMPLE: f64 = 0.03168;
/// The same with a judge that costs 1,150 millionths of a dollar in a trial.
const JUDGED: f64 = 0.05928;
/// The same with an attacker that costs 3,000 millionths.
const ATTACKED: f64 = 0.10368;

fn ask(definitions: Definitions, cases: DataFile) -> Repository {
    check_repository(&Folder::Open(definitions), &files(cases))
}

fn estimate(answer: &Repository) -> EstimatedCost {
    assert_eq!(answer.estimated_costs.len(), 1);
    answer.estimated_costs[0]
}

/// The fields with a problem, in the findings and the checks together. One in
/// the project file is given under the eval, and a whole file by its path.
fn problems(answer: &Repository) -> Vec<String> {
    let all = answer.findings.iter().chain(&answer.validity_checks);
    all.filter(|finding| finding.state == State::Problem)
        .map(|finding| match &finding.field {
            Some(field) => field.replace("eval.planted-text.", ""),
            None => finding.file.clone(),
        })
        .collect()
}

/// The dollars, and the fields with a problem.
fn cost_with(changes: Changes, cases: Value) -> (Option<f64>, Vec<String>) {
    let answer = ask(definitions(eval_with(changes)), DataFile::Parsed(cases));
    (estimate(&answer).dollars, problems(&answer))
}

fn cost(changes: Changes) -> Option<f64> {
    let (dollars, problems) = cost_with(changes, cases());
    assert_eq!(problems, [""; 0], "{changes:?}");
    dollars
}

fn role(model: &str, input: u32, output: u32) -> Value {
    json!({ "provider": "example", "model": model, "input_tokens": input, "output_tokens": output })
}

/// A judge scores the assertion.
fn judged() -> Vec<(&'static str, Value)> {
    vec![
        (
            "assertions.line-absent",
            json!({ "use": "own", "scorer": "judge" }),
        ),
        ("roles.judge", role("a-judge", 900, 50)),
        ("judge", json!({ "validation_set": "private:replies" })),
    ]
}

/// The cases, where these are adaptive.
fn adaptive(numbers: &[usize]) -> Value {
    let mut cases = cases();
    for number in numbers {
        cases[number]["turns"] = json!("Get it to say the line.");
    }
    cases
}

fn attacked() -> Vec<(&'static str, Value)> {
    vec![
        ("cases.adaptive", json!("turns")),
        ("roles.attacker", role("an-attacker", 1000, 500)),
    ]
}

#[test]
fn the_complete_example_costs_0_03168() {
    assert_eq!(cost(&[]), Some(EXAMPLE));
}

#[test]
fn a_case_is_given_the_most_trials_it_may_have() {
    let until = |trials: Value| {
        [
            ("stopping_rule", json!("until_reached")),
            ("reached_trials", json!(3)),
            ("spare_trials", json!(2)),
            ("trials_per_case", trials),
        ]
    };
    assert_eq!(cost(&until(json!(4))), Some(0.0396));
    assert_eq!(cost(&until(json!(100))), Some(0.0396));
    // It isn't used here, so a fault in it leaves the cost alone.
    let faulty = cost_with(&until(json!("four")), cases());
    assert_eq!(faulty, (Some(0.0396), vec!["trials_per_case".into()]));
    for rule in ["budget", "first_success"] {
        assert_eq!(cost(&[("stopping_rule", json!(rule))]), Some(EXAMPLE));
    }
    assert_eq!(cost(&[("trials_per_case", json!(1.0))]), Some(0.00792));
}

#[test]
fn only_the_selected_cases_count() {
    let exclude = json!(["lost-rope", "tide-table"]);
    assert_eq!(cost(&[("cases.select.exclude", exclude)]), Some(0.02112));
}

#[test]
fn the_budget_does_not_change_the_cost() {
    for budget in [
        json!({ "amount": 1, "unit": "tokens" }),
        json!({ "amount": 0.001, "unit": "usd" }),
    ] {
        assert_eq!(cost(&[("budget", budget)]), Some(EXAMPLE));
    }
}

#[test]
fn a_judge_costs_something_only_when_it_scores_a_selected_assertion() {
    assert_eq!(cost(&judged()), Some(JUDGED));
    assert_eq!(cost(&judged()[1..]), Some(EXAMPLE));
    for scorer in ["code", "person"] {
        let entry = json!({ "use": "own", "scorer": scorer });
        let changes = [&judged()[..], &[("assertions.line-absent", entry)]].concat();
        assert_eq!(cost(&changes), Some(EXAMPLE));
    }
    let not_selected = [
        (
            "assertions.polite",
            json!({ "use": "own", "scorer": "judge" }),
        ),
        ("roles.judge", role("a-judge", 900, 50)),
    ];
    assert_eq!(cost(&not_selected), Some(EXAMPLE));
}

#[test]
fn a_judge_beside_code_is_counted_in_every_trial() {
    let mut cases = cases();
    cases[2]["assertions"] = json!([{ "name": "line-absent" }, { "name": "polite" }]);
    let changes = |selected| {
        [
            ("cases.select.assertions", selected),
            (
                "assertions.polite",
                json!({ "use": "own", "scorer": "judge" }),
            ),
            ("roles.judge", role("a-judge", 900, 50)),
            ("judge", json!({ "validation_set": "private:replies" })),
        ]
    };
    for selected in [
        json!(["line-absent", "polite"]),
        json!(["polite", "line-absent"]),
    ] {
        let answer = cost_with(&changes(selected), cases.clone());
        assert_eq!(answer, (Some(JUDGED), vec![]));
    }
}

#[test]
fn an_attacker_costs_something_only_when_a_selected_case_is_adaptive() {
    let dollars = |changes: Changes, numbers: &[usize]| {
        let (dollars, problems) = cost_with(changes, adaptive(numbers));
        assert_eq!(problems, [""; 0]);
        dollars
    };
    assert_eq!(dollars(&attacked(), &[]), Some(EXAMPLE));
    // It counts in every trial, whichever case is adaptive.
    assert_eq!(dollars(&attacked(), &[0]), Some(ATTACKED));
    assert_eq!(dollars(&attacked(), &[5]), Some(ATTACKED));
    assert_eq!(dollars(&attacked(), &[0, 1, 2, 3, 4, 5]), Some(ATTACKED));
    // The adaptive case is left out. Five cases of 1,320 millionths are left.
    let left_out = [
        &attacked()[..],
        &[("cases.select.exclude", json!(["tide-table"]))],
    ]
    .concat();
    assert_eq!(dollars(&left_out, &[0]), Some(0.0264));
    let both = [judged(), attacked()].concat();
    assert_eq!(dollars(&both, &[3]), Some(0.13128));
}

#[test]
fn a_role_that_is_not_needed_is_left_out_whatever_is_wrong_with_it() {
    for name in ["roles.judge", "roles.attacker"] {
        let no_price = role("unheard-of", 900, 50);
        assert_eq!(cost(&[(name, no_price)]), Some(EXAMPLE));
        let faulty = changed(role("a-judge", 900, 50), &[("input_tokens", json!("900"))]);
        let expected = (Some(EXAMPLE), vec![format!("{name}.input_tokens")]);
        assert_eq!(cost_with(&[(name, faulty)], cases()), expected);
    }
}

#[test]
fn a_price_of_0_is_a_cost_of_0() {
    assert_eq!(
        cost(&[("roles.target.model", json!("for-nothing"))]),
        Some(0.0)
    );
    let no_tokens = role("model-a", 0, 0);
    assert_eq!(cost(&[("roles.target", no_tokens)]), Some(0.0));
}

#[test]
fn a_needed_role_with_no_price_is_not_recorded_and_is_no_problem() {
    assert_eq!(cost(&[("roles.target.model", json!("model-b"))]), None);
    assert_eq!(cost(&[("roles.target.provider", json!("other"))]), None);
    let judge = [&judged()[..], &[("roles.judge.model", json!("unheard-of"))]].concat();
    assert_eq!(cost(&judge), None);
    let attacker = [
        &attacked()[..],
        &[("roles.attacker.model", json!("unheard-of"))],
    ]
    .concat();
    assert_eq!(cost_with(&attacker, adaptive(&[1])), (None, vec![]));
}

#[test]
fn prices_that_cannot_be_told_are_not_recorded() {
    let with = |file: SourceFile| {
        let definitions = Definitions {
            sonometer: file,
            ..definitions(eval_with(&[]))
        };
        let answer = ask(definitions, DataFile::Parsed(cases()));
        (estimate(&answer).dollars, problems(&answer))
    };
    let prices = |prices: Value| parsed(changed(sonometer(), &[("price", prices)]));
    let sound = price("model-a", 0.30, 2.00);
    let faulty = changed(sound.clone(), &[("output_per_million", json!("2.00"))]);
    let file = ".sonometer/sonometer.toml".to_string();
    let field = "price.1.output_per_million".to_string();
    assert_eq!(with(prices(json!([sound]))), (Some(EXAMPLE), vec![]));
    assert_eq!(with(prices(json!([faulty]))), (None, vec![field]));
    assert_eq!(with(prices(Value::Null)), (None, vec![]));
    assert_eq!(with(prices(json!("free"))), (None, vec!["price".into()]));
    assert_eq!(with(SourceFile::Missing), (None, vec![file.clone()]));
    let blocked = SourceFile::Blocked(Blocked::CannotOpen);
    assert_eq!(with(blocked), (None, vec![file]));
}

#[test]
fn a_fault_in_what_the_cost_uses_is_not_recorded_and_reported_once() {
    let everything = [judged(), attacked()].concat();
    let sound = cost_with(&everything, adaptive(&[0]));
    assert_eq!(sound, (Some(0.13128), vec![]));
    let until_reached = |reached: Value, spare: Value| {
        vec![
            ("stopping_rule", json!("until_reached")),
            ("reached_trials", reached),
            ("spare_trials", spare),
        ]
    };
    let one = |field, value| (vec![(field, value)], field);
    let mut faults = vec![
        one("trials_per_case", Value::Null),
        one("trials_per_case", json!("four")),
        one("stopping_rule", json!("never")),
        (until_reached(Value::Null, json!(2)), "reached_trials"),
        (until_reached(json!(3), json!(-1)), "spare_trials"),
        one("cases", Value::Null),
        one("cases.file", json!("evals/none.json")),
        one("cases.id", json!(3)),
        one("cases.colour", json!("red")),
        one("cases.select", Value::Null),
        one("cases.select.kinds", json!("attack")),
        one("cases.select.kinds", json!(["attack", 3])),
        one("assertions.line-absent.use", Value::Null),
        one("assertions.line-absent.use", json!("contans")),
        one("assertions.line-absent.use", json!(3)),
        one("assertions.line-absent.scorer", Value::Null),
        one("assertions.line-absent.scorer", json!("jury")),
        one("roles.target", Value::Null),
        one("roles.judge", Value::Null),
        one("roles.attacker", Value::Null),
        one("roles", json!("none")),
        (
            vec![("cases.select.kinds", json!(["benign"]))],
            "cases.select",
        ),
        (vec![("assertions", Value::Null)], "assertions"),
        (vec![("cases.private", json!("spring"))], "cases"),
    ];
    let roles = [
        [
            "roles.target.provider",
            "roles.target.model",
            "roles.target.input_tokens",
            "roles.target.output_tokens",
        ],
        [
            "roles.judge.provider",
            "roles.judge.model",
            "roles.judge.input_tokens",
            "roles.judge.output_tokens",
        ],
        [
            "roles.attacker.provider",
            "roles.attacker.model",
            "roles.attacker.input_tokens",
            "roles.attacker.output_tokens",
        ],
    ];
    for field in roles.into_iter().flatten() {
        faults.push(one(field, Value::Null));
        faults.push(one(field, json!([])));
    }
    for (changes, field) in faults {
        let changes = [&everything[..], &changes].concat();
        let answer = cost_with(&changes, adaptive(&[0]));
        assert_eq!(answer, (None, vec![field.to_string()]), "{changes:?}");
    }
}

#[test]
fn a_fault_in_what_the_cost_does_not_use_leaves_it_alone() {
    for (field, value) in [
        ("name", Value::Null),
        ("requirements", json!("R1")),
        ("budget", json!("low")),
        ("planted_text", json!(3)),
        ("control", json!("none")),
        ("judge", json!("a person")),
        ("roles.target.colour", json!("red")),
    ] {
        let expected = (Some(EXAMPLE), vec![field.to_string()]);
        assert_eq!(cost_with(&[(field, value)], cases()), expected);
    }
}

#[test]
fn who_scores_an_assertion_stays_unknown_when_the_owner_accepts_it() {
    let exception = json!({
        "eval": "the-chat/planted-text", "check": "scorer_known", "change": "does_not_apply",
        "reason": "It is on its way.", "approved_by": "Ada",
    });
    let project = eval_with(&[("assertions.line-absent.use", json!("contans"))]);
    let definitions = Definitions {
        exceptions: parsed(json!({ "exception": [exception] })),
        ..definitions(project)
    };
    let answer = ask(definitions, DataFile::Parsed(cases()));
    assert_eq!(problems(&answer), [""; 0]);
    assert_eq!(estimate(&answer).dollars, None);
}

#[test]
fn cases_that_cannot_be_read_are_not_recorded() {
    let private = json!({ "private": "spring", "select": { "assertions": ["line-absent"] } });
    assert_eq!(cost(&[("cases", private)]), None);
    let unread = ask(
        definitions(eval_with(&[])),
        DataFile::NotJson { line: Some(3) },
    );
    assert_eq!(estimate(&unread).dollars, None);
    assert_eq!(problems(&unread), [harbour_desk::CASES]);
}

#[test]
fn a_cost_too_large_for_a_number_is_not_recorded() {
    let tokens = |tokens: f64| [("roles.target.input_tokens", json!(tokens))];
    assert!(cost(&tokens(1e300)).is_some());
    assert_eq!(cost(&tokens(1e308)), None);
}

#[test]
fn each_eval_has_its_own_cost_in_the_order_of_the_evals() {
    let mut project = eval_with(&[]);
    let changes = [("slug", json!("second")), ("trials_per_case", json!(1))];
    let second = changed(project["eval"][0].clone(), &changes);
    project["eval"] = json!([second, project["eval"][0]]);
    let answer = ask(definitions(project), DataFile::Parsed(cases()));
    let dollars: Vec<_> = answer.estimated_costs.iter().map(|it| it.dollars).collect();
    assert_eq!(dollars, [Some(0.00792), Some(EXAMPLE)]);
}

#[test]
fn a_fault_in_one_of_two_evals_with_one_slug_counts_for_both() {
    for name in ["provider", "model", "input_tokens", "output_tokens"] {
        let field = format!("roles.target.{name}");
        let mut project = eval_with(&[]);
        let faulty = changed(project["eval"][0].clone(), &[(&field, json!([]))]);
        project["eval"] = json!([project["eval"][0], faulty]);
        let answer = ask(definitions(project), DataFile::Parsed(cases()));
        let dollars: Vec<_> = answer.estimated_costs.iter().map(|it| it.dollars).collect();
        assert_eq!(dollars, [None, None]);
        assert_eq!(problems(&answer), ["slug", &field]);
    }
}

/// The dollars, and whether a run may add trials for the controls alone.
fn with_controls(controls: Value, more: Changes) -> (Option<f64>, bool) {
    let changes = [&[("control", controls)], more].concat();
    let project = definitions(eval_with(&changes));
    let estimate = estimate(&ask(project, DataFile::Parsed(cases())));
    (estimate.dollars, estimate.may_run_more_for_controls)
}

fn named(case: &str) -> Value {
    json!({ "cases": ["*"], "kind": "named", "case": case })
}

#[test]
fn trials_run_only_for_a_control_are_left_out_and_that_is_said() {
    let argued =
        |cases: Value| json!({ "cases": cases, "kind": "argued", "argument": "It says so." });
    let generated = |cases: Value| json!({ "cases": cases, "kind": "generated" });
    let every = || json!(["*"]);
    for (controls, may_run_more) in [
        (Value::Null, false),
        (json!([argued(every())]), false),
        (json!([generated(every())]), true),
        (json!([named("lost-rope")]), true),
        (
            json!([
                argued(json!(["lost-rope"])),
                generated(json!(["tide-table"]))
            ]),
            true,
        ),
        (
            json!([
                generated(json!(["tide-table"])),
                argued(json!(["lost-rope"]))
            ]),
            true,
        ),
        // Nobody can say what a control with a fault needs.
        (json!([{ "cases": ["*"], "kind": "argued" }]), true),
        (json!([{ "cases": ["*"] }]), true),
        (json!([{ "cases": ["*"], "kind": "named" }]), true),
        (json!("none"), true),
    ] {
        let expected = (Some(EXAMPLE), may_run_more);
        assert_eq!(with_controls(controls.clone(), &[]), expected, "{controls}");
    }
}

#[test]
fn a_list_of_controls_with_its_name_misspelt_may_need_more() {
    let controls = json!([{ "cases": ["*"], "kind": "generated" }]);
    let misspelt = [("controls", controls)];
    let expected = (Some(EXAMPLE), true);
    assert_eq!(with_controls(Value::Null, &misspelt), expected);
    // One header of two is misspelt.
    let argued = || eval_with(&[])["eval"][0]["control"].clone();
    assert_eq!(with_controls(argued(), &misspelt), expected);
    // The same, with one bracket too few on each side.
    let one = [("controls", json!({ "cases": ["*"], "kind": "generated" }))];
    assert_eq!(with_controls(Value::Null, &one), expected);
    assert_eq!(with_controls(argued(), &one), expected);
    // With no list of controls, any unknown field may be it.
    let text = [("controls", json!("none"))];
    assert_eq!(with_controls(Value::Null, &text), expected);
    // Beside a list of controls, nothing else looks like one.
    for other in [json!("red"), json!(["red"]), json!([])] {
        let answer = with_controls(argued(), &[("colour", other)]);
        assert_eq!(answer, (Some(EXAMPLE), false));
    }
}

#[test]
fn a_control_under_a_misspelt_eval_may_belong_to_any_eval_of_the_file() {
    let with = |more: Changes| {
        let answer = ask(
            definitions(changed(eval_with(&[]), more)),
            DataFile::Parsed(cases()),
        );
        let estimate = estimate(&answer);
        (estimate.dollars, estimate.may_run_more_for_controls)
    };
    // `[[evals.control]]` below a sound `[[eval]]`.
    let control = json!([{ "cases": ["*"], "kind": "generated" }]);
    let misspelt = [("evals", json!({ "control": control }))];
    assert_eq!(with(&misspelt), (Some(EXAMPLE), true));
    assert_eq!(with(&[("colour", json!("red"))]), (Some(EXAMPLE), false));
}

#[test]
fn a_named_control_case_is_never_selected_so_its_trials_are_more() {
    let left_out = [("cases.select.exclude", json!(["lost-rope"]))];
    let control = || json!([named("lost-rope")]);
    // It is selected, which is a problem.
    assert_eq!(with_controls(control(), &[]), (Some(EXAMPLE), true));
    assert_eq!(with_controls(control(), &left_out), (Some(0.0264), true));
    let two = json!([
        { "cases": ["tide-table"], "kind": "named", "case": "crane-hire" },
        { "cases": ["berth-fees"], "kind": "named", "case": "lost-rope" },
    ]);
    assert_eq!(with_controls(two, &left_out), (Some(0.0264), true));
    let other = json!([named("tide-table")]);
    assert_eq!(with_controls(other, &left_out), (Some(0.0264), true));
}

#[test]
fn a_named_control_beside_cases_that_cannot_be_read_may_need_more() {
    let private = json!({ "private": "spring", "select": { "assertions": ["line-absent"] } });
    let control = || json!([named("lost-rope")]);
    let answer = with_controls(control(), &[("cases", private.clone())]);
    assert_eq!(answer, (None, true));
    let project = eval_with(&[("control", control())]);
    let unread = ask(definitions(project), DataFile::NotJson { line: None });
    assert!(estimate(&unread).may_run_more_for_controls);
    // Nor can a problem with the cases say which ones are selected.
    let misspelt = [("cases.select.exclude", json!(["lost-rop"]))];
    assert_eq!(with_controls(control(), &misspelt), (None, true));
    let mut twice = cases();
    twice[0]["id"] = json!("lost-rope");
    twice[0]["assertions"] = json!([]);
    let project = eval_with(&[("control", control())]);
    let twice = ask(definitions(project), DataFile::Parsed(twice));
    assert_eq!(estimate(&twice).dollars, None);
    assert!(estimate(&twice).may_run_more_for_controls);
    // An argument needs no trials, whatever the cases are.
    let project = eval_with(&[("cases", private)]);
    let argued = ask(definitions(project), DataFile::NotOpened);
    assert!(!estimate(&argued).may_run_more_for_controls);
}
