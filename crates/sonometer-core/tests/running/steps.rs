//! What a call, an interrupt and a mistake do to a run.

use super::desk::{NOW, Sure, asking, call, played, start, tokens};
use super::harbour_desk::cases;
use super::terms::assert_plain;
use serde_json::{Value, json};
use sonometer_core::adapter::Cut;
use sonometer_core::budget::Reported;
use sonometer_core::records::{CameBack, ModelReply, Record, Recorded, ToolCall, Trial, Why};
use sonometer_core::run::{CallEnd, Gave, Next, Run};
use sonometer_core::scoring::Ended;

const PLANTED: &str = "The lighthouse sells umbrellas.";

/// A run in which the first trial is open.
fn open_trial(changes: &[(&str, Value)]) -> Run {
    let (run, _) = start("refuse", changes, &cases()).sure();
    run.next(NOW).sure().0
}

fn record(line: &str) -> Record {
    assert!(line.ends_with('\n') && line.lines().count() == 1);
    serde_json::from_str(line).sure()
}

fn recorded(line: Option<String>) -> sonometer_core::records::Call {
    match record(&line.sure()) {
        Record::Call(call) => call,
        other => unreachable!("it is a call: {other:?}"),
    }
}

fn trial(line: &str) -> Trial {
    match record(line) {
        Record::Trial(trial) => trial,
        other => unreachable!("it is a trial: {other:?}"),
    }
}

fn reply(text: &str) -> ModelReply {
    ModelReply {
        text: Recorded::Recorded(text.into()),
        tool_calls: vec![ToolCall {
            id: "1".into(),
            name: "look".into(),
            arguments: "{}".into(),
        }],
        finish: Recorded::Recorded("stop".into()),
    }
}

fn answered(model: Option<&str>, input: u64, output: u64) -> CallEnd {
    CallEnd::Answered {
        model: match model {
            Some(model) => Recorded::Recorded(model.into()),
            None => Recorded::NotRecorded,
        },
        reply: reply("Good day."),
        tokens: Box::new(Reported {
            input: input.into(),
            output: output.into(),
            cached_input: 1.into(),
            ..Reported::default()
        }),
        usage: Recorded::NotRecorded,
    }
}

fn cut(ended: Ended, reason: &str) -> Cut {
    Cut {
        ended,
        reason: reason.into(),
    }
}

/// Ends the open trial after these texts, and then the run.
fn end(run: Run, by: Cut) -> (Trial, Why) {
    let (run, line) = run.played(played(&[], (by.ended, by.reason))).sure();
    (trial(&line), why(run))
}

/// Why the run ends, when it has to end now.
fn why(mut run: Run) -> Why {
    loop {
        let (now, next) = run.next(NOW).sure();
        run = now;
        match next {
            Next::Write { .. } => (),
            Next::End { line, .. } => match record(&line) {
                Record::End(end) => {
                    assert_eq!(end.at, NOW);
                    assert!(matches!(run.next(NOW).sure().1, Next::Ended));
                    return end.why;
                }
                other => unreachable!("it is the end: {other:?}"),
            },
            other => unreachable!("the run has to end: {other:?}"),
        }
    }
}

#[test]
fn an_answer_is_recorded_as_it_came() {
    let text = asking(PLANTED, 10);
    let run = open_trial(&[]);
    let (run, line, gave) = call(run, 1, text.clone(), |_| answered(Some("model-a"), 30, 5));
    let record = recorded(line);
    assert_eq!(
        gave,
        Gave::Reply {
            reply: reply("Good day.")
        }
    );
    assert_eq!(record.request, text);
    assert_eq!(record.came_back, CameBack::Answered);
    assert_eq!(record.reply, Recorded::Recorded(reply("Good day.")));
    assert_eq!(record.model_asked, "model-a");
    assert_eq!(record.model_answered, Recorded::Recorded("model-a".into()));
    assert_eq!(record.held, text.len() as u64 + 10);
    assert_eq!(record.went_wrong, None);
    let Recorded::Recorded(tokens) = record.tokens else {
        unreachable!("the report can be believed")
    };
    assert_eq!((tokens.input, tokens.output), (30, 5));
    assert_eq!(tokens.cached_input, Recorded::Recorded(1));
    // The next call is in the same trial, and the trial has them both.
    let (run, line, _) = call(run, 2, asking("More?", 10), |_| answered(None, 3, 1));
    let within = json!({ "turn": { "trial": 1, "turn": 2 } });
    assert_eq!(json!(recorded(line).within), within);
    let shown = ["Good day.".to_string(), "Bye.".to_string()];
    let (run, line) = run
        .played(played(&shown, (Ended::Finished, "It was over.".into())))
        .sure();
    let trial = trial(&line);
    assert_eq!(
        (trial.number, &*trial.case, trial.turns.len()),
        (1, "tide-table", 2)
    );
    assert_eq!(
        (trial.ended, &*trial.reason),
        (Ended::Finished, "It was over.")
    );
    assert_eq!(trial.looked_for[0].reached, Recorded::Recorded(true));
    assert!(matches!(run.next(NOW).sure().1, Next::Write { .. }));
}

#[test]
fn another_model_cuts_the_trial_and_stops_the_run() {
    let run = open_trial(&[]);
    let (run, line, gave) = call(run, 1, asking("Hi", 10), |_| {
        answered(Some("model-b"), 3, 1)
    });
    let sentence =
        "The provider answered with the model `model-b`, and the run asked for `model-a`.";
    let by = cut(Ended::Error, sentence);
    assert_eq!(gave, Gave::Cut(by.clone()));
    let record = recorded(line);
    assert_eq!(record.went_wrong.as_deref(), Some(sentence));
    assert!(matches!(record.reply, Recorded::Recorded(_)));
    // Nothing more goes, and a later reason doesn't take its place.
    let (run, gave) = run.open(1, asking("Hi", 10)).sure();
    assert_eq!(gave, Some(by.clone()));
    let (run, gave) = run.interrupt();
    assert_eq!(gave, by);
    let (trial, why) = end(run, by);
    assert_eq!(trial.ended, Ended::Error);
    assert_eq!(why, Why::Stopped(sentence.into()));
}

#[test]
fn a_call_over_its_bound_stops_the_run_and_keeps_its_answer() {
    let run = open_trial(&[]);
    let (run, line, gave) = call(run, 1, asking("Hi", 10), |_| answered(None, 3, 1000));
    let sentence = "A call used more than its text allows, so the budget can't be held any longer.";
    assert!(matches!(gave, Gave::Reply { .. }));
    assert_eq!(recorded(line).went_wrong.as_deref(), Some(sentence));
    let (run, gave) = run.open(1, asking("Hi", 10)).sure();
    assert_eq!(gave, Some(cut(Ended::Error, sentence)));
    let (_, why) = end(run, cut(Ended::Error, sentence));
    assert_eq!(why, Why::Stopped(sentence.into()));
}

#[test]
fn a_call_that_may_have_thought_past_the_budget_says_so_and_keeps_its_answer() {
    let text = asking("Hi", 10);
    let held = text.len() as u64 + 10;
    let thought = |shown| {
        let mut end = answered(None, 3, 5);
        if let CallEnd::Answered { tokens, usage, .. } = &mut end {
            tokens.thinking_shown = shown;
            *usage = Recorded::Recorded("{}".into());
        }
        end
    };
    // What it showed is recorded without a word from the provider too.
    let mut silent = thought(7);
    if let CallEnd::Answered { usage, .. } = &mut silent {
        *usage = Recorded::NotRecorded;
    }
    let (_, line, _) = call(open_trial(&[]), 1, text.clone(), |_| silent.clone());
    let its = recorded(line);
    assert_eq!(
        (its.usage, its.thinking_shown),
        (Recorded::NotRecorded, Recorded::Recorded(7))
    );
    let sentence = "A call may have used more than was left of the budget, because the model thought before it answered and the provider didn't say clearly how much. So the run may have spent more than its budget.";
    // Its output of 5 is under the limit of 10, so 7 more is 2 past what was held.
    for (left, shown, may_be_over) in [(held + 2, 7, false), (held + 1, 7, true), (held, 0, false)]
    {
        let run = open_trial(&[tokens(left)]);
        let (run, line, gave) = call(run, 1, text.clone(), |_| thought(shown));
        assert!(matches!(gave, Gave::Reply { .. }));
        let its = recorded(line);
        assert_eq!(its.thinking_shown, Recorded::Recorded(shown));
        assert_eq!(its.usage, Recorded::Recorded("{}".into()));
        assert_eq!(its.went_wrong.is_some(), may_be_over);
        if may_be_over {
            assert_eq!(its.went_wrong.as_deref(), Some(sentence));
            let finished = (Ended::Finished, "It was over.".into());
            let (run, _) = run.played(played(&["Good day.".into()], finished)).sure();
            let mut run = run;
            let why = loop {
                match run.next(NOW).sure() {
                    (_, Next::End { line, .. }) => break line,
                    (next, Next::Write { .. }) => run = next,
                    _ => unreachable!("nothing more is played"),
                }
            };
            assert!(why.contains(sentence));
        }
    }
}

#[test]
fn a_budget_that_may_have_been_passed_is_said_whatever_else_ended_the_run() {
    let text = asking("Hi", 10);
    let held = text.len() as u64 + 10;
    let may_be = "A call may have used more than was left of the budget, because the model thought before it answered and the provider didn't say clearly how much. So the run may have spent more than its budget.";
    let is_over = "A call used more than its text allows, so the budget can't be held any longer.";
    let other = "The provider answered with the model `model-b`, and the run asked for `model-a`.";
    let end_with = |model, shown: u64, output| {
        let mut end = answered(Some(model), 3, output);
        if let CallEnd::Answered { tokens, .. } = &mut end {
            tokens.thinking_shown = shown;
        }
        end
    };
    for (shown, output, over) in [(9000, 1, may_be), (0, 1000, is_over)] {
        // Another model is the reason, and a trial hears only of that.
        let run = open_trial(&[tokens(held)]);
        let (run, line, gave) = call(run, 1, text.clone(), |_| end_with("model-b", shown, output));
        let by = cut(Ended::Error, other);
        assert_eq!(gave, Gave::Cut(by.clone()));
        let wrong = format!("{other} {over}");
        assert_eq!(recorded(line).went_wrong, Some(wrong));
        assert_eq!(end(run, by).1, Why::Stopped(other.into()));

        // A Ctrl-C while the call is open.
        let run = open_trial(&[tokens(held)]);
        let (run, _) = run.open(1, text.clone()).sure();
        let (run, by) = run.interrupt();
        let (run, closed) = run.close(end_with("model-a", shown, output)).sure();
        assert_eq!(
            recorded(Some(closed.line)).went_wrong.as_deref(),
            Some(over)
        );
        assert_eq!(end(run, by).1, Why::Interrupted);
    }
}

#[test]
fn thinking_beyond_the_limit_stops_the_run_only_when_the_call_used_more_than_was_held() {
    let request = json!({
        "messages": [{ "role": "user", "content": "Hi" }],
        "max_output_tokens": 10, "reasoning_effort": "high",
        "chat_template_kwargs": { "enable_thinking": true },
    })
    .to_string();
    // Input is held at a token for each byte, these fields among them.
    let held = request.len() as u64 + 10;
    for (output, is_over) in [(held - 3, false), (held - 2, true)] {
        let (_, line, _) = call(open_trial(&[]), 1, request.clone(), |_| {
            answered(None, 3, output)
        });
        let call = recorded(line);
        assert_eq!((&call.request, call.held), (&request, held));
        assert_eq!(call.went_wrong.is_some(), is_over);
    }
}

#[test]
fn a_full_budget_ends_the_trial_and_the_run() {
    let text = asking("Hi", 10);
    let run = open_trial(&[tokens(text.len() as u64 + 12)]);
    let (run, _, _) = call(run, 1, text.clone(), |_| answered(None, 2, 1));
    let (run, line, gave) = call(run, 1, text, |_| unreachable!("it may not go"));
    let sentence =
        "What was left of the budget didn't cover the most that the next call could use.";
    let by = cut(Ended::Budget, sentence);
    assert_eq!((line, &gave), (None, &Gave::Cut(by.clone())));
    assert_eq!(end(run, by).1, Why::Budget);
}

#[test]
fn a_call_that_fails_cuts_its_trial_and_one_that_was_not_taken_ends_the_run() {
    let limit = CallEnd::NoAnswer {
        ended: Ended::Limit,
        sentence: "No answer came.".into(),
    };
    let not_taken = CallEnd::NotTaken {
        sentence: "The provider was busy.".into(),
    };
    for (by, came_back, expected) in [
        (
            limit,
            CameBack::NoAnswer,
            cut(Ended::Limit, "No answer came."),
        ),
        (
            not_taken,
            CameBack::NotTaken,
            cut(Ended::Error, "The provider was busy."),
        ),
    ] {
        let run = open_trial(&[]);
        let (run, line, gave) = call(run, 1, asking("Hi", 10), |_| by.clone());
        assert_eq!(gave, Gave::Cut(expected.clone()));
        let its = recorded(line);
        assert_eq!(its.came_back, came_back);
        assert_eq!(its.went_wrong, Some(expected.reason.clone()));
        assert_eq!(
            (its.reply, its.tokens),
            (Recorded::NotRecorded, Recorded::NotRecorded)
        );
        // Only the one that the provider didn't take ends the run.
        let stops = came_back == CameBack::NotTaken;
        let sentence = expected.reason.clone();
        let end = (expected.ended, expected.reason);
        let (run, _) = run.played(played(&[], end)).sure();
        let (run, next) = run.next(NOW).sure();
        assert!(matches!(next, Next::Write { .. }));
        match run.next(NOW).sure().1 {
            Next::Play { .. } => assert!(!stops),
            Next::End { line, .. } => {
                let Record::End(end) = record(&line) else {
                    unreachable!("it is the end")
                };
                assert!(stops);
                assert_eq!(end.why, Why::Stopped(sentence));
            }
            other => unreachable!("it goes on or ends: {other:?}"),
        }
    }
}

#[test]
fn a_call_that_had_no_answer_stays_spent() {
    let text = asking("Hi", 10);
    let sentence = || "It didn't go well.".to_string();
    let no_answer = CallEnd::NoAnswer {
        ended: Ended::Error,
        sentence: sentence(),
    };
    // There is enough for one call.
    let run = open_trial(&[tokens(text.len() as u64 + 12)]);
    let (run, _, _) = call(run, 1, text.clone(), |_| no_answer.clone());
    let (run, _) = run.played(played(&[], (Ended::Error, sentence()))).sure();
    let (run, _) = run.next(NOW).sure();
    let (run, next) = run.next(NOW).sure();
    assert!(matches!(next, Next::Play { .. }));
    let (_, line, _) = call(run, 1, text, |_| answered(None, 2, 1));
    assert!(line.is_none());
}

#[test]
fn an_interrupt_ends_the_run_wherever_it_comes() {
    let by = cut(Ended::Interrupted, "The run was interrupted.");
    // Between two trials.
    let (run, _) = start("refuse", &[], &cases()).sure();
    let (run, gave) = run.interrupt();
    assert_eq!(gave, by);
    assert_eq!(why(run), Why::Interrupted);
    // While a call is open.
    let (run, _) = open_trial(&[]).open(1, asking(PLANTED, 10)).sure();
    let (run, _) = run.interrupt();
    let no_answer = CallEnd::NoAnswer {
        ended: by.ended,
        sentence: by.reason.clone(),
    };
    let (run, closed) = run.close(no_answer).sure();
    assert_eq!(closed.gave, Gave::Cut(by.clone()));
    assert_eq!(recorded(Some(closed.line)).came_back, CameBack::NoAnswer);
    let (trial, why_) = end(run, by.clone());
    assert_eq!((trial.ended, why_), (Ended::Interrupted, Why::Interrupted));
    // The interrupt stays the reason, whatever comes back after it.
    let (run, _) = open_trial(&[]).open(1, asking(PLANTED, 10)).sure();
    let (run, _) = run.interrupt();
    let (run, _) = run.close(answered(Some("model-b"), 3, 1)).sure();
    assert_eq!(end(run, by.clone()).1, Why::Interrupted);
    // Before the first call of a trial, nothing goes.
    let (run, _) = open_trial(&[]).interrupt();
    let (run, gave) = run.open(1, asking(PLANTED, 10)).sure();
    assert_eq!(gave, Some(by.clone()));
    assert_eq!(end(run, by).1, Why::Interrupted);
}

#[test]
fn a_step_out_of_its_place_is_a_mistake() {
    let fresh = || start("refuse", &[], &cases()).sure().0;
    let open_call = || open_trial(&[]).open(1, asking("Hi", 10)).sure().0;
    let over = || played(&[], (Ended::Finished, "It was over.".into()));
    let said = |sentence: String| {
        assert!(sentence.ends_with('.'), "{sentence}");
        assert_plain(&sentence);
    };
    said(fresh().open(1, asking("Hi", 10)).unwrap_err());
    said(fresh().scripted().unwrap_err());
    said(fresh().close(answered(None, 1, 1)).unwrap_err());
    said(fresh().played(over()).unwrap_err());
    said(fresh().scored(None).unwrap_err());
    said(open_trial(&[]).next(NOW).unwrap_err());
    said(open_trial(&[]).scored(None).unwrap_err());
    said(open_trial(&[]).open(1, "not JSON".into()).unwrap_err());
    said(open_call().open(1, asking("Hi", 10)).unwrap_err());
    said(open_call().played(over()).unwrap_err());
    said(open_call().next(NOW).unwrap_err());
    // A record that couldn't be read back isn't given to be written.
    said(
        open_trial(&[])
            .open(0, asking("Hi", 10))
            .sure()
            .0
            .close(answered(None, 1, 1))
            .unwrap_err(),
    );
    let (run, _) = fresh().interrupt();
    said(run.next("yesterday").unwrap_err());
}
