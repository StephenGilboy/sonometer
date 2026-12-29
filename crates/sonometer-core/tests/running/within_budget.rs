//! No run spends more than its budget, whatever the script and the rule.

use super::desk::{
    Sure, asking, dollars, priced, spent, start, start_as, started, tokens, wanted, whole,
};
use super::harbour_desk::cases;
use serde_json::{Value, json};
use sonometer_core::records::{Recorded, Why};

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
