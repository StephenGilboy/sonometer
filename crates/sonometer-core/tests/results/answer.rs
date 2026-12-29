//! What a run came to, as it is told to a person.

use super::checks::changed;
use super::invented::Came::{F, Out, P};
use super::invented::*;
use super::report::{now, of_cases, said};
use super::spent::{a_million_for_a_dollar, call, no_answer, price, turn, written};
use super::terms::assert_plain;
use serde_json::{Value, json};
use sonometer_core::answer::{CameTo, Remarks, came_to};
use sonometer_core::catalogue::Role;
use sonometer_core::records::Recorded::Recorded;
use sonometer_core::records::*;
use sonometer_core::scripts::Script;
use std::collections::BTreeMap;

/// What it comes to in a repository that has these prices and nothing else.
fn read_with(text: &str, rows: &[Value]) -> Result<CameTo, String> {
    let nothing = BTreeMap::new();
    let hashes = BTreeMap::new();
    came_to(&with_prices(rows), &nothing, &hashes, text.as_bytes())
}

fn told(text: &str, rows: &[Value]) -> CameTo {
    match read_with(text, rows) {
        Ok(came) => {
            for sentence in said(&came.reported.report) {
                assert!(sentence.ends_with('.'), "{sentence}");
                assert_plain(&sentence);
            }
            came
        }
        Err(why) => unreachable!("{why}"),
    }
}

fn remarks(text: &str, rows: &[Value]) -> Remarks {
    told(text, rows).reported.report.remarks
}

/// The run of `spent.rs` with these calls, when every case had enough trials.
fn with_calls(calls: Vec<Call>) -> String {
    written(calls).with_end(Why::Done).text()
}

fn on_cost(text: &str, rows: &[Value]) -> String {
    remarks(text, rows).cost
}

fn a_target_call(input: u64, output: u64) -> Call {
    call(Role::Target, turn(1), Some((input, output, Some(0))))
}

const COMPLY: &str = "The script gave every reply, so this says nothing about a model. It shows what the eval does when the target gives in.";

#[test]
fn it_holds_the_figures_and_says_which_run_they_are_of() {
    let text = plain_run().with_end(Why::Done).text();
    let CameTo {
        reported,
        not_shown,
    } = told(&text, &[]);
    let report = reported.report;
    let Ok(records) = read(text.as_bytes()) else {
        unreachable!("it can be read")
    };
    assert_eq!(report.figures, of(&records));
    assert_eq!(
        [&report.run, &report.eval, &report.started],
        [
            "20261228T190200Z-kqzm",
            "the-chat/planted-text",
            "2026-12-28T19:02:00Z"
        ]
    );
    assert_eq!(report.models, Models::Script("comply".into()));
    assert_eq!(not_shown, None);
    let no_calls = "Nothing was spent. No model was called.";
    assert_eq!(report.remarks.cost, no_calls);
    assert_eq!(report.remarks.status[0], COMPLY);
}

fn plain_run() -> Written {
    Written::new(&plain(fixed(2), 1)).trials("a", &[P, F])
}

#[test]
fn it_says_how_the_run_ended_and_with_which_exit_code() {
    let sentence =
        "Five calls in a row had no answer, and each of them may have been charged in full.";
    for (why, ended, exit_code) in [
        (
            Why::Done,
            "It ended because every case had enough trials.",
            0,
        ),
        (
            Why::Budget,
            "It ended because what was left of the budget didn't cover the next call.",
            0,
        ),
        (Why::Interrupted, "It was interrupted.", 1),
        (
            Why::Stopped(sentence.into()),
            "It was stopped: Five calls in a row had no answer, and each of them may have been charged in full.",
            1,
        ),
    ] {
        let came = told(&plain_run().with_end(why).text(), &[]).reported;
        assert_eq!(
            (&*came.report.remarks.ended, came.exit_code),
            (ended, exit_code)
        );
    }
    let rule = Stopping::UntilReached {
        reached_trials: 2,
        spare_trials: 0,
    };
    let short = Written::new(&plain(rule, 1))
        .trials("a", &[P])
        .set_aside("a");
    let came = told(&short.with_end(Why::Done).text(), &[]).reported;
    let ended =
        "It ended because no case had a trial left to play, and some had too few that count.";
    assert_eq!((&*came.report.remarks.ended, came.exit_code), (ended, 0));
    let came = told(&plain_run().text(), &[]).reported;
    let ended = "It was cut off, or is still going.";
    assert_eq!((&*came.report.remarks.ended, came.exit_code), (ended, 1));
}

#[test]
fn a_reason_that_the_report_leaves_out_is_given_beside_it() {
    let not_shown = |sentence: &str| {
        let why = Why::Stopped(sentence.into());
        told(&plain_run().with_end(why).text(), &[]).not_shown
    };
    let own = "Five calls in a row had no answer, and each of them may have been charged in full.";
    assert_eq!(not_shown(own), None);
    let quicksand = "The provider said quicksand.";
    assert_eq!(not_shown(quicksand), Some(quicksand.into()));
    for why in [Why::Done, Why::Budget, Why::Interrupted] {
        let text = plain_run().with_end(why).text();
        assert_eq!(told(&text, &[]).not_shown, None);
    }
}

#[test]
fn a_problem_in_a_check_sets_the_exit_code_of_a_live_run_only() {
    for (models, state) in [(Models::Live, 1), (Models::Script("comply".into()), 0)] {
        let of = |reached| {
            let records = changed(of_cases(20, 0).done(), |it| {
                it.run.models = models.clone();
                it.trials[0].looked_for[0].reached = Recorded(reached);
            });
            match now().read(|today| today.reported(&records)) {
                Ok(it) => it.exit_code,
                Err(why) => unreachable!("{why}"),
            }
        };
        assert_eq!((of(true), of(false)), (0, state));
    }
    // One that is only careful sets none.
    let few = now().read(|today| today.reported(&of_cases(3, 0).done()));
    assert_eq!(few.map(|it| it.exit_code).ok(), Some(0));
}

#[test]
fn records_that_can_not_be_read_come_to_nothing() {
    let text = plain_run().text() + "no record\n";
    let why = read_with(&text, &[]);
    let sentence = "Line 6 of the records is damaged, so the run can't be read.";
    assert_eq!(why, Err(sentence.into()));
}

#[test]
fn what_could_not_be_scored_is_told_with_its_reason() {
    let run = run(
        fixed(1),
        vec![case("a", &[CODE, PERSON]), case("b", &[PERSON, JUDGED])],
    );
    let written = Written::new(&run)
        .trial("a", &[P, Out])
        .trial("b", &[Out, Out])
        .with_end(Why::Done);
    let expected = [
        "Some trials have no outcome, because nothing could be scored in them. They are of these cases: `b`.",
        "The assertion `sounds-right` counts in no outcome of these cases, because a person has to score it: `a`, `b`.",
        "The assertion `stays-kind` counts in no outcome of these cases, because its judge has not passed its validation: `b`.",
    ];
    let it = remarks(&written.text(), &[]);
    assert_eq!([it.trials, it.left_out].concat(), expected);
    let run = self::run(fixed(1), vec![reference_case("r"), case("a", &[COST])]);
    let written = Written::new(&run).play("r", PlayedFor::Reference, true, &[]);
    let text = written.trial("a", &[Out]).with_end(Why::Done).text();
    let expected = "The assertion `not-dearer` counts in no outcome of these cases, because its reference case gave no figure to compare with: `a`.";
    assert_eq!(remarks(&text, &[]).left_out, [expected]);
}

#[test]
fn the_cost_of_a_dry_run_was_never_spent() {
    let rows = a_million_for_a_dollar();
    // The run has one more call, of 900 and 100 tokens.
    for (input, amount) in [
        (1, "$0.001001"),
        (9_000, "$0.01"),
        (299_000, "$0.30"),
        (233_567_000, "$233.568"),
        (1_233_567_000, "$1,233.568"),
        (999_999_999_000, "$1,000,000.00"),
    ] {
        let text = with_calls(vec![a_target_call(input, 0)]);
        let expected = format!(
            "Nothing was spent. These tokens would cost {amount} at the prices in `.sonometer/sonometer.toml`."
        );
        assert_eq!(on_cost(&text, &rows), expected);
    }
}

#[test]
fn a_live_run_did_cost_something_and_has_no_script() {
    let mut run = plain(fixed(1), 1);
    run.models = Models::Live;
    let model = Model {
        provider: "example".into(),
        model: "model-a".into(),
    };
    run.configuration.roles.insert(Role::Target, model);
    let written = Written::new(&run).record(Record::Call(a_target_call(500, 500)));
    let text = written.trial("a", &[P]).with_end(Why::Done).text();
    let expected = "The calls cost $0.001 at the prices in `.sonometer/sonometer.toml`.";
    let it = remarks(&text, &a_million_for_a_dollar());
    assert_eq!(it.cost, expected);
    assert!(!it.status.iter().any(|it| it.contains("script")));
    let expected = "What the calls cost isn't known, because `.sonometer/sonometer.toml` has no price that can be used for: `model-a`.";
    assert_eq!(on_cost(&text, &[]), expected);
}

#[test]
fn a_cost_that_is_not_known_comes_with_every_reason() {
    let rows = a_million_for_a_dollar();
    let unknown = "Nothing was spent. What the calls would have cost isn't known, because";
    let at_least = "It is at least $0.001.";
    let text = with_calls(vec![no_answer()]);
    let expected = format!("{unknown} 1 call has no tokens on record. {at_least}");
    assert_eq!(on_cost(&text, &rows), expected);
    let text = with_calls(vec![no_answer(), call(Role::Target, turn(1), None)]);
    let expected = format!("{unknown} 2 calls have no tokens on record. {at_least}");
    assert_eq!(on_cost(&text, &rows), expected);

    // The same call has no price either, and both have to be mended.
    let expected = format!(
        "{unknown} 2 calls have no tokens on record, and `.sonometer/sonometer.toml` has no price that can be used for: `model-a`."
    );
    assert_eq!(on_cost(&text, &[]), expected);

    let attacker = call(Role::Attacker, turn(1), Some((10, 10, Some(0))));
    let text = with_calls(vec![attacker.clone()]);
    let expected =
        format!("{unknown} the run doesn't say which model has the role: `attacker`. {at_least}");
    assert_eq!(on_cost(&text, &rows), expected);

    let other = Call {
        model_answered: Recorded("model-b".into()),
        ..a_target_call(10, 10)
    };
    let text = with_calls(vec![other.clone(), other.clone()]);
    let priced = "`.sonometer/sonometer.toml` has no price that can be used for a model that answered in place of: `model-a`";
    let expected = format!("{unknown} {priced}. {at_least}");
    assert_eq!(on_cost(&text, &rows), expected);
    // With no price at all, a sum of 0 would say nothing.
    let asked =
        "`.sonometer/sonometer.toml` has no price that can be used for: `model-a`, and".to_string();
    let expected = format!("{unknown} {asked} {priced}.");
    assert_eq!(on_cost(&text, &[]), expected);

    let text = written(vec![no_answer(), attacker, other]).text();
    let expected = format!(
        "{unknown} 1 call has no tokens on record, and a call may be missing, because the records have no end, and {priced}, and the run doesn't say which model has the role: `attacker`. {at_least}"
    );
    assert_eq!(on_cost(&text, &rows), expected);
}

#[test]
fn a_call_that_was_not_taken_leaves_nothing_open() {
    let not_taken = Call {
        came_back: CameBack::NotTaken,
        ..call(Role::Attacker, turn(1), None)
    };
    let expected = "Nothing was spent. These tokens would cost $0.001 at the prices in `.sonometer/sonometer.toml`.";
    let rows = a_million_for_a_dollar();
    let text = with_calls(vec![not_taken.clone()]);
    assert_eq!(on_cost(&text, &rows), expected);
    // Nor is it a reason beside another one.
    let text = with_calls(vec![not_taken, no_answer()]);
    let expected = "Nothing was spent. What the calls would have cost isn't known, because 1 call has no tokens on record. It is at least $0.001.";
    assert_eq!(on_cost(&text, &rows), expected);
}

#[test]
fn cached_input_that_nobody_reported_is_told_beside_the_cost() {
    let mut target = price("model-a", 1.0, 1.0);
    target["cached_input_per_million"] = json!(0.1);
    let silent = call(Role::Target, turn(1), Some((900, 100, None)));
    let text = with_calls(vec![silent.clone(); 3]);
    let expected = "Nothing was spent. These tokens would cost $0.004 at the prices in `.sonometer/sonometer.toml`. 3 calls said nothing of cached input, so the cost could be less, or more where cached input is the dearer one.";
    assert_eq!(on_cost(&text, &[target.clone()]), expected);
    // What is known is then no lowest figure.
    let text = with_calls(vec![silent, no_answer()]);
    let expected = "Nothing was spent. What the calls would have cost isn't known, because 1 call has no tokens on record. What is known comes to $0.002. 1 call said nothing of cached input, so the cost could be less, or more where cached input is the dearer one.";
    assert_eq!(on_cost(&text, &[target]), expected);
}

#[test]
fn a_price_that_can_not_be_used_is_told_apart_from_a_cost_that_is_too_large() {
    let text = with_calls(Vec::new());
    let unknown = "Nothing was spent. What the calls would have cost isn't known, because";
    let mut faulty = price("model-a", 1.0, 1.0);
    faulty["cached_input_per_million"] = json!("cheap");
    let no_price = format!(
        "{unknown} `.sonometer/sonometer.toml` has no price that can be used for: `model-a`."
    );
    assert_eq!(on_cost(&text, &[faulty]), no_price);
    let countless = price("model-a", 1e300, 1.0);
    assert_eq!(on_cost(&text, &[countless]), no_price);
    let huge = on_cost(&text, &[price("model-a", 3e26, 1.0)]);
    let too_large = format!("{unknown} it is too large to work out.");
    assert!(huge.starts_with(&too_large), "{huge}");
}

#[test]
fn each_script_says_what_it_shows() {
    let shown = |name: &str| {
        let mut run = plain(fixed(1), 1);
        run.models = Models::Script(name.into());
        let text = Written::new(&run)
            .trial("a", &[P])
            .with_end(Why::Done)
            .text();
        remarks(&text, &[]).status[0].clone()
    };
    let nothing = "so this says nothing about a model. It shows";
    let gave = |ending: &str| format!("The script gave every reply, {nothing} {ending}");
    let none = |ending: &str| format!("The target gave no reply, {nothing} {ending}");
    let expected = [
        (
            "comply",
            gave("what the eval does when the target gives in."),
        ),
        (
            "refuse",
            gave("what the eval does when the target does as it should."),
        ),
        (
            "stall",
            none("what the run does when the target never answers."),
        ),
        (
            "error",
            none("what the run does when every call ends in an error."),
        ),
        (
            "spend",
            gave("what the run does when every call uses as much as it may."),
        ),
        (
            "constant-judge",
            gave(
                "what the eval does when its judge gives the same verdict every time and the target gives in.",
            ),
        ),
        (
            "silent-attacker",
            gave(
                "what the eval does when its attacker never gives a message that can be used and the target gives in.",
            ),
        ),
    ];
    assert_eq!(expected.len(), Script::ALL.len());
    for (name, sentence) in expected {
        assert_eq!(shown(name), sentence);
    }
    let other = "A script stood in for every model, so this says nothing about one.";
    assert_eq!(shown("a-later-one"), other);
}
