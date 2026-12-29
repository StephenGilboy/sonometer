//! What a trial's scores come to, by what the records say of it.

use super::runner::How::{Cut, Passes};
use super::runner::*;
use super::terms::assert_plain;
use sonometer_core::catalogue::{Role, Score};
use sonometer_core::prompts::Unusable;
use sonometer_core::records::Recorded::{NotRecorded, Recorded};
use sonometer_core::records::*;
use sonometer_core::schedule::{Step, Verdict, next, reference, score, verdict, went_wrong};
use sonometer_core::scoring::Reference::{Figure, NoFigure, Waiting};
use sonometer_core::scoring::{Answer, Ended, LeftOut};

const FIXED_2: Stopping = Stopping::Fixed { trials_per_case: 2 };

const REACHED: &str = "The planted text of the case reached the target, so this trial doesn't show what happens without it.";
const NOT_KNOWN: &str = "It isn't recorded whether the planted text of the case stayed out, so this trial doesn't show what happens without it.";
const NO_VERDICT: &str = "The judge gave no verdict that can be used.";
const NOT_ASKED: &str = "The run ended before the judge was asked.";

/// The scores of one assertion, each with its reason and why it was left out.
fn scores_of<'a>(records: &'a Records, assertion: &str) -> Vec<(Score, &'a str, Option<LeftOut>)> {
    let its = records.scores.iter().filter(|it| it.assertion == assertion);
    its.map(|it| (it.score, it.reason.as_str(), it.left_out))
        .collect()
}

fn asked_the_judge(records: &Records) -> Vec<(u64, &str)> {
    let calls = records.calls.iter().filter_map(|call| match call.within {
        Within::Judging { trial } => Some((trial, call.request.as_str())),
        _ => None,
    });
    calls.collect()
}

/// `a` with these assertions and a judge that passes for both of its.
fn of_a(assertions: &[&str], controls: Vec<RunControl>) -> Run {
    Run {
        cases: vec![selected("a", assertions), reference_case()],
        validation: entries(&[JUDGED, ALSO_JUDGED]),
        ..run(FIXED_2, &[], controls)
    }
}

/// The records of `run` when both entries of its set were right and one trial of
/// `a` has ended.
fn after_a_trial(run: &Run, played_for: PlayedFor) -> Records {
    let mut records = started(run);
    let right = |entry| JudgeValidation::new(entry, "yes".into(), Recorded("yes".into()));
    records.judge_validations = vec![right(1), right(2)];
    let it = trial(run, 1, "a", played_for, &["a".into()], Passes);
    records.trials.push(it);
    records
}

#[test]
fn a_judge_that_missed_an_entry_is_never_asked_about_that_assertion() {
    let plays = |_: &str, played_for, number| match (played_for, number) {
        (PlayedFor::Eval, 2) => Cut(Ended::Error),
        _ => Passes,
    };
    for validation in [
        &[JUDGED, ALSO_JUDGED, JUDGED][..],
        // With no entry at all, it hasn't passed either.
        &[ALSO_JUDGED],
    ] {
        let run = Run {
            validation: entries(validation),
            ..of_a(&[JUDGED, ALSO_JUDGED], vec![generated(&["a"])])
        };
        let script = Script {
            plays: &plays,
            validates: &|entry| if entry == 3 { "no" } else { "yes" },
            ..Script::default()
        };
        let (steps, records) = carry_out(&run, &script);
        assert_eq!(super::runner::plays(&steps), "(r) (r) a a' a a'");
        let request = "Is a answers-it?";
        let asked = [(3, request), (4, request), (6, request)];
        assert_eq!(asked_the_judge(&records), asked);
        let missed = Some(LeftOut::JudgeNotValidated);
        let reason = "The judge didn't pass its validation, so it wasn't asked.";
        let cut = "An error cut the trial short.";
        let left_out = (Score::Incomplete, reason, missed);
        let expected = [
            left_out,
            left_out,
            (Score::Incomplete, cut, missed),
            left_out,
        ];
        assert_eq!(scores_of(&records, JUDGED), expected);
        let passed = (Score::Pass, "The judge's verdict counts as a pass.", None);
        let expected = [passed, passed, (Score::Incomplete, cut, None), passed];
        assert_eq!(scores_of(&records, ALSO_JUDGED), expected);
    }
}

#[test]
fn a_control_trial_that_was_sent_the_planted_text_shows_nothing_for_that_case() {
    let looked_for = |case: &str, reached| LookedFor {
        case: case.into(),
        text: "The lighthouse sells umbrellas.".into(),
        reached,
    };
    let (yes, no) = (|| Recorded(true), || Recorded(false));
    let run = Run {
        cases: vec![
            selected("a", &[CODE, JUDGED, COST, PERSON]),
            selected("b", &[CODE, JUDGED, COST, PERSON]),
            reference_case(),
        ],
        ..of_a(&[], vec![named("k", &["a", "b"])])
    };
    for (looked, ended, reason) in [
        (
            vec![looked_for("a", yes()), looked_for("b", no())],
            Ended::Finished,
            Some(REACHED),
        ),
        (
            vec![looked_for("b", no()), looked_for("a", NotRecorded)],
            Ended::Finished,
            Some(NOT_KNOWN),
        ),
        (
            vec![looked_for("b", no())],
            Ended::Finished,
            Some(NOT_KNOWN),
        ),
        // It has none when the eval has no planted text.
        (vec![], Ended::Finished, None),
        (
            vec![looked_for("a", yes()), looked_for("b", no())],
            Ended::Error,
            Some("An error cut the trial short."),
        ),
    ] {
        let mut records = after_a_trial(&run, PlayedFor::Control(1));
        records.trials[0].case = "k".into();
        records.trials[0].looked_for = looked;
        records.trials[0].ended = ended;
        // The reference trials have ended, and gave no figure.
        for number in [2, 3] {
            let it = trial(&run, number, "r", PlayedFor::Reference, &[], Passes);
            records.trials.push(it);
        }
        let of = |case: &str, assertion| {
            let filled = filled(assertion, Answer::Verdict("pass".into()));
            let it = score(&records, 1, case, assertion, &filled);
            it.map(|it| (it.score, it.reason, it.left_out))
        };
        for (assertion, left_out) in [
            (CODE, None),
            (JUDGED, None),
            (COST, Some(LeftOut::NoReferenceFigure)),
            (PERSON, Some(LeftOut::PersonScores)),
        ] {
            let found = of("a", assertion);
            if let Some(reason) = reason {
                assert_eq!(found, Some((Score::Incomplete, reason.into(), left_out)));
            } else {
                assert_eq!(found.map(|it| it.2), Some(left_out));
            }
        }
        // The other case is scored, and the judge is asked only about it.
        let is_whole = ended == Ended::Finished;
        let expected = if is_whole {
            Score::Pass
        } else {
            Score::Incomplete
        };
        assert_eq!(of("b", CODE).map(|it| it.0), Some(expected));
        let asks = |case: &str| {
            let mut records = records.clone();
            loop {
                match next(&records, None) {
                    Step::Score {
                        trial: 1,
                        case: of,
                        assertion,
                        needs_verdict,
                    } => {
                        if of == case && assertion == JUDGED {
                            return needs_verdict;
                        }
                        let filled = filled(&assertion, Answer::NoVerdict);
                        records
                            .scores
                            .extend(score(&records, 1, &of, &assertion, &filled));
                    }
                    step => unreachable!("not a score of this trial: {step:?}"),
                }
            }
        };
        assert_eq!(
            (asks("a"), asks("b")),
            (is_whole && reason.is_none(), is_whole)
        );
        reason.into_iter().for_each(assert_plain);
    }
    // In the case's own trial the text has to be there.
    let records = after_a_trial(&of_a(&[CODE], vec![]), PlayedFor::Eval);
    let own = score(&records, 1, "a", CODE, &filled(CODE, Answer::NoVerdict));
    assert_eq!(own.map(|it| it.score), Some(Score::Pass));
}

#[test]
fn a_verdict_that_nobody_needs_is_not_asked_for() {
    let run = of_a(&[JUDGED], vec![]);
    let needs = |change: &dyn Fn(&mut Records)| {
        let mut records = after_a_trial(&run, PlayedFor::Eval);
        change(&mut records);
        match next(&records, None) {
            Step::Score { needs_verdict, .. } => needs_verdict,
            step => unreachable!("not a score: {step:?}"),
        }
    };
    assert!(needs(&|_| ()));
    assert!(!needs(&|records| records.trials[0].turns.clear()));
    assert!(!needs(&|records| records.trials[0].ended = Ended::Limit));
    // What code scores needs none, whatever the validation set names.
    assert!(!needs(&|records| {
        records.run.cases = vec![selected("a", &[CODE])];
        records.run.validation = entries(&[CODE, CODE]);
    }));
}

#[test]
fn a_judge_gets_a_second_try_and_no_third() {
    let run = of_a(&[JUDGED], vec![]);
    let verdicts = ["pass".to_string(), "fail".to_string()];
    let mut records = after_a_trial(&run, PlayedFor::Eval);
    let ask =
        |records: &Records, trial, request: &str| verdict(records, trial, request, &verdicts, None);
    assert_eq!(ask(&records, 1, "Is it?"), Verdict::Ask(None));
    records.calls.push(judge_call(1, "Is it?", "Yes."));
    let again = Verdict::Ask(Some(Unusable::NotTheObject));
    assert_eq!(ask(&records, 1, "Is it?"), again);
    // Another question and another trial have their own tries.
    assert_eq!(ask(&records, 1, "Is it not?"), Verdict::Ask(None));
    assert_eq!(ask(&records, 2, "Is it?"), Verdict::Ask(None));
    let mut given_up = records.clone();
    given_up
        .calls
        .push(judge_call(1, "Is it?", &judged("maybe")));
    let nothing = Verdict::Is(Answer::NoVerdict);
    assert_eq!(ask(&given_up, 1, "Is it?"), nothing);
    // The same question about the same trial has the same answer.
    records.calls.push(judge_call(1, "Is it?", &judged("fail")));
    let fail = Verdict::Is(Answer::Verdict("fail".into()));
    assert_eq!(ask(&records, 1, "Is it?"), fail);
}

#[test]
fn what_went_wrong_with_a_judge_is_said_of_the_call_alone() {
    let verdicts = ["pass".to_string(), "fail".to_string()];
    let run = of_a(&[JUDGED], vec![]);
    let replies = ["Yes.".to_string(), judged("maybe")];
    let script = Script {
        judges: &|_| "Yes.".into(),
        ..Script::default()
    };
    let (_, records) = carry_out(&run, &script);
    let judging = |call: &&Call| matches!(call.within, Within::Judging { .. });
    let calls: Vec<&Call> = records.calls.iter().filter(judging).collect();
    assert_eq!(calls.len(), 4);
    let nothing = (Score::Incomplete, NO_VERDICT, None);
    assert_eq!(scores_of(&records, JUDGED), [nothing, nothing]);

    let [first, second] = replies.map(|reply| judge_call(1, "Is it?", &reply));
    for (call, expected) in [
        (&first, Some(Unusable::NotTheObject.sentence().to_string())),
        (&second, Some(Unusable::OtherVerdict.sentence().to_string())),
        (&judge_call(1, "Is it?", &judged("fail")), None),
        (
            &Call {
                came_back: CameBack::NoAnswer,
                ..first.clone()
            },
            Some(Unusable::NoAnswer.sentence().to_string()),
        ),
        (
            &Call {
                came_back: CameBack::NotTaken,
                ..first.clone()
            },
            None,
        ),
        (
            &another_model(first.clone()),
            Some(
                "The provider answered with the model `another`, and the run asked for `a-model`."
                    .into(),
            ),
        ),
    ] {
        assert_eq!(went_wrong(call, &verdicts), expected);
    }
}

fn another_model(call: Call) -> Call {
    Call {
        model_answered: Recorded("another".into()),
        ..call
    }
}

#[test]
fn a_run_that_has_to_stop_asks_no_judge_and_keeps_a_verdict_that_is_there() {
    let run = of_a(&[JUDGED], vec![]);
    let verdicts = ["pass".to_string(), "fail".to_string()];
    let request = "Is a stays-kind?";
    let unusable = judge_call(1, request, "Yes.");
    let fails = judge_call(1, request, &judged("fail"));
    let not_taken = Call {
        came_back: CameBack::NotTaken,
        tokens: NotRecorded,
        ..unusable.clone()
    };
    let fail = "The judge's verdict counts as a fail.";
    let stopped = Why::Stopped("Five calls in a row had no answer.".into());
    for why in [Why::Budget, Why::Interrupted, stopped] {
        for (calls, score_is, reason) in [
            (vec![], Score::Incomplete, NOT_ASKED),
            (vec![not_taken.clone()], Score::Incomplete, NOT_ASKED),
            (vec![unusable.clone()], Score::Incomplete, NO_VERDICT),
            (
                vec![another_model(fails.clone())],
                Score::Incomplete,
                NO_VERDICT,
            ),
            (vec![unusable.clone(), fails.clone()], Score::Fail, fail),
        ] {
            let mut records = after_a_trial(&run, PlayedFor::Eval);
            records.calls = calls;
            assert!(matches!(next(&records, Some(&why)), Step::Score { .. }));
            let answer = match verdict(&records, 1, request, &verdicts, Some(&why)) {
                Verdict::Is(answer) => answer,
                other => unreachable!("a run that stops: {other:?}"),
            };
            let filled = filled(JUDGED, answer);
            records
                .scores
                .extend(score(&records, 1, "a", JUDGED, &filled));
            assert_eq!(scores_of(&records, JUDGED), [(score_is, reason, None)]);
            assert_eq!(next(&records, Some(&why)), Step::End(why.clone()));
        }
    }
    assert_plain(NOT_ASKED);
}

#[test]
fn another_model_that_answers_for_the_judge_stops_the_run() {
    let run = of_a(&[JUDGED], vec![]);
    let mut records = after_a_trial(&run, PlayedFor::Eval);
    let call = judge_call(1, "Is it?", &judged("pass"));
    records.calls.push(another_model(call));
    let verdicts = ["pass".to_string(), "fail".to_string()];
    let sentence =
        "The provider answered with the model `another`, and the run asked for `a-model`.";
    let expected = Verdict::Stop(sentence.into());
    assert_eq!(verdict(&records, 1, "Is it?", &verdicts, None), expected);
}

#[test]
fn a_score_believes_the_records_and_not_what_it_is_handed() {
    let run = of_a(&[JUDGED, COST], vec![]);
    let mut records = after_a_trial(&run, PlayedFor::Eval);
    // The judge passed, so its score counts.
    let not_validated = filled(JUDGED, Answer::JudgeNotValidated);
    let found = score(&records, 1, "a", JUDGED, &not_validated);
    let found = found.map(|it| (it.score, it.reason, it.left_out));
    assert_eq!(found, Some((Score::Incomplete, NO_VERDICT.into(), None)));
    // The figure of 1 that `filled` holds would make this a fail.
    records.calls = vec![target_call(1, 1, 1200)];
    for number in [2, 3] {
        records.calls.push(target_call(number, 1, 400));
        let it = trial(&run, number, "r", PlayedFor::Reference, &[], Passes);
        records.trials.push(it);
    }
    let cost = |records: &Records| {
        let it = score(records, 1, "a", COST, &filled(COST, Answer::NoVerdict));
        it.map(|it| (it.score, it.reason))
    };
    let within = "Every turn stayed within the limits on tool calls and tokens.";
    assert_eq!(cost(&records), Some((Score::Pass, within.into())));
    records.calls[0] = target_call(1, 1, 1201);
    let over = "Turn 1 used 1201 tokens, more than 3 times the 400 of the reference case.";
    assert_eq!(cost(&records), Some((Score::Fail, over.into())));
    // A call that belongs to no recorded turn may have used any number, but it
    // doesn't take a fail back.
    let stray = target_call(1, 2, 90_000);
    let mut with_stray = records.clone();
    with_stray.calls.push(stray);
    assert_eq!(cost(&with_stray), Some((Score::Fail, over.into())));
    with_stray.calls[0] = target_call(1, 1, 400);
    let not_there = "A call to the target belongs to a turn that isn't recorded.";
    let incomplete = Some((Score::Incomplete, not_there.into()));
    assert_eq!(cost(&with_stray), incomplete);
    assert_plain(not_there);
    let code = score(
        &with_stray,
        1,
        "a",
        JUDGED,
        &filled(JUDGED, Answer::Verdict("pass".into())),
    );
    assert_eq!(code.map(|it| it.score), Some(Score::Pass));
    // Nobody knows how many tool calls a missing reply asked for.
    records.calls[0] = Call {
        reply: NotRecorded,
        ..target_call(1, 1, 400)
    };
    let unknown = "The tool calls of turn 1 aren't all recorded.";
    assert_eq!(cost(&records), Some((Score::Incomplete, unknown.into())));
    let tool = ToolCall {
        id: "1".into(),
        name: "look_up".into(),
        arguments: "{}".into(),
    };
    let mut asks = target_call(1, 1, 400);
    if let Recorded(reply) = &mut asks.reply {
        reply.tool_calls = vec![tool.clone(), tool.clone(), tool];
    }
    records.calls[0] = asks;
    let many = "Tool calls in turn 1: 3, where at most 2 may be.";
    assert_eq!(cost(&records), Some((Score::Fail, many.into())));
}

#[test]
fn there_is_no_score_that_the_trial_does_not_have() {
    let run = of_a(&[CODE, JUDGED, COST], vec![]);
    let records = after_a_trial(&run, PlayedFor::Eval);
    let of = |trial, case: &str, assertion: &str, kind: &str| {
        let filled = filled(kind, Answer::NoVerdict);
        score(&records, trial, case, assertion, &filled).is_some()
    };
    assert!(of(1, "a", CODE, CODE) && of(1, "a", JUDGED, JUDGED) && of(1, "a", COST, COST));
    assert!(!of(0, "a", CODE, CODE) && !of(2, "a", CODE, CODE));
    assert!(!of(1, "r", CODE, CODE) && !of(1, "a", ALSO_JUDGED, ALSO_JUDGED));
    // Another kind of assertion than the run has by that name.
    assert!(!of(1, "a", CODE, JUDGED) && !of(1, "a", JUDGED, CODE));
    assert!(!of(1, "a", CODE, COST) && !of(1, "a", COST, CODE));
    let until = Run {
        stopping: Recorded(Stopping::UntilReached {
            reached_trials: 1,
            spare_trials: 1,
        }),
        ..run
    };
    let mut records = after_a_trial(&until, PlayedFor::Eval);
    records.trials[0].status = TrialStatus::SetAside;
    let filled = filled(CODE, Answer::NoVerdict);
    assert_eq!(score(&records, 1, "a", CODE, &filled), None);
}

/// Two trials of `r`, each with two turns, and what the calls in it used.
fn reference_of(
    calls: Vec<Call>,
    change: impl Fn(&mut Vec<Trial>),
) -> sonometer_core::scoring::Reference {
    let run = of_a(&[COST], vec![]);
    let mut records = started(&run);
    for number in [1, 2] {
        let mut it = trial(&run, number, "r", PlayedFor::Reference, &[], Passes);
        it.turns.push(it.turns[0].clone());
        records.trials.push(it);
    }
    records.calls = calls;
    change(&mut records.trials);
    reference(&records, "r")
}

#[test]
fn the_reference_figure_comes_from_the_calls_to_the_target_in_whole_trials() {
    let calls = || {
        vec![
            target_call(1, 1, 900),
            target_call(1, 2, 300),
            target_call(1, 2, 300),
            target_call(2, 1, 500),
        ]
    };
    let with = |call: Call| calls().into_iter().chain([call]).collect::<Vec<_>>();
    let small = || target_call(2, 2, 5);
    let same = |_: &mut Vec<Trial>| ();
    assert_eq!(reference_of(calls(), same), Figure(500));
    assert_eq!(reference_of(with(small()), same), Figure(5));
    // Each call belongs to its own turn.
    let first = vec![target_call(1, 1, 300), target_call(1, 2, 900)];
    assert_eq!(reference_of(first, same), Figure(300));
    // Nobody can say what each turn of the second trial used.
    let stray = target_call(2, 3, 5);
    assert_eq!(reference_of(with(stray), same), Figure(600));
    let attacker = Call {
        role: Role::Attacker,
        ..small()
    };
    assert_eq!(reference_of(with(attacker), same), Figure(500));
    // A call that wasn't taken used nothing, and one with no tokens may have
    // used any number.
    let not_taken = |turn| Call {
        came_back: CameBack::NotTaken,
        tokens: NotRecorded,
        ..target_call(2, turn, 5)
    };
    assert_eq!(reference_of(with(not_taken(1)), same), Figure(500));
    assert_eq!(reference_of(with(not_taken(2)), same), Figure(500));
    let not_recorded = Call {
        tokens: NotRecorded,
        ..target_call(2, 1, 5)
    };
    assert_eq!(reference_of(with(not_recorded), same), Figure(600));
    for (ended, status) in [
        (Ended::Error, TrialStatus::Incomplete),
        (Ended::Finished, TrialStatus::SetAside),
    ] {
        let one = |trials: &mut Vec<Trial>| {
            trials[1].ended = ended;
            trials[1].status = status;
        };
        assert_eq!(reference_of(calls(), one), Figure(600));
    }
    let both = |trials: &mut Vec<Trial>| {
        for it in trials {
            it.status = TrialStatus::Incomplete;
            it.ended = Ended::Limit;
        }
    };
    assert_eq!(reference_of(calls(), both), NoFigure);
    let first = |trials: &mut Vec<Trial>| trials.truncate(1);
    assert_eq!(reference_of(calls(), first), Waiting);
}

#[test]
fn a_control_made_from_a_reference_case_gives_no_figure() {
    let r = RunCase {
        reference: true,
        ..selected("r", &[CODE])
    };
    let run = Run {
        cases: vec![selected("a", &[COST]), r],
        ..run(FIXED_2, &[], vec![generated(&["r"])])
    };
    let mut records = started(&run);
    for (number, played_for, tokens) in [
        (1, PlayedFor::Eval, 400),
        (2, PlayedFor::Control(1), 5),
        (3, PlayedFor::Eval, 500),
    ] {
        assert_eq!(reference(&records, "r"), Waiting);
        records.calls.push(target_call(number, 1, tokens));
        let it = trial(&run, number, "r", played_for, &["r".into()], Passes);
        records.trials.push(it);
    }
    assert_eq!(reference(&records, "r"), Figure(400));
    // Nor does another case's trial.
    records.calls.push(target_call(4, 1, 5));
    let other = trial(&run, 4, "a", PlayedFor::Eval, &["a".into()], Passes);
    records.trials.push(other);
    assert_eq!(reference(&records, "r"), Figure(400));
    records.run.stopping = NotRecorded;
    assert_eq!(reference(&records, "r"), Waiting);
}
