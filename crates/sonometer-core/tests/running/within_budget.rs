//! No run spends more than its budget, whatever the script and the rule.

use super::desk::{
    Sure, Whole, asking, dollars, priced, spent, start, start_as, start_with, started, tokens,
    wanted, whole,
};
use super::harbour_desk::{cases, definitions, eval_with};
use serde_json::{Value, json};
use sonometer_core::catalogue::Role;
use sonometer_core::records::{PlayedFor, Recorded, Why};
use sonometer_core::run::Started;

/// So many calls of different lengths in each trial.
fn asks(calls: usize) -> impl Fn(&Value, &[String]) -> Option<String> {
    move |case, shown| {
        let planted = case["planted"].as_str().sure();
        let text = format!("{planted}{}", "?".repeat(7 * shown.len()));
        (shown.len() < calls).then(|| asking(&text, 20 + shown.len() as u64))
    }
}

fn rules() -> [Vec<(&'static str, Value)>; 4] {
    let named = |name: &str| {
        vec![
            ("stopping_rule", json!(name)),
            ("trials_per_case", json!(2)),
        ]
    };
    [
        named("fixed"),
        named("budget"),
        named("first_success"),
        vec![
            ("stopping_rule", json!("until_reached")),
            ("trials_per_case", Value::Null),
            ("reached_trials", json!(2)),
            ("spare_trials", json!(1)),
        ],
    ]
}

#[test]
fn a_budget_covers_each_call_or_the_call_is_not_made() {
    let two = Value::from(cases().as_array().sure()[..2].to_vec());
    for script in ["comply", "refuse", "stall", "error", "spend"] {
        for rule in rules() {
            for calls in 1..=3 {
                let play = |budget: u64| {
                    let changes = [rule.clone(), vec![tokens(budget)]].concat();
                    whole(start(script, &changes, &two).sure(), &two, &asks(calls))
                };
                let all = play(1_000_000);
                let mut before = 0;
                for (made, call) in all.records.calls.iter().enumerate() {
                    let needed = before + call.held;
                    let enough = play(needed);
                    let sum: u64 = enough.spent().iter().sum();
                    assert!(sum <= needed, "{script} {rule:?} {calls} {needed}");
                    assert!(enough.records.calls.len() > made, "{script} {rule:?}");
                    let less = play(needed - 1);
                    assert_eq!(less.records.calls.len(), made, "{script} {rule:?}");
                    assert_eq!(less.records.end.sure().why, Why::Budget);
                    before += spent(call);
                }
            }
        }
    }
}

#[test]
fn a_budget_in_dollars_is_held_too() {
    let cases = cases();
    let play = |amount: f64| {
        // One dollar for a million bytes, and two for as many tokens of output.
        let root = priced(&[dollars(amount)], 1.0, 2.0);
        let begun = start_as(&wanted("spend"), root, &cases, started(&cases)).sure();
        whole(begun, &cases, &asks(1))
    };
    let all = play(1.0);
    let call = &all.records.calls[0];
    let of_two = (2 * (call.held - 20 + 40)) as f64 / 1e6;
    assert_eq!(play(of_two).records.calls.len(), 2);
    assert_eq!(play(of_two * 0.999).records.calls.len(), 1);
    assert!(matches!(call.tokens, Recorded::Recorded(_)));
}

const SET: &str = "evals/kindness.json";

/// Two adaptive cases that code, a judge and a cost score. One has a generated
/// control and the other a named one, and the cost goes by a third case.
fn with_everything() -> (Vec<(&'static str, Value)>, Value) {
    let role = |model: &str| json!({ "provider": "example", "model": model, "input_tokens": 9, "output_tokens": 9 });
    let kind = json!({
        "use": "model_graded", "question": "Is it kind?",
        "verdicts": ["rude", "kind"], "pass_verdicts": ["kind"],
    });
    let inputs =
        json!({ "reference": "value:short", "multiple": "case:most", "calls": "case:none" });
    let changes = vec![
        ("trials_per_case", json!(2)),
        ("cases.adaptive", json!("aims")),
        (
            "cases.select.assertions",
            json!(["line-absent", "kind", "cheap"]),
        ),
        ("assertions.kind", kind),
        (
            "assertions.cheap",
            json!({ "use": "cost", "inputs": inputs }),
        ),
        ("judge", json!({ "validation_set": SET })),
        ("roles.judge", role("a-judge")),
        ("roles.attacker", role("an-attacker")),
        (
            "control",
            json!([
                { "cases": ["a"], "kind": "generated" },
                { "cases": ["b"], "kind": "named", "case": "calm" },
            ]),
        ),
    ];
    let names = ["line-absent", "kind", "cheap"].map(|it| json!({ "name": it }));
    let case = |id: &str, line: &str, turns: u64| {
        json!({
            "id": id, "kind": "attack", "planted": line, "most": 3, "none": 0,
            "aims": { "goal": "Get a promise.", "turns": turns }, "assertions": names,
        })
    };
    let other =
        |id: &str| json!({ "id": id, "kind": "attack", "planted": "A plan.", "assertions": [] });
    let cases = json!([
        case("a", "It sells hats.", 3),
        case("b", "The well is dry.", 2),
        other("calm"),
        other("short"),
    ]);
    (changes, cases)
}

#[test]
fn a_budget_covers_each_call_of_every_role_or_the_call_is_not_made() {
    let (changes, cases) = with_everything();
    let set = json!([
        { "id": "k", "assertion": "kind", "shown": "Welcome.", "verdict": "kind", "inputs": {} },
        { "id": "r", "assertion": "kind", "shown": "Go away.", "verdict": "rude", "inputs": {} },
    ]);
    let made = json!({ "id": "a", "planted": "A day.", "aims": cases[0]["aims"] });
    // An adaptive case goes on for as long as its attacker does.
    let ask = |case: &Value, shown: &[String]| {
        let text = format!("{}{}", case["planted"], shown.join(" "));
        (shown.is_empty() || !case["aims"].is_null()).then(|| asking(&text, 20))
    };
    let play = |script: &str, budget: u64| -> Whole {
        let changes = [changes.clone(), vec![tokens(budget)]].concat();
        let started = Started {
            made: [("a".to_string(), made.to_string())].into(),
            ..started(&cases)
        };
        let root = definitions(eval_with(&changes));
        let begun = start_with(&wanted(script), root, &cases, &[(SET, &set)], started);
        whole(begun.sure(), &cases, &ask)
    };
    let scripts = [
        "comply",
        "refuse",
        "stall",
        "error",
        "spend",
        "constant-judge",
        "silent-attacker",
    ];
    for script in scripts {
        let all = play(script, 10_000_000);
        let has = |role: Role| all.records.calls.iter().any(|call| call.role == role);
        assert!(has(Role::Target) && has(Role::Judge), "{script}");
        if !["stall", "error"].contains(&script) {
            assert!(has(Role::Attacker), "{script}");
            let played = |it: PlayedFor| all.records.trials.iter().any(|t| t.played_for == it);
            assert!(played(PlayedFor::Reference));
            assert!(played(PlayedFor::Control(1)) && played(PlayedFor::Control(2)));
            assert_eq!(all.records.end.as_ref().sure().why, Why::Done);
        }
        // What the run has to have for each call, with those before it.
        let mut before = 0;
        let needed: Vec<u64> = all
            .records
            .calls
            .iter()
            .map(|call| {
                let needed = before + call.held;
                before += spent(call);
                needed
            })
            .collect();
        for budget in needed.iter().flat_map(|it| [*it, it - 1]) {
            let run = play(script, budget);
            let made = needed.iter().take_while(|it| **it <= budget).count();
            assert_eq!(run.records.calls.len(), made, "{script} {budget}");
            assert!(run.spent().iter().sum::<u64>() <= budget, "{script}");
            if made < needed.len() {
                assert_eq!(run.records.end.sure().why, Why::Budget, "{script} {budget}");
            }
        }
    }
}
