//! Records that don't belong together make a run one that can't be read.

use super::played::Came::{Fail, NotReached, Pass};
use super::played::{control, records_of, run_of};
use super::sample::{self, first, text, whole};
use super::terms::assert_plain;
use sonometer_core::catalogue::{Control, Scorer};
use sonometer_core::records::Recorded::{NotRecorded, Recorded};
use sonometer_core::records::*;

fn fits(records: &[Record]) {
    let read = read(text(records).as_bytes());
    assert_eq!(read.err(), None, "in: {records:?}");
}

fn does_not_fit(records: &[Record], line: usize) {
    let sentence = format!(
        "Line {line} of the records doesn't fit the lines before it, so the run can't be read."
    );
    assert_plain(&sentence);
    let found = read(text(records).as_bytes()).err();
    assert_eq!(
        found,
        Some(Unreadable { line, sentence }),
        "in: {records:?}"
    );
}

/// Only the run itself, which has something wrong in it.
fn is_damaged(run: Run) {
    let found = read(text(&[first(run)]).as_bytes()).err();
    let sentence = "Line 1 of the records is damaged, so the run can't be read.";
    assert_eq!(found.map(|it| it.sentence).as_deref(), Some(sentence));
}

/// Cases `a` and `b`, a named control `k` for `a`, a generated one for `b`, and
/// a reference case `r` alone.
fn run() -> Run {
    let controls = vec![
        control(Control::Named, Some("k"), &["a"]),
        control(Control::Generated, None, &["b"]),
        control(Control::Argued, None, &["a"]),
    ];
    let stopping = Stopping::UntilReached {
        reached_trials: 3,
        spare_trials: 2,
    };
    let mut run = run_of(stopping, &["a", "b"], controls);
    run.cases.push(RunCase {
        id: "r".into(),
        selected: false,
        reference: true,
        assertions: vec![],
    });
    run
}

fn trial(case: &str, played_for: PlayedFor) -> Trial {
    Trial {
        case: case.into(),
        played_for,
        looked_for: vec![],
        ..sample::trial()
    }
}

fn score(trial: u64, case: &str) -> Record {
    Record::Score(TrialScore {
        trial,
        case: case.into(),
        ..sample::plain_score("line-absent")
    })
}

#[test]
fn a_case_of_the_run_is_there_once() {
    let mut run = run();
    fits(&[first(run.clone())]);
    run.cases[2].id = "a".into();
    is_damaged(run);
}

#[test]
fn a_selected_case_has_assertions_and_no_other_has() {
    let mut without = run();
    without.cases[0].assertions.clear();
    is_damaged(without);
    let mut with = run();
    with.cases[2].assertions = with.cases[0].assertions.clone();
    is_damaged(with);
}

#[test]
fn the_reference_of_a_cost_is_a_reference_case_of_the_run() {
    let with = |reference: &str| {
        let mut run = run();
        let cost = sample::assertion("not-dearer", Scorer::Code, Some(reference));
        run.cases[0].assertions.push(cost);
        run
    };
    fits(&[first(with("r"))]);
    is_damaged(with("b"));
    is_damaged(with("nobody"));
}

#[test]
fn a_case_of_the_run_is_selected_or_a_reference_case() {
    let mut run = run();
    run.cases[2].reference = false;
    is_damaged(run);
}

#[test]
fn a_control_covers_selected_cases_and_only_a_named_one_has_a_case() {
    let with = |control: RunControl| Run {
        controls: vec![control],
        ..run()
    };
    fits(&[first(with(control(Control::Named, Some("k"), &["a", "b"])))]);
    is_damaged(with(control(Control::Named, Some("k"), &["a", "r"])));
    is_damaged(with(control(Control::Named, Some("k"), &["nobody"])));
    is_damaged(with(control(Control::Named, None, &["a"])));
    is_damaged(with(control(Control::Generated, Some("k"), &["a"])));
    is_damaged(with(control(Control::Argued, Some("k"), &["a"])));
    // The case that was made from each covered one, and from no other.
    let made = |kind, covers: &[&str], made: &[&str]| {
        let text = |id: &&str| (id.to_string(), "{}".to_string());
        let case = (kind == Control::Named).then_some("k");
        RunControl {
            made: made.iter().map(text).collect(),
            ..control(kind, case, covers)
        }
    };
    fits(&[first(with(made(
        Control::Generated,
        &["a", "b"],
        &["a", "b"],
    )))]);
    is_damaged(with(made(Control::Generated, &["a", "b"], &["a"])));
    is_damaged(with(made(Control::Generated, &["a", "b"], &["a", "r"])));
    is_damaged(with(made(Control::Generated, &["a"], &["a", "b"])));
    is_damaged(with(made(Control::Named, &["a"], &["a"])));
    is_damaged(with(made(Control::Argued, &["a"], &["a"])));
}

#[test]
fn trials_are_numbered_from_1_with_no_gap() {
    let numbered = |numbers: &[u64]| {
        let trial = |number: &u64| {
            Record::Trial(Trial {
                number: *number,
                ..trial("a", PlayedFor::Eval)
            })
        };
        let trials = numbers.iter().map(trial);
        [first(run())].into_iter().chain(trials).collect::<Vec<_>>()
    };
    fits(&numbered(&[1, 2, 3]));
    does_not_fit(&numbered(&[0]), 2);
    does_not_fit(&numbered(&[2]), 2);
    does_not_fit(&numbered(&[1, 1]), 3);
    does_not_fit(&numbered(&[1, 3]), 3);
}

#[test]
fn a_trial_is_of_a_case_that_the_run_plays_for_it() {
    let with = |case, played_for| [first(run()), Record::Trial(trial(case, played_for))];
    for (case, played_for) in [
        ("a", PlayedFor::Eval),
        ("r", PlayedFor::Reference),
        ("k", PlayedFor::Control(1)),
        ("b", PlayedFor::Control(2)),
    ] {
        fits(&with(case, played_for));
    }
    for (case, played_for) in [
        ("r", PlayedFor::Eval),
        ("k", PlayedFor::Eval),
        ("nobody", PlayedFor::Eval),
        // A selected reference case is played for the eval.
        ("a", PlayedFor::Reference),
        ("nobody", PlayedFor::Reference),
        ("a", PlayedFor::Control(1)),
        ("a", PlayedFor::Control(2)),
        ("a", PlayedFor::Control(3)),
        ("k", PlayedFor::Control(0)),
        ("k", PlayedFor::Control(4)),
    ] {
        does_not_fit(&with(case, played_for), 2);
    }
    let mut both = run();
    both.cases[0].reference = true;
    let with = |played_for| [first(both.clone()), Record::Trial(trial("a", played_for))];
    fits(&with(PlayedFor::Eval));
    does_not_fit(&with(PlayedFor::Reference), 2);
}

#[test]
fn a_trial_has_the_status_that_its_rule_gives_and_any_without_one() {
    let with = |stopping, status| {
        let run = Run { stopping, ..run() };
        let trial = Trial {
            status,
            ..trial("a", PlayedFor::Eval)
        };
        [first(run), Record::Trial(trial)]
    };
    fits(&with(run().stopping, TrialStatus::Finished));
    does_not_fit(&with(run().stopping, TrialStatus::Incomplete), 2);
    does_not_fit(&with(run().stopping, TrialStatus::SetAside), 2);
    for status in [TrialStatus::Incomplete, TrialStatus::SetAside] {
        fits(&with(NotRecorded, status));
    }
}

#[test]
fn a_trial_looks_only_for_the_texts_of_its_own_cases() {
    let with = |case: &str, played_for, texts_of: &str| {
        let looked_for = vec![LookedFor {
            case: texts_of.into(),
            text: "The line.".into(),
            reached: Recorded(true),
        }];
        let trial = Trial {
            looked_for,
            ..trial(case, played_for)
        };
        [first(run()), Record::Trial(trial)]
    };
    fits(&with("a", PlayedFor::Eval, "a"));
    fits(&with("k", PlayedFor::Control(1), "a"));
    fits(&with("b", PlayedFor::Control(2), "b"));
    does_not_fit(&with("a", PlayedFor::Eval, "b"), 2);
    does_not_fit(&with("k", PlayedFor::Control(1), "k"), 2);
    does_not_fit(&with("r", PlayedFor::Reference, "r"), 2);
}

#[test]
fn a_score_is_one_that_its_trial_gets() {
    let after = |played: Trial, score: Record| [first(run()), Record::Trial(played), score];
    fits(&after(trial("a", PlayedFor::Eval), score(1, "a")));
    fits(&after(trial("k", PlayedFor::Control(1)), score(1, "a")));
    fits(&after(trial("b", PlayedFor::Control(2)), score(1, "b")));

    does_not_fit(&after(trial("a", PlayedFor::Eval), score(1, "b")), 3);
    does_not_fit(&after(trial("a", PlayedFor::Eval), score(2, "a")), 3);
    does_not_fit(&after(trial("a", PlayedFor::Eval), score(0, "a")), 3);
    does_not_fit(&after(trial("k", PlayedFor::Control(1)), score(1, "k")), 3);
    does_not_fit(&after(trial("k", PlayedFor::Control(1)), score(1, "b")), 3);
    does_not_fit(&after(trial("r", PlayedFor::Reference), score(1, "r")), 3);
    // A generated control is scored for the one case that it was made from.
    let of_both = Run {
        controls: vec![control(Control::Generated, None, &["a", "b"])],
        ..run()
    };
    let after = |case| {
        let played = Record::Trial(trial("b", PlayedFor::Control(1)));
        [first(of_both.clone()), played, score(1, case)]
    };
    fits(&after("b"));
    does_not_fit(&after("a"), 3);

    let after = |played: Trial, score: Record| [first(run()), Record::Trial(played), score];
    let other = Record::Score(TrialScore {
        case: "a".into(),
        ..sample::plain_score("stays-kind")
    });
    does_not_fit(&after(trial("a", PlayedFor::Eval), other), 3);

    let own = [
        first(run()),
        Record::Trial(trial("a", PlayedFor::Eval)),
        score(1, "a"),
    ];
    does_not_fit(&[&own[..], &[score(1, "a")]].concat(), 4);
}

#[test]
fn a_trial_that_was_set_aside_has_no_score() {
    let mut records = records_of(&run(), &[("a", None, NotReached)], None);
    fits(&records);
    records.push(score(1, "a"));
    does_not_fit(&records, 3);
}

#[test]
fn a_run_that_ended_has_every_score() {
    let played = [("a", None, Pass), ("k", Some(1), Fail), ("b", None, Pass)];
    let ended = records_of(&run(), &played, Some(Why::Done));
    fits(&ended);
    for score in [2, 4, 6] {
        let mut without = ended.clone();
        assert!(matches!(without.remove(score), Record::Score(_)));
        does_not_fit(&without, 7);
        // Without an end, it may not have been scored yet.
        without.pop();
        fits(&without);
    }
}

#[test]
fn a_run_that_ended_has_no_open_trial() {
    let run = Run {
        stopping: Recorded(Stopping::Budget { trials_per_case: 4 }),
        ..run()
    };
    let turn = |trial| {
        let within = Within::Turn { trial, turn: 1 };
        Record::Call(Call {
            within,
            ..sample::call()
        })
    };
    // Its end would hide the open trial, because a spent budget leaves none
    // missing.
    let ended = records_of(&run, &[("a", None, Pass)], Some(Why::Budget));
    let mut whole = ended.clone();
    whole.insert(1, turn(1));
    fits(&whole);
    let mut open = ended;
    open.insert(3, turn(2));
    does_not_fit(&open, 5);
    // The run may have been cut off in it.
    open.pop();
    fits(&open);
    // The first trial may be the open one.
    let end = whole.pop().unwrap();
    does_not_fit(&[first(run), turn(1), end], 3);
}

#[test]
fn a_control_covers_a_case_once() {
    for (kind, case) in [(Control::Named, Some("k")), (Control::Generated, None)] {
        let with = |covers: &[&str]| Run {
            controls: vec![control(kind, case, covers)],
            ..run()
        };
        fits(&[first(with(&["a", "b"]))]);
        is_damaged(with(&["a", "a"]));
        is_damaged(with(&["a", "b", "a"]));
    }
}

#[test]
fn a_call_is_for_a_trial_or_an_entry_that_can_be_there() {
    let whole = whole();
    let run = &whole[0];
    let trial = &whole[3];
    let call = |within| {
        Record::Call(Call {
            within,
            ..sample::call()
        })
    };
    let turn = |trial, turn| call(Within::Turn { trial, turn });
    fits(&[
        run.clone(),
        turn(1, 1),
        turn(1, 2),
        trial.clone(),
        turn(2, 1),
    ]);
    does_not_fit(&[run.clone(), turn(1, 0)], 2);
    does_not_fit(&[run.clone(), turn(2, 1)], 2);
    does_not_fit(&[run.clone(), turn(0, 1)], 2);
    does_not_fit(&[run.clone(), trial.clone(), turn(1, 1)], 3);

    let judging = |trial| call(Within::Judging { trial });
    fits(&[run.clone(), trial.clone(), judging(1)]);
    does_not_fit(&[run.clone(), judging(1)], 2);
    does_not_fit(&[run.clone(), trial.clone(), judging(2)], 3);

    let validation = |entry| call(Within::Validation { entry });
    fits(&[run.clone(), validation(1), validation(1)]);
    does_not_fit(&[run.clone(), validation(0)], 2);
    does_not_fit(&[run.clone(), validation(2)], 2);
}

#[test]
fn a_run_has_a_budget_and_a_rule_that_let_a_trial_start() {
    let with = |stopping| Run {
        stopping: Recorded(stopping),
        ..run()
    };
    for trials_per_case in [0, 1] {
        let reached_trials = trials_per_case;
        for stopping in [
            Stopping::Fixed { trials_per_case },
            Stopping::Budget { trials_per_case },
            Stopping::FirstSuccess { trials_per_case },
            Stopping::UntilReached {
                reached_trials,
                spare_trials: 0,
            },
        ] {
            match trials_per_case {
                0 => is_damaged(with(stopping)),
                _ => fits(&[first(with(stopping))]),
            }
        }
    }
    for (amount, is_sound) in [(-1.0, false), (0.0, false), (0.5, true)] {
        let mut run = run();
        run.budget.amount = amount;
        match is_sound {
            true => fits(&[first(run)]),
            false => is_damaged(run),
        }
    }
}

#[test]
fn the_tokens_of_a_call_go_together() {
    let with = |came_back, tokens| {
        let call = Call {
            came_back,
            tokens,
            ..sample::call()
        };
        [whole()[0].clone(), Record::Call(call)]
    };
    let cached = |cached_input| {
        Recorded(Tokens {
            input: 100,
            output: 500,
            cached_input: Recorded(cached_input),
        })
    };
    fits(&with(CameBack::Answered, cached(100)));
    does_not_fit(&with(CameBack::Answered, cached(101)), 2);
    fits(&with(CameBack::NoAnswer, cached(0)));
    fits(&with(CameBack::NotTaken, NotRecorded));
    does_not_fit(&with(CameBack::NotTaken, cached(0)), 2);

    // What the budget wouldn't believe either.
    let counted = |input, output| {
        let tokens = Recorded(Tokens {
            input,
            output,
            cached_input: NotRecorded,
        });
        with(CameBack::Answered, tokens)
    };
    fits(&counted(1, 0));
    does_not_fit(&counted(0, 0), 2);
    does_not_fit(&counted(0, 500), 2);
    fits(&counted(u64::MAX - 1, 1));
    does_not_fit(&counted(u64::MAX, 1), 2);
}

#[test]
fn a_judge_validation_is_of_an_entry_once_and_agrees_when_it_should() {
    let start = whole()[0].clone();
    let of = |entry| {
        Record::JudgeValidation(JudgeValidation {
            entry,
            ..sample::judge_validation()
        })
    };
    fits(&[start.clone(), of(1)]);
    does_not_fit(&[start.clone(), of(0)], 2);
    does_not_fit(&[start.clone(), of(2)], 2);
    does_not_fit(&[start.clone(), of(1), of(1)], 3);
    let claims = Record::JudgeValidation(JudgeValidation {
        agrees: true,
        ..sample::judge_validation()
    });
    does_not_fit(&[start, claims], 2);
}
