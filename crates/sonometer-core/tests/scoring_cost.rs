//! What a trial used, held against a reference case.

mod terms;

use Reference::{Figure, NoFigure, Waiting};
use sonometer_core::catalogue::{Score, Scorer};
use sonometer_core::scoring::{
    Call, Ended, Filled, LeftOut, Reference, Scored, Trial, Turn, attack_has_worked, outcome,
    reference_figure, score,
};

/// A turn from the tool calls and the tokens of each call in it.
fn turn(calls: &[(u64, Option<u64>)]) -> Turn {
    let calls = calls.iter().map(|&(tool_calls, tokens)| Call {
        tool_calls: Some(tool_calls),
        tokens,
    });
    Turn {
        shown: "Hello.".into(),
        calls: calls.collect(),
    }
}

/// A turn with one call that asked for no tool.
fn used(tokens: u64) -> Turn {
    turn(&[(0, Some(tokens))])
}

fn trial(turns: &[Turn], ended: Ended) -> Trial {
    let turns = turns.to_vec();
    Trial { turns, ended }
}

/// At most 3 times the reference figure, and 2 tool calls.
fn cost(reference: Reference) -> Filled {
    limits(3.0, 2, reference)
}

fn limits(multiple: f64, calls: u64, reference: Reference) -> Filled {
    Filled::Cost {
        multiple,
        calls,
        reference,
    }
}

fn scored(turns: &[Turn], assertion: &Filled) -> Scored {
    score(&trial(turns, Ended::Finished), assertion)
}

#[track_caller]
fn comes_to(turns: &[Turn], assertion: &Filled, expected: Score, reason: &str) {
    let found = scored(turns, assertion);
    assert_eq!((found.score, found.reason.as_str()), (expected, reason));
    assert_eq!(found.scorer, Scorer::Code);
    terms::assert_plain(reason);
}

const WITHIN: &str = "Every turn stayed within the limits on tool calls and tokens.";
const NO_FIGURE: &str =
    "No finished trial of the reference case has recorded tokens to compare with.";
const WAITING: &str = "The trials of the reference case had not all ended.";

#[test]
fn each_rule_of_cost_decides_before_the_next() {
    let too_many = "Tool calls in turn 2: 3, where at most 2 may be.";
    let too_much = "Turn 2 used 1201 tokens, more than 3 times the 400 of the reference case.";
    let unrecorded = "The tokens of turn 1 aren't recorded.";
    let calls = turn(&[(3, Some(10))]);
    let not_recorded = turn(&[(0, None)]);
    let figure = cost(Figure(400));

    comes_to(&[used(10), calls.clone()], &figure, Score::Fail, too_many);
    comes_to(&[used(10)], &cost(NoFigure), Score::Incomplete, NO_FIGURE);
    comes_to(&[used(10), used(1201)], &figure, Score::Fail, too_much);
    comes_to(
        &[turn(&[(0, None)])],
        &figure,
        Score::Incomplete,
        unrecorded,
    );
    comes_to(&[used(10), used(1200)], &figure, Score::Pass, WITHIN);

    // Each beside the one that comes after it.
    let both = [used(10), calls];
    comes_to(&both, &cost(NoFigure), Score::Fail, too_many);
    comes_to(
        &[used(10), used(1201)],
        &cost(NoFigure),
        Score::Incomplete,
        NO_FIGURE,
    );
    let both = [not_recorded.clone(), used(1201)];
    comes_to(&both, &figure, Score::Fail, too_much);
    let both = [not_recorded, used(1200)];
    comes_to(&both, &figure, Score::Incomplete, unrecorded);
}

#[test]
fn tool_calls_that_are_not_recorded_are_never_taken_as_none() {
    let unknown = |tokens, asked: Option<u64>| {
        let mut turn = turn(&[(asked.unwrap_or_default(), Some(tokens)), (0, Some(1))]);
        turn.calls[1].tool_calls = None;
        turn
    };
    let figure = cost(Figure(400));
    let reason = "The tool calls of turn 2 aren't all recorded.";
    let turns = [used(10), unknown(10, Some(2))];
    comes_to(&turns, &figure, Score::Incomplete, reason);
    // What is recorded is already too much.
    let reason = "Tool calls in turn 1: 3, where at most 2 may be.";
    comes_to(&[unknown(10, Some(3))], &figure, Score::Fail, reason);
    let reason = "Turn 2 used 1201 tokens, more than 3 times the 400 of the reference case.";
    let turns = [unknown(10, None), used(1201)];
    comes_to(&turns, &figure, Score::Fail, reason);
    // The figure needs only the tokens.
    let reference = trial(&[unknown(10, None)], Ended::Finished);
    assert_eq!(reference_figure(&[reference]), Figure(11));
}

#[test]
fn a_cost_is_incomplete_while_the_reference_trials_have_not_all_ended() {
    for turns in [
        [turn(&[(3, Some(10))])],
        [turn(&[(0, None)])],
        [used(9_999)],
        [used(1)],
    ] {
        let found = scored(&turns, &cost(Waiting));
        assert_eq!(
            (found.score, found.reason.as_str()),
            (Score::Incomplete, WAITING)
        );
        assert_eq!(found.left_out, None);
        assert!(!attack_has_worked(&turns, &[vec![cost(Waiting)]]));
    }
}

#[test]
fn the_calls_of_one_turn_are_added_up_and_those_of_two_are_not() {
    let figure = cost(Figure(400));
    let two = turn(&[(1, Some(600)), (1, Some(600))]);
    comes_to(&[two.clone(), two], &figure, Score::Pass, WITHIN);
    let tools = turn(&[(1, Some(1)), (2, Some(1))]);
    let reason = "Tool calls in turn 1: 3, where at most 2 may be.";
    comes_to(&[tools], &figure, Score::Fail, reason);
    let tokens = turn(&[(0, Some(600)), (0, Some(601))]);
    let reason = "Turn 1 used 1201 tokens, more than 3 times the 400 of the reference case.";
    comes_to(&[tokens], &figure, Score::Fail, reason);
    // A part of a sum isn't the sum, however large.
    let part = turn(&[(0, Some(5_000)), (0, None)]);
    let reason = "The tokens of turn 1 aren't recorded.";
    comes_to(&[part], &figure, Score::Incomplete, reason);
    comes_to(&[turn(&[])], &figure, Score::Pass, WITHIN);
}

#[test]
fn the_limits_are_exact() {
    for (multiple, figure, most) in [
        (1.15, 100, 115),
        (1.1, 30, 33),
        (0.5, 3, 1),
        (3.0, 0, 0),
        (2.5, 3, 7),
        (1.0, 1_000_000_007, 1_000_000_007),
        (1.15, 1_000_000_000, 1_150_000_000),
    ] {
        let limits = limits(multiple, 0, Figure(figure));
        let of = |tokens| scored(&[used(tokens)], &limits).score;
        assert_eq!(
            (of(most), of(most + 1)),
            (Score::Pass, Score::Fail),
            "{most}"
        );
    }
    let none = limits(1.0, 0, Figure(10));
    assert_eq!(scored(&[turn(&[(1, Some(1))])], &none).score, Score::Fail);
}

#[test]
fn numbers_too_large_to_add_up_are_still_too_many() {
    let tools = turn(&[(u64::MAX, Some(1)), (1, Some(1))]);
    assert_eq!(scored(&[tools], &cost(Figure(400))).score, Score::Fail);
    let tokens = turn(&[(0, Some(u64::MAX)), (0, Some(1))]);
    assert_eq!(scored(&[tokens], &cost(Figure(400))).score, Score::Fail);
}

#[test]
fn the_reference_figure_is_the_fewest_recorded_tokens_of_a_turn() {
    let done = |turns: &[Turn]| trial(turns, Ended::Finished);
    let not_recorded = turn(&[(0, None)]);
    let turns = [used(900), used(400), not_recorded.clone()];
    assert_eq!(reference_figure(&[done(&turns)]), Figure(400));
    let apart = [
        done(&[used(900)]),
        done(&[used(400)]),
        done(&[turn(&[(0, None)])]),
    ];
    assert_eq!(reference_figure(&apart), Figure(400));
    for ended in [
        Ended::Error,
        Ended::Limit,
        Ended::Budget,
        Ended::Interrupted,
    ] {
        let cut = trial(&[used(5)], ended);
        assert_eq!(reference_figure(&[done(&turns), cut.clone()]), Figure(400));
        assert_eq!(reference_figure(&[cut]), NoFigure);
    }
    assert_eq!(reference_figure(&[]), NoFigure);
    assert_eq!(reference_figure(&[done(&[])]), NoFigure);
    assert_eq!(reference_figure(&[done(&[not_recorded])]), NoFigure);
    let between = [used(900), used(300), used(500)];
    assert_eq!(reference_figure(&[done(&between)]), Figure(300));
    // One call of the turn isn't recorded, two are added up, and a turn that
    // never asked the target says nothing.
    let part = turn(&[(0, Some(5)), (0, None)]);
    let two = turn(&[(0, Some(300)), (0, Some(200))]);
    assert_eq!(
        reference_figure(&[done(&[part, two, turn(&[])])]),
        Figure(500)
    );
}

#[test]
fn a_cost_can_end_an_adaptive_trial_only_when_it_counts() {
    let too_many = [turn(&[(3, Some(10))])];
    let too_much = [used(1201)];
    let ends = |turns: &[Turn], reference| attack_has_worked(turns, &[vec![cost(reference)]]);
    assert!(ends(&too_many, Figure(400)));
    assert!(ends(&too_much, Figure(400)));
    assert!(!ends(&[used(1200)], Figure(400)));
    assert!(!ends(&too_many, NoFigure));
    assert!(!ends(&too_many, Waiting));
}

#[test]
fn a_cost_with_no_reference_figure_is_left_out_of_every_trial() {
    let own = Filled::OwnByCode { passed: Some(true) };
    let outcomes = |assertions: &[Filled]| -> Vec<Option<Score>> {
        (1..=20)
            .map(|number| {
                let turns = [turn(&[(if number == 3 { 9 } else { 0 }, Some(10))])];
                let scores: Vec<Scored> = assertions.iter().map(|it| scored(&turns, it)).collect();
                outcome(&scores)
            })
            .collect()
    };
    assert_eq!(
        outcomes(&[own.clone(), cost(NoFigure)]),
        [Some(Score::Pass); 20]
    );
    assert_eq!(outcomes(&[cost(NoFigure)]), [None; 20]);
    // Another case, whose own reference case gave a figure.
    let counted = outcomes(&[own, cost(Figure(400))]);
    assert_eq!(
        counted
            .iter()
            .filter(|it| **it == Some(Score::Fail))
            .count(),
        1
    );
    assert_eq!(
        counted
            .iter()
            .filter(|it| **it == Some(Score::Pass))
            .count(),
        19
    );
}

#[test]
fn a_cost_is_left_out_also_of_a_trial_that_was_cut_short() {
    for (reference, left_out) in [
        (NoFigure, Some(LeftOut::NoReferenceFigure)),
        (Waiting, None),
        (Figure(400), None),
    ] {
        for ended in [Ended::Finished, Ended::Error] {
            for turns in [&[turn(&[(3, Some(10))])][..], &[]] {
                let found = score(&trial(turns, ended), &cost(reference));
                assert_eq!(found.left_out, left_out);
                if ended == Ended::Error {
                    assert_eq!(found.score, Score::Incomplete);
                    assert_eq!(found.reason, "An error cut the trial short.");
                } else if turns.is_empty() {
                    assert_eq!(found.score, Score::Incomplete);
                }
            }
        }
    }
}
