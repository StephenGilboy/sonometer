//! The tokens of each role and the actual cost.

use super::invented::Came::P;
use super::invented::*;
use serde_json::{Value, json};
use sonometer_core::catalogue::Role;
use sonometer_core::records::Recorded::{NotRecorded, Recorded};
use sonometer_core::records::*;
use sonometer_core::results::{Cost, RoleTokens};
use std::collections::BTreeMap;

pub fn price(model: &str, input: f64, output: f64) -> Value {
    json!({
        "provider": "example", "model": model,
        "input_per_million": input, "output_per_million": output,
        "read_on": "2026-12-26", "source": "https://example.com/prices",
    })
}

pub fn call(role: Role, within: Within, tokens: Option<(u64, u64, Option<u64>)>) -> Call {
    let model = match role {
        Role::Target => "model-a",
        Role::Attacker => "an-attacker",
        Role::Judge => "a-judge",
    };
    Call {
        within,
        role,
        model_asked: model.into(),
        model_answered: NotRecorded,
        request: "{}".into(),
        came_back: CameBack::Answered,
        reply: NotRecorded,
        tokens: match tokens {
            Some((input, output, cached)) => Recorded(Tokens {
                input,
                output,
                cached_input: cached.map_or(NotRecorded, Recorded),
            }),
            None => NotRecorded,
        },
        usage: NotRecorded,
        thinking_shown: NotRecorded,
        held: 5000,
        went_wrong: None,
    }
}

/// It may have used tokens all the same.
pub fn no_answer() -> Call {
    Call {
        came_back: CameBack::NoAnswer,
        ..call(Role::Target, turn(1), None)
    }
}

/// A run of two trials with these calls in the first, and one call of the target
/// in the second.
pub fn written(calls: Vec<Call>) -> Written {
    let model = |model: &str| Model {
        provider: "example".into(),
        model: model.into(),
    };
    let entry = RunEntry {
        id: "an-entry".into(),
        assertion: JUDGED.into(),
    };
    let mut run = plain(fixed(2), 1);
    run.validation = vec![entry];
    run.configuration.roles = BTreeMap::from([
        (Role::Target, model("model-a")),
        (Role::Judge, model("a-judge")),
    ]);
    let add = |it: Written, call| it.record(Record::Call(call));
    let written = calls.into_iter().fold(Written::new(&run), add);
    let last = call(Role::Target, turn(2), Some((900, 100, Some(0))));
    add(written.trials("a", &[P]), last).trials("a", &[P])
}

pub fn turn(trial: u64) -> Within {
    Within::Turn { trial, turn: 1 }
}

pub fn a_million_for_a_dollar() -> [Value; 2] {
    [price("model-a", 1.0, 1.0), price("a-judge", 2.0, 10.0)]
}

fn cost(dollars: Option<f64>, at_least: f64) -> Cost {
    Cost {
        dollars: dollars.map_or(NotRecorded, Recorded),
        at_least,
        cached_input_not_reported: 0,
    }
}

#[test]
fn every_call_counts_for_its_role() {
    let records = written(vec![
        call(
            Role::Judge,
            Within::Validation { entry: 1 },
            Some((300, 20, None)),
        ),
        call(Role::Target, turn(1), Some((500, 40, Some(200)))),
        call(Role::Target, turn(1), None),
        no_answer(),
        Call {
            came_back: CameBack::NotTaken,
            ..call(Role::Attacker, turn(1), None)
        },
    ]);
    let figures = of(&records.done());
    let sums = |input, output, cached_input| RoleTokens {
        input,
        output,
        cached_input,
        ..RoleTokens::default()
    };
    let expected = [
        (
            Role::Target,
            RoleTokens {
                calls_without_tokens: 2,
                ..sums(1400, 140, 200)
            },
        ),
        (Role::Attacker, sums(0, 0, 0)),
        (
            Role::Judge,
            RoleTokens {
                calls_without_cached_input: 1,
                ..sums(300, 20, 0)
            },
        ),
    ];
    assert_eq!(figures.tokens, BTreeMap::from(expected));
}

#[test]
fn the_cost_is_that_of_every_call_at_the_price_of_its_model() {
    let judge = call(
        Role::Judge,
        Within::Validation { entry: 1 },
        Some((300, 20, None)),
    );
    let prices = prices(&a_million_for_a_dollar());
    // 1,000 millionths for the target, 600 and 200 for the judge.
    let figures = of_priced(&written(vec![judge.clone()]).done(), &prices);
    assert_eq!(figures.cost, cost(Some(0.0018), 0.0018));
    assert!(!figures.a_call_may_be_missing);

    // Another model answered. It has its own price, or none.
    let answered = |model: &str| Call {
        model_answered: Recorded(model.into()),
        ..judge.clone()
    };
    for (model, expected) in [
        ("a-judge", cost(Some(0.0018), 0.0018)),
        ("model-a", cost(Some(0.00132), 0.00132)),
        ("another", cost(None, 0.001)),
    ] {
        let figures = of_priced(&written(vec![answered(model)]).done(), &prices);
        assert_eq!(figures.cost, expected, "{model}");
    }
}

#[test]
fn a_call_that_cannot_be_priced_leaves_the_cost_not_recorded() {
    let mut rows = a_million_for_a_dollar().to_vec();
    rows.push(price("an-attacker", 1.0, 1.0));
    let prices = prices(&rows);
    for (unknown, expected) in [
        (call(Role::Target, turn(1), None), None),
        (no_answer(), None),
        // The run names no attacker, so nobody can tell its provider.
        (call(Role::Attacker, turn(1), Some((10, 10, None))), None),
        (
            Call {
                came_back: CameBack::NotTaken,
                ..call(Role::Attacker, turn(1), None)
            },
            Some(0.001),
        ),
    ] {
        let figures = of_priced(&written(vec![unknown]).done(), &prices);
        assert_eq!(figures.cost, cost(expected, 0.001));
    }
}

#[test]
fn a_run_that_was_cut_off_has_no_known_cost() {
    let prices = prices(&a_million_for_a_dollar());
    let figures = of_priced(&written(vec![]).cut_off(), &prices);
    assert_eq!(figures.cost, cost(None, 0.001));
    assert!(figures.a_call_may_be_missing);
}

#[test]
fn calls_that_do_not_say_what_was_cached_are_counted() {
    let mut target = price("model-a", 1.0, 1.0);
    target["cached_input_per_million"] = json!(0.1);
    let calls = vec![call(Role::Target, turn(1), Some((900, 100, None)))];
    let figures = of_priced(&written(calls).done(), &prices(&[target]));
    assert_eq!(figures.cost.cached_input_not_reported, 1);
    assert_eq!(figures.cost.dollars, Recorded(0.002));
}
