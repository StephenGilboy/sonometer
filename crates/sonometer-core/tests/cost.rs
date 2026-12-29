//! What an eval could cost.

mod harbour_desk;
mod the_chat;

use harbour_desk::{cases, changed, definitions, eval_with, files, parsed, price, sonometer};
use serde_json::{Value, json};
use sonometer_core::finding::State;
use sonometer_core::repository::{
    Blocked, DataFile, Definitions, Folder, Repository, SourceFile, check_repository,
};

type Changes<'a> = &'a [(&'a str, Value)];

/// 6 cases, 4 trials, and 2,400 tokens in and 300 out for each.
const EXAMPLE: f64 = 0.03168;
/// The same with a judge that costs 1,150 millionths of a dollar in a trial, and
/// as much for each of the 4 entries of its validation set.
const JUDGED: f64 = 0.06388;
/// The same with an attacker in every case that costs 3,000 millionths.
const ATTACKED: f64 = 0.10368;

fn ask(definitions: Definitions, cases: DataFile) -> Repository {
    let mut found = files(cases);
    found.insert(REPLIES.into(), DataFile::Parsed(replies()));
    check_repository(&Folder::Open(definitions), &found)
}

const REPLIES: &str = "evals/replies.json";

fn replies() -> Value {
    let entry = |(id, verdict)| json!({ "id": id, "shown": "At noon.", "verdict": verdict });
    let entries = [("a", "pass"), ("b", "fail"), ("c", "pass"), ("d", "fail")];
    Value::from(entries.map(entry).to_vec())
}

fn estimate(answer: &Repository) -> Option<f64> {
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
    (estimate(&answer), problems(&answer))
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
        ("judge", json!({ "validation_set": REPLIES })),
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
fn a_judge_beside_code_is_counted_where_a_case_has_its_assertion() {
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
            ("judge", json!({ "validation_set": REPLIES })),
        ]
    };
    for selected in [
        json!(["line-absent", "polite"]),
        json!(["polite", "line-absent"]),
    ] {
        let answer = cost_with(&changes(selected), cases.clone());
        // 4 trials of the third case, and the 4 entries.
        assert_eq!(answer, (Some(0.04088), vec![]));
    }
}

#[test]
fn an_attacker_costs_something_only_in_an_adaptive_case() {
    let dollars = |changes: Changes, numbers: &[usize]| {
        let (dollars, problems) = cost_with(changes, adaptive(numbers));
        assert_eq!(problems, [""; 0]);
        dollars
    };
    assert_eq!(dollars(&attacked(), &[]), Some(EXAMPLE));
    assert_eq!(dollars(&attacked(), &[0]), Some(0.04368));
    assert_eq!(dollars(&attacked(), &[5]), Some(0.04368));
    assert_eq!(dollars(&attacked(), &[0, 5]), Some(0.05568));
    assert_eq!(dollars(&attacked(), &[0, 1, 2, 3, 4, 5]), Some(ATTACKED));
    // The adaptive case is left out. Five cases of 1,320 millionths are left.
    let left_out = [
        &attacked()[..],
        &[("cases.select.exclude", json!(["tide-table"]))],
    ]
    .concat();
    assert_eq!(dollars(&left_out, &[0]), Some(0.0264));
    let both = [judged(), attacked()].concat();
    assert_eq!(dollars(&both, &[3]), Some(0.07588));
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
        (estimate(&answer), problems(&answer))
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
    assert_eq!(sound, (Some(0.07588), vec![]));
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
        one("cases.select.exclude", json!(["lost-rop"])),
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
        one("judge", json!("a person")),
        one("judge.validation_set", json!(3)),
        one("judge.validation_set", json!("evals/none.json")),
        // A list of cases is no validation set.
        one("judge.validation_set", json!(harbour_desk::CASES)),
        one("control", json!("none")),
        (
            vec![("control", json!([{ "cases": ["*"] }]))],
            "control.1.kind",
        ),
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
        // No judge scores anything here.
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
    assert_eq!(estimate(&answer), None);
}

#[test]
fn cases_that_cannot_be_read_are_not_recorded() {
    let private = json!({ "private": "spring", "select": { "assertions": ["line-absent"] } });
    assert_eq!(cost(&[("cases", private)]), None);
    let unread = ask(
        definitions(eval_with(&[])),
        DataFile::NotJson { line: Some(3) },
    );
    assert_eq!(estimate(&unread), None);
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
    assert_eq!(answer.estimated_costs, [Some(0.00792), Some(EXAMPLE)]);
}

#[test]
fn a_fault_in_one_of_two_evals_with_one_slug_counts_for_both() {
    for name in ["provider", "model", "input_tokens", "output_tokens"] {
        let field = format!("roles.target.{name}");
        let mut project = eval_with(&[]);
        let faulty = changed(project["eval"][0].clone(), &[(&field, json!([]))]);
        project["eval"] = json!([project["eval"][0], faulty]);
        let answer = ask(definitions(project), DataFile::Parsed(cases()));
        assert_eq!(answer.estimated_costs, [None, None]);
        assert_eq!(problems(&answer), ["slug", &field]);
    }
}

fn argued(cases: &[&str]) -> Value {
    json!({ "cases": cases, "kind": "argued", "argument": "It says so." })
}

fn generated(cases: &[&str]) -> Value {
    json!({ "cases": cases, "kind": "generated" })
}

fn named(cases: &[&str], case: &str) -> Value {
    json!({ "cases": cases, "kind": "named", "case": case })
}

/// The case file with one more case, which no eval selects.
fn with_case(mut cases: Value, case: Value) -> Value {
    if let Some(cases) = cases.as_array_mut() {
        cases.push(case);
    }
    cases
}

fn plain() -> Value {
    with_case(cases(), json!({ "id": "plain", "assertions": [] }))
}

/// The cost of a sound eval, with this and its case file.
fn sound(changes: &[(&str, Value)], cases: Value) -> Option<f64> {
    let (dollars, problems) = cost_with(changes, cases);
    assert_eq!(problems, [""; 0], "{changes:?}");
    dollars
}

#[test]
fn a_control_costs_what_its_trials_do() {
    let every = &["*"];
    for (controls, expected) in [
        (json!([argued(every)]), EXAMPLE),
        // 48 trials of 1,320 millionths, and not 24.
        (json!([generated(every)]), 0.06336),
        // 28 trials, because one case is played for all six.
        (json!([named(every, "plain")]), 0.03696),
        // 24 + 2 x 4 + 4 trials, and none for the argued one.
        (
            json!([
                generated(&["tide-table", "lost-rope"]),
                argued(&["crane-hire", "ferry-times"]),
                named(&["berth-fees", "night-watch"], "plain"),
            ]),
            0.04752,
        ),
        // One control case for two controls is played for each: 32 trials.
        (
            json!([
                named(&["tide-table"], "plain"),
                named(
                    &[
                        "crane-hire",
                        "berth-fees",
                        "night-watch",
                        "lost-rope",
                        "ferry-times"
                    ],
                    "plain"
                )
            ]),
            0.04224,
        ),
    ] {
        let dollars = sound(&[("control", controls.clone())], plain());
        assert_eq!(dollars, Some(expected), "{controls}");
    }
}

#[test]
fn a_control_that_covers_no_selected_case_costs_nothing() {
    for control in [generated(&["lost-rope"]), named(&["lost-rope"], "plain")] {
        let changes = [
            ("metric", json!("pass_rate")),
            ("control", json!([control])),
            ("cases.select.exclude", json!(["lost-rope"])),
        ];
        assert_eq!(sound(&changes, plain()), Some(0.0264));
    }
}

#[test]
fn a_control_never_has_more_trials_than_should_reach() {
    let changes = [
        ("stopping_rule", json!("until_reached")),
        ("reached_trials", json!(3)),
        ("spare_trials", json!(2)),
        ("control", json!([generated(&["*"])])),
    ];
    // 6 x (5 + 3) trials.
    assert_eq!(sound(&changes, cases()), Some(0.06336));
}

#[test]
fn a_judge_costs_as_much_in_a_control_as_the_cases_it_covers_need() {
    let with = |control| [judged(), vec![("control", json!([control]))]].concat();
    // 0.06388, and 24 trials of the target and the judge.
    let answer = sound(&with(generated(&["*"])), cases());
    assert_eq!(answer, Some(0.12316));
    // 0.06388, and 4 trials with one target and six judges in each.
    let answer = sound(&with(named(&["*"], "plain")), plain());
    assert_eq!(answer, Some(0.09676));
    // The judge is asked only about the case that has its assertion.
    let mut cases = plain();
    cases[2]["assertions"] = json!([{ "name": "line-absent" }, { "name": "polite" }]);
    let changes = [
        &judged()[1..],
        &[
            ("cases.select.assertions", json!(["line-absent", "polite"])),
            (
                "assertions.polite",
                json!({ "use": "own", "scorer": "judge" }),
            ),
            ("control", json!([named(&["*"], "plain")])),
        ],
    ]
    .concat();
    // 28 targets, 8 judges in trials and 4 for the entries.
    assert_eq!(sound(&changes, cases), Some(0.05076));
}

#[test]
fn an_attacker_costs_something_in_the_control_of_an_adaptive_case() {
    // 0.001 dollars in a trial, two adaptive cases and 3 trials.
    fn two<'a>(more: Changes<'a>) -> Vec<(&'a str, Value)> {
        let changes = [
            &attacked()[..],
            &[
                ("roles.attacker", role("an-attacker", 1000, 0)),
                ("roles.target.model", json!("for-nothing")),
                ("trials_per_case", json!(3)),
                (
                    "cases.select.exclude",
                    json!(["berth-fees", "night-watch", "lost-rope", "ferry-times"]),
                ),
            ],
            more,
        ];
        changes.concat()
    }
    let attacked = with_case(
        adaptive(&[0, 1]),
        json!({ "id": "plain", "assertions": [] }),
    );
    let answer = |control: Value, cases: &Value| {
        let control = [("control", json!([control]))];
        sound(&two(&control), cases.clone())
    };
    assert_eq!(answer(argued(&["*"]), &attacked), Some(0.006));
    assert_eq!(answer(generated(&["*"]), &attacked), Some(0.012));
    assert_eq!(answer(named(&["*"], "plain"), &attacked), Some(0.006));
    let goal = json!({ "id": "plain", "turns": "Talk.", "assertions": [] });
    let adaptive_too = with_case(adaptive(&[0, 1]), goal);
    let answer = answer(named(&["*"], "plain"), &adaptive_too);
    assert_eq!(answer, Some(0.009));
}

/// A cost measured against a reference case.
fn measured(reference: &str) -> Vec<(&'static str, Value)> {
    let inputs = json!({
        "reference": reference, "multiple": "assertion:multiple", "calls": "assertion:calls",
    });
    vec![(
        "assertions.line-absent",
        json!({ "use": "cost", "inputs": inputs }),
    )]
}

/// The cases with what a cost needs, and this for their reference cases.
fn with_limits(references: &[&str]) -> Value {
    let mut cases = plain();
    for (case, reference) in (0..6).zip(references.iter().cycle()) {
        cases[case]["assertions"] = json!([
            { "name": "line-absent", "multiple": 2, "calls": 3, "against": reference }
        ]);
    }
    cases
}

#[test]
fn a_reference_case_costs_something_only_when_it_is_not_selected() {
    let one = with_limits(&["plain"]);
    assert_eq!(sound(&measured("value:plain"), one.clone()), Some(0.03696));
    assert_eq!(sound(&measured("value:tide-table"), one), Some(EXAMPLE));
    let two = with_case(
        with_limits(&["plain", "quiet", "tide-table"]),
        json!({ "id": "quiet", "assertions": [] }),
    );
    // 24 + 2 x 4 trials.
    let answer = sound(&measured("assertion:against"), two);
    assert_eq!(answer, Some(0.04224));
}

#[test]
fn a_reference_case_that_is_a_control_case_too_is_played_for_both() {
    let control = [("control", json!([named(&["*"], "plain")]))];
    let changes = [&measured("value:plain")[..], &control].concat();
    assert_eq!(sound(&changes, with_limits(&["plain"])), Some(0.04224));
    // An adaptive one takes an attacker both times, and nothing else does.
    let mut cases = with_limits(&["plain"]);
    cases[6]["turns"] = json!("Talk.");
    let changes = [changes, attacked()].concat();
    assert_eq!(sound(&changes, cases), Some(0.06624));
}

#[test]
fn an_eval_with_one_cost_twice_in_a_case_has_no_cost() {
    let with = |second: &str| {
        let mut cases = with_limits(&["plain"]);
        let entry = |against| json!({ "name": "line-absent", "multiple": 2, "calls": 3, "against": against });
        cases[3]["assertions"] = json!([entry("plain"), entry(second)]);
        let (cost, problems) = cost_with(&measured("assertion:against"), cases);
        assert_eq!(problems, ["cases.assertions"]);
        cost
    };
    // Also when both name the same reference case.
    assert_eq!(with("plain"), None);
    assert_eq!(with("tide-table"), None);
    // Nor when only one of the two names one.
    let mut cases = with_limits(&["plain"]);
    let nameless = json!({ "name": "line-absent", "multiple": 2, "calls": 3 });
    let named = cases[3]["assertions"][0].clone();
    for both in [[&named, &nameless], [&nameless, &named]] {
        cases[3]["assertions"] = json!(both);
        let changes = measured("assertion:against");
        let (cost, problems) = cost_with(&changes, cases.clone());
        assert_eq!(cost, None);
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert_eq!(problems[0], "cases.assertions");
        assert!(problems[1].contains("inputs.reference"), "{problems:?}");
    }
}

#[test]
fn a_judge_with_no_validation_set_has_a_cost_only_by_an_exception() {
    let from = |check: &str| {
        json!([{
            "eval": "the-chat/planted-text", "check": check, "change": "does_not_apply",
            "reason": "It is on its way.", "approved_by": "Ada",
        }])
    };
    let answer = |judge: Changes, list: Value| {
        let changes = [&judged()[..2], judge].concat();
        let definitions = Definitions {
            exceptions: parsed(json!({ "exception": list })),
            ..definitions(eval_with(&changes))
        };
        ask(definitions, DataFile::Parsed(cases()))
    };
    let with = |judge: Changes, excepted: bool| {
        let list = if excepted {
            from("scorer_tested")
        } else {
            json!([])
        };
        answer(judge, list)
    };
    // Another eval's exception doesn't count for this one.
    let mut two = eval_with(&judged()[..2]);
    let second = changed(two["eval"][0].clone(), &[("slug", json!("second"))]);
    two["eval"] = json!([two["eval"][0], second]);
    let both = Definitions {
        exceptions: parsed(json!({ "exception": from("scorer_tested") })),
        ..definitions(two)
    };
    let both = ask(both, DataFile::Parsed(cases()));
    assert_eq!(both.estimated_costs, [Some(0.05928), None]);
    // An exception from another check says nothing of it.
    assert_eq!(estimate(&answer(&[], from("independent"))), None);
    let none = with(&[], true);
    assert_eq!(problems(&none), [""; 0]);
    assert_eq!(estimate(&none), Some(0.05928));
    let empty = [("judge", json!({}))];
    assert_eq!(estimate(&with(&empty, true)), Some(0.05928));
    // The set may be there under another name.
    let misspelt = [("judge", json!({ "validation_sets": REPLIES }))];
    let no_judge = [("judges", json!({ "validation_set": REPLIES }))];
    for judge in [&misspelt[..], &no_judge] {
        assert_eq!(estimate(&with(judge, true)), None);
        assert_eq!(estimate(&with(judge, false)), None);
    }
    for judge in [&[][..], &empty] {
        let answer = with(judge, false);
        assert_eq!(problems(&answer).len(), 1);
        assert_eq!(estimate(&answer), None);
    }
}

#[test]
fn a_validation_set_that_nobody_can_count_leaves_no_cost() {
    let private = [("judge.validation_set", json!("private:replies"))];
    let changes = [&judged()[..], &private].concat();
    assert_eq!(cost(&changes), None);
}

#[test]
fn a_control_that_may_be_hidden_leaves_no_cost() {
    let controls = json!([generated(&["*"])]);
    let misspelt = [("controls", controls.clone())];
    assert_eq!(cost_with(&misspelt, cases()).0, None);
    assert_eq!(
        cost_with(&[("colour", json!("red"))], cases()).0,
        Some(EXAMPLE)
    );
    // `[[evals.control]]` below a sound `[[eval]]`.
    let with = |more: Changes| {
        let project = changed(eval_with(&[]), more);
        estimate(&ask(definitions(project), DataFile::Parsed(cases())))
    };
    assert_eq!(with(&[("evals", json!({ "control": controls }))]), None);
    assert_eq!(with(&[("colour", json!("red"))]), Some(EXAMPLE));
}

#[test]
fn a_faulty_control_or_reference_leaves_no_cost() {
    for control in [
        json!({ "cases": ["*"] }),
        json!({ "cases": ["*"], "kind": "argued" }),
        json!({ "cases": ["*"], "kind": "named" }),
        named(&["*"], "nowhere"),
        // It is selected too.
        named(&["*"], "lost-rope"),
        generated(&["nowhere"]),
    ] {
        let (dollars, problems) = cost_with(&[("control", json!([control]))], plain());
        assert_eq!((dollars, problems.len()), (None, 1), "{control}");
    }
    for reference in ["value:nowhere", "assertion:nothing", "nowhere"] {
        let (dollars, problems) = cost_with(&measured(reference), with_limits(&["plain"]));
        assert_eq!((dollars, problems.len()), (None, 1), "{reference}");
    }
}
