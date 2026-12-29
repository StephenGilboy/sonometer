//! The budget as a cap: asked before each call of a run, and told after it.

mod terms;

use serde_json::{Value, json};
use sonometer_core::budget::{
    Budget, CameBack, Limit, Open, Reported, Request, RoleModel, Spent, Stop, Tokens,
};
use sonometer_core::catalogue::Role;
use sonometer_core::repository::{Definitions, Folder, Prices, SourceFile, check_repository};
use std::collections::BTreeMap;

const TARGET: RoleModel = RoleModel {
    role: Role::Target,
    provider: "example",
    model: "model-a",
};
const JUDGE: RoleModel = RoleModel {
    role: Role::Judge,
    provider: "example",
    model: "a-judge",
};

/// The prices of a `sonometer.toml`, as the check reads them.
fn prices(rows: &[Value]) -> Prices {
    let Value::Object(sonometer) = json!({ "price": rows }) else {
        unreachable!("it is a table")
    };
    check_repository(&with(SourceFile::Parsed(sonometer)), &BTreeMap::new()).prices
}

fn with(sonometer: SourceFile) -> Folder<Definitions> {
    Folder::Open(Definitions {
        sonometer,
        requirements: SourceFile::Missing,
        projects: Folder::Missing,
        exceptions: SourceFile::Missing,
    })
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

fn started(limit: Limit, models: &[RoleModel], prices: &Prices) -> Budget {
    match Budget::start(limit, models, prices) {
        Ok(budget) => budget,
        Err(problems) => unreachable!("it can start: {problems:?}"),
    }
}

fn in_tokens(amount: f64) -> Budget {
    started(Limit::Tokens(amount), &[TARGET, JUDGE], &prices(&[]))
}

fn in_dollars(amount: f64, row: Value) -> Budget {
    started(Limit::Dollars(amount), &[TARGET], &prices(&[row]))
}

/// A call by the target of so many bytes, with room for so much output.
fn ask(budget: Budget, bytes: usize, most_output_tokens: u64) -> Result<Open, Budget> {
    budget.before(&Request {
        role: Role::Target,
        text: &"x".repeat(bytes),
        most_output_tokens,
    })
}

fn go(budget: Budget, bytes: usize, most_output: u64, back: &CameBack) -> (Budget, Spent) {
    match ask(budget, bytes, most_output) {
        Ok(open) => open.after(back),
        Err(budget) => unreachable!("the call may go: {budget:?}"),
    }
}

fn answered(input: Value, output: Value, total: Value, cached_input: Value) -> CameBack {
    CameBack::Answered(Reported {
        input,
        output,
        total,
        cached_input,
        ..Reported::default()
    })
}

/// A right report without cached input.
fn used(input: u64, output: u64) -> CameBack {
    let total = json!(input + output);
    answered(json!(input), json!(output), total, Value::Null)
}

/// The most output that a call with no other text could still ask for. The
/// budget is made anew for each try, because a refused call ends it.
fn left(budget: impl Fn() -> Budget) -> u64 {
    let (mut goes, mut refused) = (0, 1 << 40);
    while refused - goes > 1 {
        let middle = goes + (refused - goes) / 2;
        if ask(budget(), 0, middle).is_ok() {
            goes = middle;
        } else {
            refused = middle;
        }
    }
    goes
}

#[track_caller]
fn is_stopped(budget: Budget, why: Stop) {
    assert_eq!(budget.stopped(), Some(why));
    // Even one that would use next to nothing, and the reason stays.
    let Err(budget) = ask(budget, 0, 1) else {
        unreachable!("no call may go after {why:?}")
    };
    assert_eq!(budget.stopped(), Some(why));
    assert!(ask(budget, 0, 0).is_err());
}

#[test]
fn a_call_that_may_not_fit_is_refused_and_so_is_every_later_one() {
    let open = ask(in_tokens(100.0), 10, 50).unwrap();
    assert_eq!(open.bound(), 60);
    let (budget, spent) = open.after(&CameBack::NoAnswer);
    assert_eq!(spent, Spent::Bound(60));
    assert_eq!(budget.stopped(), None);
    is_stopped(ask(budget, 10, 50).unwrap_err(), Stop::Budget);
}

#[test]
fn what_a_call_did_not_use_is_free_for_the_next() {
    let (budget, _) = go(in_tokens(100.0), 10, 50, &used(5, 15));
    let (budget, _) = go(budget, 10, 50, &used(10, 50));
    // 80 are spent, and exactly 20 fit.
    assert!(ask(budget, 10, 10).is_ok());
    let budget = || go(in_tokens(100.0), 10, 50, &used(5, 15)).0;
    assert_eq!(left(budget), 80);
}

#[test]
fn each_way_a_call_can_come_back_leaves_its_own_amount_spent() {
    let null = || Value::Null;
    let tokens = |input, output, cached_input| {
        Spent::Reported(Tokens {
            input,
            output,
            cached_input,
        })
    };
    let bound = Spent::Bound(60);
    let rows = [
        // Believed.
        (used(5, 15), tokens(5, 15, None), 80),
        (used(5, 0), tokens(5, 0, None), 95),
        (used(10, 50), tokens(10, 50, None), 40),
        (
            answered(json!(5.0), json!(15.0), json!(20.0), null()),
            tokens(5, 15, None),
            80,
        ),
        (
            answered(json!(5), json!(15), null(), null()),
            tokens(5, 15, None),
            80,
        ),
        (
            answered(json!(5), json!(15), json!(20), json!(5)),
            tokens(5, 15, Some(5)),
            80,
        ),
        (
            answered(json!(5), json!(15), json!(20), json!(0)),
            tokens(5, 15, Some(0)),
            80,
        ),
        // Not believed.
        (answered(null(), null(), null(), null()), bound, 40),
        (used(0, 15), bound, 40),
        (answered(null(), json!(15), json!(20), null()), bound, 40),
        (answered(json!(5), null(), json!(20), null()), bound, 40),
        (answered(json!(5.5), json!(15), null(), null()), bound, 40),
        (answered(json!(5), json!(1.5), null(), null()), bound, 40),
        (answered(json!(-5), json!(15), null(), null()), bound, 40),
        (answered(json!(5), json!(-1), null(), null()), bound, 40),
        (answered(json!("5"), json!(15), null(), null()), bound, 40),
        (answered(json!(5), json!([15]), null(), null()), bound, 40),
        (answered(json!(5), json!(15), json!(21), null()), bound, 40),
        (answered(json!(5), json!(15), json!(19), null()), bound, 40),
        (
            answered(json!(5), json!(15), json!("20"), null()),
            bound,
            40,
        ),
        (answered(json!(4), json!(15), null(), json!(5)), bound, 40),
        (answered(json!(5), json!(15), null(), json!(0.5)), bound, 40),
        // No answer, and no call.
        (CameBack::NoAnswer, bound, 40),
        (CameBack::NotTaken, Spent::Nothing, 100),
    ];
    for (back, expected, remains) in rows {
        let (budget, spent) = go(in_tokens(100.0), 10, 50, &back);
        assert_eq!((spent, budget.stopped()), (expected, None), "{back:?}");
        let after = || go(in_tokens(100.0), 10, 50, &back).0;
        assert_eq!(left(after), remains, "{back:?}");
    }
}

/// Whether a run may go on after a call with 1,000 bytes and room for 100
/// tokens of output, in a budget of tokens and in one of dollars.
#[track_caller]
fn goes_on(report: [Value; 4], expected: bool) {
    let [input, output, total, cached] = report.clone();
    let back = answered(input, output, total, cached);
    let dear_output = with_cached(price("model-a", 1.0, 10.0), json!(0.1));
    for budget in [
        in_tokens(40_000.0),
        in_dollars(0.04, dear_output),
        in_dollars(0.04, price("model-a", 10.0, 1.0)),
    ] {
        let (budget, _) = go(budget, 1_000, 100, &back);
        if expected {
            assert_eq!(budget.stopped(), None, "{report:?}");
        } else {
            is_stopped(budget, Stop::OverItsBound);
        }
    }
}

#[test]
fn a_report_that_shows_more_than_the_call_was_allowed_stops_the_run() {
    let null = || Value::Null;
    for (report, expected) in [
        // One number by itself.
        ([null(), null(), json!(1100), null()], true),
        ([null(), null(), json!(1101), null()], false),
        ([null(), json!(100), null(), null()], true),
        ([null(), json!(101), null(), null()], false),
        ([json!(1000), null(), null(), null()], true),
        ([json!(1001), null(), null(), null()], false),
        ([null(), null(), null(), json!(1000)], true),
        ([null(), null(), null(), json!(1001)], false),
        // The total against the input or the output beside it.
        ([json!(250), null(), json!(350), null()], true),
        ([json!(250), null(), json!(351), null()], false),
        ([json!(250), json!(20), json!(350), null()], true),
        ([json!(250), json!(20), json!(351), null()], false),
        ([null(), json!(0), json!(1000), null()], true),
        ([null(), json!(0), json!(1001), null()], false),
        ([null(), json!(-5), json!(1100), null()], true),
        // An input of 0 or below says nothing.
        ([json!(0), json!(100), json!(1000), null()], true),
        ([json!(-5), null(), json!(1000), null()], true),
        // Cached input that isn't a part of the input.
        ([json!(600), null(), null(), json!(401)], true),
        ([json!(400), json!(5), null(), json!(600)], true),
        ([json!(400), json!(5), null(), json!(601)], false),
        ([json!(0), json!(5), null(), json!(1000)], true),
        ([json!(-1), json!(5), null(), json!(1000)], true),
        // Any size, and none hides another.
        ([json!(1e30), json!(5), null(), null()], false),
        ([json!(u64::MAX), json!(u64::MAX), null(), null()], false),
        ([json!(-1e30), json!(1e29), null(), null()], false),
        ([json!(5), json!(100.5), null(), null()], false),
        // Above the bound, with a wrong total or too much cached input.
        ([json!(5000), json!(5), json!(7), null()], false),
        ([json!(5000), json!(5), json!(5005), json!(5001)], false),
        // In quotes.
        ([json!(5), json!("100"), null(), null()], true),
        ([json!(5), json!("101"), null(), null()], false),
        ([json!(5), json!(" 1.01e2 "), null(), null()], false),
        ([json!(5), json!("1e999"), null(), null()], false),
        ([json!(5), json!("many"), null(), null()], true),
        ([json!(5), json!("inf"), null(), null()], true),
        ([json!(5), json!("infinity"), null(), null()], true),
        ([json!(5), json!("+101"), null(), null()], true),
        ([json!(5), json!(true), null(), null()], true),
        ([json!(5), json!([101]), null(), null()], true),
    ] {
        goes_on(report, expected);
    }
}

#[test]
fn a_believed_report_is_held_against_the_bound_in_the_unit_of_the_budget() {
    let after = |budget, input, output| go(budget, 10, 50, &used(input, output)).0;
    // In tokens, only the sum counts.
    assert_eq!(after(in_tokens(100.0), 60, 0).stopped(), None);
    is_stopped(after(in_tokens(100.0), 61, 0), Stop::OverItsBound);
    // In dollars 10 and 50 cost 510, and so do 510 of input.
    let dollars = || in_dollars(1.0, price("model-a", 1.0, 10.0));
    assert_eq!(after(dollars(), 510, 0).stopped(), None);
    is_stopped(after(dollars(), 511, 0), Stop::OverItsBound);
    is_stopped(after(dollars(), 1, 51), Stop::OverItsBound);
}

/// With 6 bytes and 4 tokens of output allowed, every report of up to 13.
#[test]
fn no_report_that_shows_more_than_was_allowed_is_missed_and_no_other_stops_a_run() {
    const BYTES: u64 = 6;
    const OUTPUT: u64 = 4;
    let numbers = || std::iter::once(None).chain((0..=13).map(Some));
    // Every use there is, allowed or not. A request always has some input.
    let uses: Vec<(u64, u64)> = (1..=13)
        .flat_map(|i| (0..=13).map(move |o| (i, o)))
        .collect();
    let shows = |agrees: &dyn Fn(u64, u64) -> bool| {
        let mut agreeing = uses.iter().filter(|(i, o)| agrees(*i, *o)).peekable();
        agreeing.peek().is_some() && agreeing.all(|(i, o)| *i > BYTES || *o > OUTPUT)
    };
    let none = prices(&[]);
    let (mut stopped, mut went_on) = (0, 0);
    for input in numbers() {
        for output in numbers() {
            for total in numbers() {
                let is = |given: Option<u64>, number| given.is_none_or(|it| it == number);
                let is_shown = shows(&|i, _| is(input, i))
                    || shows(&|_, o| is(output, o))
                    || shows(&|i, o| is(total, i + o))
                    || shows(&|i, o| is(input, i) && is(total, i + o))
                    || shows(&|i, o| is(output, o) && is(total, i + o));
                let is_believed = match (input, output) {
                    (Some(i), Some(o)) => i > 0 && is(total, i + o),
                    _ => false,
                };
                let sum = input.unwrap_or(0) + output.unwrap_or(0);
                let expected = if is_believed { sum > 10 } else { is_shown };
                let back = answered(json!(input), json!(output), json!(total), Value::Null);
                let budget = Budget::start(Limit::Tokens(1000.0), &[TARGET], &none).unwrap();
                let (budget, _) = go(budget, BYTES as usize, OUTPUT, &back);
                assert_eq!(budget.stopped().is_some(), expected, "{back:?}");
                if expected {
                    is_stopped(budget, Stop::OverItsBound);
                    stopped += 1;
                } else {
                    went_on += 1;
                }
            }
        }
    }
    assert!(stopped > 500 && went_on > 400, "{stopped} and {went_on}");
}

#[test]
fn five_calls_in_a_row_without_an_answer_stop_the_run() {
    let unanswered = |budget: Budget, times: usize| {
        (0..times).fold(budget, |budget, index| {
            let role = [Role::Target, Role::Judge][index % 2];
            let call = Request {
                role,
                text: "x",
                most_output_tokens: 1,
            };
            budget.before(&call).unwrap().after(&CameBack::NoAnswer).0
        })
    };
    let start = || in_tokens(1000.0);
    is_stopped(unanswered(start(), 5), Stop::NoAnswers);

    let four = unanswered(start(), 4);
    assert_eq!(four.stopped(), None);
    // An answer starts the count again, also one that says nothing of tokens.
    let nothing_said = CameBack::Answered(Reported::default());
    let (budget, _) = go(four, 1, 1, &nothing_said);
    let four_more = unanswered(budget, 4);
    assert_eq!(four_more.stopped(), None);
    // A call that wasn't taken isn't counted, and doesn't start it again.
    let (budget, _) = go(four_more, 1, 1, &CameBack::NotTaken);
    assert_eq!(budget.stopped(), None);
    is_stopped(unanswered(budget, 1), Stop::NoAnswers);
}

#[test]
fn the_bound_counts_bytes_and_not_letters() {
    let call = Request {
        role: Role::Target,
        text: &"語".repeat(10),
        most_output_tokens: 5,
    };
    assert_eq!(in_tokens(35.0).before(&call).unwrap().bound(), 35);
    is_stopped(in_tokens(34.0).before(&call).unwrap_err(), Stop::Budget);
}

#[test]
fn a_budget_in_dollars_lets_no_call_through_by_rounding() {
    let left_of = |dollars, output| left(|| in_dollars(dollars, price("model-a", 1.0, output)));
    assert_eq!(left_of(0.01, 1.0), 10_000);
    assert_eq!(left_of(0.01, 3.0), 3_333);
    assert_eq!(left_of(0.0099999999999, 1.0), 9_999);
    // 13 decimals are rounded up to 12, so a token costs a little more.
    assert_eq!(left_of(0.01, 1.000_000_000_1), 9_999);
    assert_eq!(left_of(0.000_001, 1.000_000_000_000_1), 0);

    // 12 are kept as they are, and so are the 18 of a budget.
    let exact = || {
        in_dollars(
            0.000_001_000_000_000_001,
            price("model-a", 1.0, 1.000_000_000_001),
        )
    };
    assert_eq!(left(exact), 1);
    // The smallest price there is, and budgets of one and a half and of half.
    let smallest = |dollars| left(|| in_dollars(dollars, price("model-a", 1.0, 1e-12)));
    assert_eq!((smallest(1.5e-18), smallest(5e-19)), (1, 0));

    // Three times 0.1 is more than 0.3 in floating point.
    let mut budget = in_dollars(0.3, price("model-a", 1.0, 1.0));
    for _ in 0..3 {
        budget = go(budget, 0, 100_000, &CameBack::NoAnswer).0;
    }
    is_stopped(ask(budget, 0, 1).unwrap_err(), Stop::Budget);

    // A price of 0 takes nothing, however it is written.
    for free in [0.0, -0.0] {
        assert!(ask(in_dollars(0.01, price("model-a", free, free)), 9, 1 << 60).is_ok());
    }
}

#[test]
fn input_costs_its_own_price_and_the_dearer_one_when_nobody_says_what_was_cached() {
    // In millionths of a dollar: 1 for input, 2 for output.
    let cached = |dollars| with_cached(price("model-a", 1.0, 2.0), json!(dollars));
    let remains = |row: Value, cached: Value| {
        let back = answered(json!(100), json!(10), Value::Null, cached);
        // 2 for each token of output that is still left.
        2 * left(|| go(in_dollars(0.001, row.clone()), 100, 10, &back).0)
    };
    assert_eq!(remains(price("model-a", 1.0, 2.0), json!(40)), 880);
    assert_eq!(remains(cached(0.5), json!(40)), 900);
    assert_eq!(remains(cached(0.5), Value::Null), 880);
    assert_eq!(remains(cached(3.0), json!(40)), 800);
    assert_eq!(remains(cached(3.0), Value::Null), 680);
    // The bound is at the dearer price too: 100 times 3, and 10 times 2.
    assert!(ask(in_dollars(0.000_32, cached(3.0)), 100, 10).is_ok());
    assert!(ask(in_dollars(0.000_319, cached(3.0)), 100, 10).is_err());
}

#[test]
fn a_bound_that_is_too_large_to_count_never_fits() {
    let most = u64::MAX;
    is_stopped(ask(in_tokens(1e30), 1, most).unwrap_err(), Stop::Budget);
    let dear = in_dollars(1e10, price("model-a", 1.0, 1e25));
    is_stopped(ask(dear, 0, most).unwrap_err(), Stop::Budget);
    let dear_input = in_dollars(1e10, price("model-a", 1e25, 1.0));
    is_stopped(ask(dear_input, 100, 1).unwrap_err(), Stop::Budget);
    // This one would come to exactly nothing if it started again from 0.
    let wraps = in_dollars(1.0, price("model-a", 1.0, 1_125_899_906_842_624_000.0));
    is_stopped(ask(wraps, 0, 1 << 63).unwrap_err(), Stop::Budget);
}

#[test]
fn a_sum_that_is_too_large_to_count_is_not_believed() {
    let most = json!(u64::MAX);
    for (input, output, total) in [
        (json!(1), most.clone(), Value::Null),
        (json!(1), most, json!(0)),
        (json!(1e30), json!(0), Value::Null),
    ] {
        let back = answered(input, output, total, Value::Null);
        let (budget, spent) = go(in_tokens(100.0), 1, 1, &back);
        assert_eq!(spent, Spent::Bound(2));
        is_stopped(budget, Stop::OverItsBound);
    }
}

#[test]
fn a_budget_in_tokens_is_rounded_down_and_needs_no_price() {
    assert_eq!(left(|| in_tokens(100.9)), 100);
    assert_eq!(left(|| in_tokens(0.5)), 0);
}

#[test]
fn a_run_starts_only_with_a_price_for_every_model_when_the_budget_is_in_dollars() {
    let attacker = RoleModel {
        role: Role::Attacker,
        ..JUDGE
    };
    let start = |rows: &[Value], models: &[RoleModel]| {
        Budget::start(Limit::Dollars(1.0), models, &prices(rows))
            .map(|_| ())
            .unwrap_or_else(|said| panic!("{}", said.join("\n")));
    };
    let problems = |limit, models: &[RoleModel], rows: &[Value]| {
        let said = Budget::start(limit, models, &prices(rows)).unwrap_err();
        said.iter().for_each(|it| terms::assert_plain(it));
        said
    };
    let no_price = |model: &str| {
        format!(
            "The model `{model}` of `example` has no price in `.sonometer/sonometer.toml` that can be used, and a budget in US dollars needs one."
        )
    };
    let (a, judge) = (price("model-a", 1.0, 1.0), price("a-judge", 1.0, 1.0));
    let one = Limit::Dollars(1.0);
    start(&[a.clone(), judge], &[TARGET, JUDGE, attacker]);
    assert_eq!(
        problems(one, &[TARGET, JUDGE, attacker], std::slice::from_ref(&a)),
        [no_price("a-judge")]
    );
    assert_eq!(
        problems(one, &[TARGET, JUDGE], &[]),
        [no_price("model-a"), no_price("a-judge")]
    );
    // A cached price with a fault is as good as none.
    let faulty = with_cached(a.clone(), json!(-1));
    assert_eq!(problems(one, &[TARGET], &[faulty]), [no_price("model-a")]);

    let two_models = [
        TARGET,
        RoleModel {
            model: "a-judge",
            ..TARGET
        },
    ];
    let said = "The role `target` has two models, and a run can use only one.";
    assert_eq!(problems(Limit::Tokens(1.0), &two_models, &[]), [said]);
    let apart = [two_models[0], JUDGE, two_models[1]];
    assert_eq!(problems(Limit::Tokens(1.0), &apart, &[]), [said]);
    start(&[a], &[TARGET, TARGET]);

    let said = "The budget is not an amount that a run can be held to.";
    for amount in [1e30, -1.0, f64::NAN, f64::INFINITY] {
        let row = price("model-a", 1.0, 1.0);
        assert_eq!(problems(Limit::Dollars(amount), &[TARGET], &[row]), [said]);
    }
    assert_eq!(problems(Limit::Tokens(1e39), &[TARGET], &[]), [said]);
}

#[test]
fn each_call_is_held_at_the_price_of_its_own_role() {
    let known = prices(&[price("model-a", 1.0, 1.0), price("a-judge", 100.0, 100.0)]);
    let goes = |models: [RoleModel; 2], role, most_output_tokens| {
        let budget = started(Limit::Dollars(0.01), &models, &known);
        let call = Request {
            role,
            text: "",
            most_output_tokens,
        };
        budget.before(&call).is_ok()
    };
    for models in [[TARGET, JUDGE], [JUDGE, TARGET]] {
        for (role, most) in [(Role::Target, 10_000), (Role::Judge, 100)] {
            assert!(goes(models, role, most));
            assert!(!goes(models, role, most + 1));
        }
    }
}

#[test]
fn a_call_in_a_role_that_was_not_named_is_refused() {
    let budget = Budget::start(Limit::Tokens(100.0), &[JUDGE], &prices(&[])).unwrap();
    is_stopped(ask(budget, 1, 1).unwrap_err(), Stop::RoleNotNamed);
}

#[test]
fn every_reason_to_stop_is_a_plain_sentence() {
    use Stop::{Budget, MayBeOver, NoAnswers, OverItsBound, RoleNotNamed};
    for stop in [Budget, OverItsBound, MayBeOver, NoAnswers, RoleNotNamed] {
        terms::assert_plain(stop.sentence());
        assert!(stop.sentence().ends_with('.'));
    }
}

/// This compiles only while neither type can be copied, because there would
/// otherwise be two answers to which `is_single` is meant.
#[test]
fn a_budget_and_an_open_call_cannot_be_copied() {
    trait Single<T> {
        fn is_single() {}
    }
    struct Copied;
    impl<T> Single<()> for T {}
    impl<T: Clone> Single<Copied> for T {}
    <Budget as Single<_>>::is_single();
    <Open as Single<_>>::is_single();
}

/// Numbers that look random and are the same each time.
struct Seeded(u64);

impl Seeded {
    /// Up to and with `most`.
    fn upto(&mut self, most: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % (most + 1)
    }
}

/// Real use is summed here in whole numbers: hundred-millionths of a dollar, of
/// which a token costs one for each cent of its price for a million, or tokens.
/// A report that is lower than the truth is out of reach of any budget, and so
/// is a use above the bound that the report doesn't show.
#[test]
fn real_use_never_passes_the_budget_when_each_call_stays_within_its_bound() {
    let mut seeded = Seeded(0x5019_0e7e);
    let mut came_up = [0_u32; 7];
    let mut refused = 0;
    let (none, mut dear_cached) = (prices(&[]), 0);
    for set in 0..40 {
        let is_in_dollars = set % 2 == 0;
        let [input, output, cached] = match is_in_dollars {
            true => [seeded.upto(300), 1 + seeded.upto(900), seeded.upto(500)],
            false => [1, 1, 1],
        };
        dear_cached += u32::from(cached > input);
        let cents = |amount: u64| amount as f64 / 100.0;
        let row = with_cached(
            price("model-a", cents(input), cents(output)),
            json!(cents(cached)),
        );
        // The judge costs three times as much in dollars.
        let dearer = if is_in_dollars { 3 } else { 1 };
        let judge = with_cached(
            price("a-judge", cents(3 * input), cents(3 * output)),
            json!(cents(3 * cached)),
        );
        let known = prices(&[row, judge]);
        for _ in 0..50 {
            let amount = 1 + seeded.upto(400 * (input + output));
            let mut budget = if is_in_dollars {
                Budget::start(
                    Limit::Dollars(amount as f64 / 1e8),
                    &[TARGET, JUDGE],
                    &known,
                )
            } else {
                Budget::start(Limit::Tokens(amount as f64), &[TARGET, JUDGE], &none)
            }
            .unwrap();
            let mut really = 0;
            for _ in 0..60 {
                let (bytes, most) = (1 + seeded.upto(80), seeded.upto(60));
                let (role, times) = match seeded.upto(1) {
                    0 => (Role::Target, 1),
                    _ => (Role::Judge, dearer),
                };
                let call = Request {
                    role,
                    text: &"x".repeat(bytes as usize),
                    most_output_tokens: most,
                };
                let open = match budget.before(&call) {
                    Ok(open) => open,
                    Err(stopped) => {
                        budget = stopped;
                        break;
                    }
                };
                let i = 1 + seeded.upto(bytes - 1);
                let (o, c) = (seeded.upto(most), seeded.upto(i));
                let kind = seeded.upto(6) as usize;
                came_up[kind] += 1;
                let (sum, null) = (json!(i + o), Value::Null);
                let back = match kind {
                    0 => answered(json!(i), json!(o), sum, json!(c)),
                    1 => answered(json!(i), json!(o), sum, null),
                    2 => CameBack::Answered(Reported::default()),
                    3 => answered(json!(0), json!(o), json!(o), null),
                    4 => answered(json!(i), json!(-1), null, json!(c)),
                    5 => CameBack::NoAnswer,
                    _ => CameBack::NotTaken,
                };
                if kind != 6 {
                    really += times * ((i - c) * input + c * cached + o * output);
                }
                budget = open.after(&back).0;
                assert!(really <= amount, "{really} of {amount}, after {back:?}");
                assert_ne!(budget.stopped(), Some(Stop::OverItsBound), "{back:?}");
            }
            refused += u32::from(budget.stopped() == Some(Stop::Budget));
        }
    }
    assert!(came_up.iter().all(|times| *times > 500), "{came_up:?}");
    assert!(refused > 1000, "{refused} of 2000");
    assert!(dear_cached > 5, "{dear_cached} of 20");
}

/// A call of 100 bytes with room for 50, in a budget of 10,000: what stays spent,
/// and whether the run goes on. Thinking has a number, or bytes that were shown.
fn thought(
    [input, output, total, thinking]: [Value; 4],
    thinking_shown: u64,
) -> (u64, Spent, Option<Stop>) {
    let reported = Reported {
        input,
        output,
        total,
        thinking,
        thinking_shown,
        ..Reported::default()
    };
    let back = CameBack::Answered(reported);
    let after = || go(in_tokens(10_000.0), 100, 50, &back);
    let (budget, spent) = after();
    let stopped = budget.stopped();
    let used = match stopped {
        None => 10_000 - left(|| after().0),
        Some(_) => 0,
    };
    (used, spent, stopped)
}

#[test]
fn thinking_counts_for_as_much_as_it_can_have_used() {
    let null = || Value::Null;
    let tokens = Spent::Reported(Tokens {
        input: 40,
        output: 30,
        cached_input: None,
    });
    for (reported, shown, used, spent) in [
        // None, and a report that is right.
        ([json!(40), json!(30), json!(70), null()], 0, 70, tokens),
        ([json!(40), json!(30), json!(70), json!(0)], 0, 70, tokens),
        // It is shown, and nobody says how much it was.
        (
            [json!(40), json!(30), json!(70), null()],
            20,
            150,
            Spent::Bound(150),
        ),
        (
            [json!(40), json!(30), json!(70), null()],
            21,
            151,
            Spent::Bound(151),
        ),
        (
            [json!(40), json!(30), json!(70), null()],
            5000,
            5130,
            Spent::Bound(5130),
        ),
        (
            [json!(40), json!(30), json!(70), json!(0)],
            5000,
            5130,
            Spent::Bound(5130),
        ),
        ([null(), null(), null(), null()], 60, 210, Spent::Bound(210)),
        // An output of nothing can't be right beside it.
        (
            [json!(40), json!(-1), null(), null()],
            5000,
            5150,
            Spent::Bound(5150),
        ),
        (
            [json!(40), json!(0), json!(40), null()],
            5000,
            5150,
            Spent::Bound(5150),
        ),
        // It has a number, and the total says that it is inside.
        (
            [json!(40), json!(30), json!(70), json!(20)],
            5000,
            70,
            tokens,
        ),
        ([json!(40), json!(30), json!(70), json!(30)], 0, 70, tokens),
        // The total is missing or another, so it may stand beside the output.
        (
            [json!(40), json!(30), null(), json!(20)],
            60,
            150,
            Spent::Bound(150),
        ),
        (
            [json!(40), json!(30), json!(90), json!(20)],
            60,
            150,
            Spent::Bound(150),
        ),
        (
            [json!(40), json!(50), null(), json!(20)],
            0,
            170,
            Spent::Bound(170),
        ),
        // More than the output stands beside it, and fits.
        (
            [json!(40), json!(10), json!(50), json!(35)],
            60,
            150,
            Spent::Bound(150),
        ),
        // A number that isn't one says no more than none, but for what it shows.
        (
            [json!(40), json!(30), json!(70), json!("20")],
            0,
            150,
            Spent::Bound(150),
        ),
        (
            [json!(40), json!(30), json!(70), json!(-1)],
            60,
            190,
            Spent::Bound(190),
        ),
    ] {
        let came = thought(reported.clone(), shown);
        assert_eq!(came, (used, spent, None), "{reported:?} {shown}");
    }
}

#[test]
fn thinking_that_passes_the_limit_by_its_number_stops_the_run() {
    let null = || Value::Null;
    for (reported, most) in [
        ([json!(40), json!(10), json!(90), json!(45)], 155),
        ([json!(40), json!(10), json!(50), json!(41)], 151),
        ([json!(40), null(), null(), json!(51)], 201),
        ([json!(40), json!(0), json!(40), json!("51")], 201),
    ] {
        let (_, spent, stopped) = thought(reported, 0);
        assert_eq!(spent, Spent::Bound(most));
        assert_eq!(stopped, Some(Stop::OverItsBound));
    }
    // Its bytes alone prove nothing.
    let (_, _, stopped) = thought([json!(40), json!(10), json!(50), null()], 9000);
    assert_eq!(stopped, None);
}

#[test]
fn a_call_that_may_have_thought_past_the_budget_stops_the_run() {
    let back = CameBack::Answered(Reported {
        thinking_shown: 5000,
        ..Reported::default()
    });
    let (budget, _) = go(in_tokens(1000.0), 100, 50, &back);
    is_stopped(budget, Stop::MayBeOver);
    // What it can have used is held against what was left, to the token.
    let stopped = |limit| go(in_tokens(limit), 100, 50, &back).0.stopped();
    assert_eq!(stopped(5150.0), None);
    assert_eq!(stopped(5149.0), Some(Stop::MayBeOver));
}

#[test]
fn thinking_is_charged_at_the_price_of_output() {
    let row = price("model-a", 1.0, 10.0);
    let back = CameBack::Answered(Reported {
        input: json!(40),
        output: json!(30),
        total: json!(70),
        thinking_shown: 5000,
        ..Reported::default()
    });
    // 100 bytes of input, and 5,030 tokens of output: $0.0504.
    let after = |dollars| go(in_dollars(dollars, row.clone()), 100, 50, &back).0;
    assert_eq!(after(0.0504).stopped(), None);
    assert_eq!(after(0.050_399).stopped(), Some(Stop::MayBeOver));
    // Nothing is left of the first, and enough for one byte and one token more.
    assert!(ask(after(0.0504), 1, 0).is_err());
    assert!(ask(after(0.050_411), 1, 1).is_ok());
    assert!(ask(after(0.050_41), 1, 1).is_err());
}
