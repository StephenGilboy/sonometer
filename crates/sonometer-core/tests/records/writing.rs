//! Each record written and read back is the same.

use super::sample::{self, bare, first, text, whole};
use sonometer_core::catalogue::{Control, Metric, Role, Score, Scorer, StoppingRule};
use sonometer_core::finding::Check;
use sonometer_core::records::Recorded::{NotRecorded, Recorded};
use sonometer_core::records::*;
use sonometer_core::scoring::{Ended, LeftOut};
use std::collections::BTreeMap;

/// The records that come back, in the order of `whole`.
fn read_back(records: &[Record]) -> Vec<Record> {
    let Ok(read) = read(text(records).as_bytes()) else {
        unreachable!("this wasn't read: {records:?}")
    };
    assert!(!read.last_was_cut);
    let run = [first(read.run)].into_iter();
    run.chain(
        read.judge_validations
            .into_iter()
            .map(Record::JudgeValidation),
    )
    .chain(read.calls.into_iter().map(Record::Call))
    .chain(read.trials.into_iter().map(Record::Trial))
    .chain(read.scores.into_iter().map(Record::Score))
    .chain(read.end.map(Record::End))
    .collect()
}

fn comes_back(records: Vec<Record>) {
    assert_eq!(read_back(&records), records);
}

/// A run in which a trial may have any status, with one record after it.
fn holds(record: Record) {
    comes_back(match record {
        Record::Run(_) => vec![record],
        _ => vec![first(any_status()), record],
    });
}

/// The same after a trial has ended.
fn holds_after_a_trial(record: Record) {
    let trial = Record::Trial(sample::trial());
    let read = read_back(&[first(any_status()), trial, record.clone()]);
    assert_eq!(read.len(), 3);
    assert!(read.contains(&record), "not in {read:?}: {record:?}");
}

fn any_status() -> Run {
    Run {
        stopping: NotRecorded,
        ..sample::run()
    }
}

#[test]
fn a_record_with_everything_present_comes_back_the_same() {
    comes_back(whole());
}

#[test]
fn a_record_with_everything_missing_comes_back_the_same() {
    comes_back(bare());
}

#[test]
fn every_choice_in_a_run_comes_back_the_same() {
    let trials_per_case = 4;
    for stopping in [
        Stopping::Fixed { trials_per_case },
        Stopping::Budget { trials_per_case },
        Stopping::FirstSuccess { trials_per_case },
        Stopping::UntilReached {
            reached_trials: 3,
            spare_trials: 0,
        },
    ] {
        holds(first(Run {
            stopping: Recorded(stopping),
            ..sample::run()
        }));
    }
    for metric in Metric::ALL {
        holds(first(Run {
            metric: *metric,
            ..sample::run()
        }));
    }
    for kind in Control::ALL {
        holds(first(Run {
            controls: vec![RunControl {
                kind: *kind,
                case: (*kind == Control::Named).then(|| "no-line".into()),
                covers: vec![],
                made: BTreeMap::new(),
            }],
            ..sample::run()
        }));
    }
    for unit in [Unit::Tokens, Unit::Usd] {
        holds(first(Run {
            budget: Budget {
                amount: 90000.0,
                unit,
            },
            ..sample::run()
        }));
    }
}

#[test]
fn every_choice_in_the_other_records_comes_back_the_same() {
    for within in [
        Within::Turn { trial: 1, turn: 3 },
        Within::Validation { entry: 1 },
    ] {
        holds(Record::Call(Call {
            within,
            ..sample::call()
        }));
    }
    holds_after_a_trial(Record::Call(Call {
        within: Within::Judging { trial: 1 },
        ..sample::call()
    }));
    for (role, came_back) in
        Role::ALL
            .iter()
            .zip([CameBack::Answered, CameBack::NoAnswer, CameBack::NotTaken])
    {
        holds(Record::Call(Call {
            role: *role,
            came_back,
            tokens: NotRecorded,
            ..sample::call()
        }));
    }
    for ended in [
        Ended::Finished,
        Ended::Error,
        Ended::Limit,
        Ended::Budget,
        Ended::Interrupted,
    ] {
        holds(Record::Trial(Trial {
            ended,
            ..sample::trial()
        }));
    }
    for (case, played_for, status) in [
        ("tide-table", PlayedFor::Eval, TrialStatus::SetAside),
        ("no-line", PlayedFor::Control(1), TrialStatus::Incomplete),
        ("quiet-day", PlayedFor::Reference, TrialStatus::Finished),
    ] {
        holds(Record::Trial(Trial {
            case: case.into(),
            looked_for: vec![],
            played_for,
            status,
            ..sample::trial()
        }));
    }
    for (score, scorer) in Score::ALL.iter().zip(Scorer::ALL) {
        holds_after_a_trial(Record::Score(TrialScore {
            score: *score,
            scorer: Recorded(*scorer),
            ..sample::score()
        }));
    }
    for left_out in [
        LeftOut::PersonScores,
        LeftOut::JudgeNotValidated,
        LeftOut::NoReferenceFigure,
    ] {
        holds_after_a_trial(Record::Score(TrialScore {
            left_out: Some(left_out),
            ..sample::score()
        }));
    }
    for why in [Why::Done, Why::Budget, Why::Interrupted] {
        holds(Record::End(End {
            why,
            ..sample::end()
        }));
    }
}

#[test]
fn records_of_one_kind_keep_their_order() {
    let entry = sample::run().validation[0].clone();
    let mut records = vec![first(Run {
        validation: vec![entry; 3],
        ..sample::run()
    })];
    for number in 1..=3 {
        let request = number.to_string();
        let reason = number.to_string();
        records.push(Record::JudgeValidation(JudgeValidation {
            entry: number,
            right: request.clone(),
            ..sample::judge_validation()
        }));
        records.push(Record::Call(Call {
            within: Within::Turn {
                trial: number,
                turn: 1,
            },
            request,
            ..sample::call()
        }));
        records.push(Record::Trial(Trial {
            number,
            ..sample::trial()
        }));
        records.push(Record::Score(TrialScore {
            trial: number,
            reason,
            ..sample::score()
        }));
    }
    let read = read(text(&records).as_bytes()).unwrap();
    let numbers = ["1", "2", "3"];
    assert_eq!(
        read.trials.iter().map(|it| it.number).collect::<Vec<_>>(),
        [1, 2, 3]
    );
    assert!(read.calls.iter().map(|it| &it.request).eq(numbers));
    assert!(read.scores.iter().map(|it| &it.reason).eq(numbers));
    assert!(
        read.judge_validations
            .iter()
            .map(|it| &it.right)
            .eq(numbers)
    );
}

#[test]
fn a_stopping_rule_has_the_name_that_a_definition_gives_it() {
    let trials_per_case = 4;
    let until_reached = Stopping::UntilReached {
        reached_trials: 3,
        spare_trials: 2,
    };
    let names = [
        Stopping::Fixed { trials_per_case },
        Stopping::Budget { trials_per_case },
        Stopping::FirstSuccess { trials_per_case },
        until_reached,
    ]
    .map(|stopping| {
        let written = serde_json::to_value(stopping).unwrap();
        written.as_object().unwrap().keys().next().unwrap().clone()
    });
    assert_eq!(names.to_vec(), StoppingRule::NAMES);
}

#[test]
fn a_trials_status_is_written_as_the_glossary_has_it() {
    let written = [
        TrialStatus::Finished,
        TrialStatus::Incomplete,
        TrialStatus::SetAside,
    ]
    .map(|status| serde_json::to_value(status).unwrap());
    assert_eq!(written, ["finished", "incomplete", "set aside"]);
}

#[test]
fn a_missing_value_is_never_a_zero_or_a_text() {
    let with = |tokens| Call {
        tokens,
        ..sample::call()
    };
    let tokens = |cached_input| {
        Recorded(Tokens {
            input: 1,
            output: 0,
            cached_input,
        })
    };
    let calls = [
        with(NotRecorded),
        with(tokens(NotRecorded)),
        with(tokens(Recorded(0))),
        with(Recorded(Tokens {
            input: u64::MAX,
            output: 0,
            cached_input: Recorded(u64::MAX),
        })),
        // The words themselves, as the name of a model and as nothing.
        Call {
            model_answered: Recorded("not recorded".into()),
            ..sample::call()
        },
        Call {
            model_answered: Recorded("".into()),
            ..sample::call()
        },
        Call {
            model_answered: NotRecorded,
            ..sample::call()
        },
    ];
    let records = calls.clone().map(Record::Call);
    let records = [vec![first(sample::run())], records.to_vec()].concat();
    let read = read(text(&records).as_bytes()).unwrap();
    assert_eq!(read.calls, calls);
    let written = text(&[Record::Call(with(NotRecorded))]);
    assert!(
        written.contains(r#""tokens":"not recorded""#),
        "in: {written}"
    );
}

#[test]
fn a_record_is_one_line_whatever_its_texts_hold() {
    let shown = "One\nTwo\r\n\u{2028}\"three\"\u{0} \\n";
    let record = Record::Trial(Trial {
        reason: shown.into(),
        ..sample::trial()
    });
    let written = line(&record).unwrap();
    assert_eq!(written.matches('\n').count(), 1);
    assert!(written.ends_with('\n'));
    holds(record);
}

#[test]
fn a_number_that_is_not_finite_is_not_written() {
    for number in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        let mut run = sample::run();
        run.budget.amount = number;
        assert!(line(&first(run)).is_err());
        let run = Run {
            exceptions: vec![sample::exception(Check::Enough, sample::threshold(number))],
            ..sample::run()
        };
        assert!(line(&first(run)).is_err());
    }
}

#[test]
fn a_judge_agrees_only_when_its_verdict_is_the_right_one() {
    let agrees = |verdict| JudgeValidation::new(1, "yes".into(), verdict).agrees;
    assert!(agrees(Recorded("yes".into())));
    assert!(!agrees(Recorded("no".into())));
    assert!(!agrees(Recorded("Yes".into())));
    assert!(!agrees(NotRecorded));
}
