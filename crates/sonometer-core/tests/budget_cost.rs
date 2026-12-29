//! What a run did cost, from the tokens it recorded and the prices.

use serde_json::{Value, json};
use sonometer_core::budget::{ActualCost, Spent, Tokens, Used, actual_cost};
use sonometer_core::repository::{Definitions, Folder, Prices, SourceFile, check_repository};
use std::collections::BTreeMap;

/// The prices of a `sonometer.toml`, as the check reads them.
fn prices(rows: &[Value]) -> Prices {
    let Value::Object(sonometer) = json!({ "price": rows }) else {
        unreachable!("it is a table")
    };
    let root = Folder::Open(Definitions {
        sonometer: SourceFile::Parsed(sonometer),
        requirements: SourceFile::Missing,
        projects: Folder::Missing,
        exceptions: SourceFile::Missing,
    });
    check_repository(&root, &BTreeMap::new()).prices
}

fn price(model: &str, input: f64, output: f64) -> Value {
    json!({
        "provider": "example", "model": model,
        "input_per_million": input, "output_per_million": output,
        "read_on": "2026-12-26", "source": "https://example.com/prices",
    })
}

fn with_cached(mut row: Value, dollars: Value) -> Value {
    row["cached_input_per_million"] = dollars;
    row
}

fn call(model: &str, spent: Spent) -> Used<'_> {
    Used {
        provider: "example",
        model,
        spent,
    }
}

fn reported(input: u64, output: u64, cached_input: Option<u64>) -> Spent {
    Spent::Reported(Tokens {
        input,
        output,
        cached_input,
    })
}

fn known(dollars: f64) -> ActualCost {
    ActualCost {
        dollars: Some(dollars),
        at_least: dollars,
        cached_input_not_reported: 0,
    }
}

fn not_recorded(at_least: f64) -> ActualCost {
    ActualCost {
        dollars: None,
        at_least,
        cached_input_not_reported: 0,
    }
}

#[test]
fn a_run_costs_its_recorded_tokens_at_the_prices_of_their_models() {
    let prices = prices(&[price("model-a", 0.3, 2.0), price("a-judge", 1.0, 5.0)]);
    let trial = call("model-a", reported(2400, 300, None));
    // The complete example, with as many tokens as it estimates.
    assert_eq!(actual_cost(&[trial; 24], &prices), known(0.03168));
    // 1,320 and 1,150 millionths.
    let judged = call("a-judge", reported(1000, 30, None));
    assert_eq!(actual_cost(&[trial, judged], &prices), known(0.00247));
    assert_eq!(actual_cost(&[], &prices), known(0.0));
    // Its last digit would be another if it were divided in floating point.
    let large = call("model-a", reported(1_000_000_002, 0, None));
    assert_eq!(actual_cost(&[large], &prices), known(300.000_000_6));
}

#[test]
fn a_call_with_no_recorded_tokens_or_no_price_makes_the_cost_not_recorded() {
    let faulty = with_cached(price("a-faulty-one", 1.0, 1.0), json!(-1));
    let prices = prices(&[price("model-a", 1.0, 1.0), faulty]);
    let trial = call("model-a", reported(900, 100, None));
    let not_told = call("model-a", Spent::Bound(5000));
    for unknown in [
        not_told,
        call("no-price", reported(1, 1, None)),
        call("a-faulty-one", reported(1, 1, None)),
        Used {
            provider: "other",
            ..trial
        },
    ] {
        for calls in [[trial, unknown, trial], [unknown, trial, trial]] {
            assert_eq!(actual_cost(&calls, &prices), not_recorded(0.002));
        }
    }
    assert_eq!(actual_cost(&[not_told], &prices), not_recorded(0.0));
}

#[test]
fn a_call_that_was_not_taken_costs_nothing_and_hides_nothing() {
    let prices = prices(&[price("model-a", 1.0, 1.0)]);
    let trial = call("model-a", reported(900, 100, None));
    for model in ["model-a", "no-price"] {
        let calls = [trial, call(model, Spent::Nothing)];
        assert_eq!(actual_cost(&calls, &prices), known(0.001));
    }
}

#[test]
fn cached_input_has_its_own_price_and_the_ordinary_one_when_nobody_mentions_it() {
    let cost = |row: Value, cached| {
        let calls = [call("model-a", reported(1000, 100, cached)); 3];
        actual_cost(&calls, &prices(&[row]))
    };
    let ordinary = || price("model-a", 1.0, 5.0);
    let with = |dollars: f64| with_cached(ordinary(), json!(dollars));
    // One call costs 1,500 millionths with nothing cached.
    assert_eq!(cost(with(0.1), Some(400)), known(0.003_42));
    assert_eq!(cost(with(0.0), Some(400)), known(0.0033));
    assert_eq!(cost(with(2.0), Some(400)), known(0.0057));
    assert_eq!(cost(with(0.1), Some(0)), known(0.0045));
    assert_eq!(cost(ordinary(), Some(400)), known(0.0045));
    // It matters only where cached input has another price.
    assert_eq!(cost(ordinary(), None), known(0.0045));
    assert_eq!(cost(with(1.0), None), known(0.0045));
    for other in [0.1, 2.0] {
        let expected = ActualCost {
            cached_input_not_reported: 3,
            ..known(0.0045)
        };
        assert_eq!(cost(with(other), None), expected);
    }
}

#[test]
fn the_same_calls_cost_the_same_in_any_order() {
    let prices = prices(&[
        with_cached(price("model-a", 0.1, 0.7), json!(0.013)),
        price("a-judge", 1.1, 3.3),
    ]);
    let mut calls: Vec<Used> = (1..=1000_u64)
        .map(|at| match at % 3 {
            0 => call("a-judge", reported(at * 7, at, None)),
            _ => call("model-a", reported(at * 11, at % 97, Some(at))),
        })
        .collect();
    let first = actual_cost(&calls, &prices);
    // Worked out apart, in billionths of a dollar.
    let nanos = |used: &Used| match used.spent {
        Spent::Reported(tokens) if used.model == "a-judge" => {
            tokens.input * 1100 + tokens.output * 3300
        }
        Spent::Reported(tokens) => {
            let cached = tokens.cached_input.unwrap();
            (tokens.input - cached) * 100 + cached * 13 + tokens.output * 700
        }
        Spent::Bound(_) | Spent::Nothing => 0,
    };
    let sum: u64 = calls.iter().map(nanos).sum();
    assert_eq!(first, known(sum as f64 / 1e9));
    calls.reverse();
    assert_eq!(actual_cost(&calls, &prices), first);
    calls.rotate_left(333);
    assert_eq!(actual_cost(&calls, &prices), first);
    calls.sort_by_key(|used| used.model.len());
    assert_eq!(actual_cost(&calls, &prices), first);
}

#[test]
fn a_cost_too_large_to_count_is_not_recorded() {
    let prices = prices(&[price("model-a", 1.0, 1e25)]);
    let one_call = [call("model-a", reported(1, u64::MAX, None))];
    // Each of these can be counted, and the two together can't.
    let two_calls = [call("model-a", reported(1, 20, None)); 2];
    for calls in [&one_call[..], &two_calls] {
        let cost = actual_cost(calls, &prices);
        assert_eq!(cost.dollars, None);
        assert!(cost.at_least > 3e20);
    }
}

#[test]
fn calls_without_a_cached_figure_are_counted_beside_a_cost_that_is_not_recorded() {
    let prices = prices(&[with_cached(price("model-a", 1.0, 1.0), json!(0.1))]);
    let calls = [
        call("model-a", reported(900, 100, None)),
        call("model-a", Spent::Bound(5000)),
    ];
    let expected = ActualCost {
        cached_input_not_reported: 1,
        ..not_recorded(0.001)
    };
    assert_eq!(actual_cost(&calls, &prices), expected);
}
