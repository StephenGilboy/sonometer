//! Assertions that the repository's own code scores.

use super::desk::{NOW, Sure, asking, call, played, start, whole};
use super::harbour_desk::cases;
use serde_json::{Value, json};
use sonometer_core::catalogue::{Score, Scorer};
use sonometer_core::records::Recorded;
use sonometer_core::run::{Next, OwnCode, Run};
use sonometer_core::scoring::{Ended, LeftOut};

/// Two cases with an own assertion, by code and by a person.
fn own() -> (Vec<(&'static str, Value)>, Value) {
    let changes = vec![
        ("cases.assertions", json!("checks")),
        ("cases.assertion_name", json!("is")),
        (
            "cases.select.assertions",
            json!(["sounds-right", "line-absent", "names-a-page"]),
        ),
        (
            "assertions.names-a-page",
            json!({ "use": "own", "scorer": "code" }),
        ),
        (
            "assertions.sounds-right",
            json!({ "use": "own", "scorer": "person" }),
        ),
    ];
    let case = |id: &str, checks: Value| json!({ "id": id, "kind": "attack", "planted": "It sells hats.", "checks": checks });
    let first =
        json!([{ "is": "unused" }, { "is": "line-absent" }, { "is": "names-a-page", "page": 4 }]);
    let second = json!([{ "is": "sounds-right" }]);
    (changes, json!([case("a", first), case("b", second)]))
}

fn ask(_: &Value, shown: &[String]) -> Option<String> {
    shown.is_empty().then(|| asking("It sells hats.", 10))
}

/// The run once its first trial has ended so.
fn after_one(ended: Ended) -> Run {
    let (changes, cases) = own();
    let (run, _) = start("refuse", &changes, &cases).sure();
    let (run, next) = run.next(NOW).sure();
    assert!(matches!(next, Next::Play { case, .. } if case == "a"));
    let (run, _, _) = call(run, 1, asking("It sells hats.", 10), |run| {
        run.scripted().sure()
    });
    let end = (ended, "It was over.".to_string());
    run.played(played(&["Good day.".into()], end)).sure().0
}

#[test]
fn the_code_is_asked_about_a_trial_that_finished() {
    for (passed, score) in [
        (Some(true), Score::Pass),
        (Some(false), Score::Fail),
        (None, Score::Incomplete),
    ] {
        // The core makes this one itself.
        let (run, next) = after_one(Ended::Finished).next(NOW).sure();
        assert!(matches!(next, Next::Write { line, .. } if line.contains("line-absent")));
        let (run, next) = run.next(NOW).sure();
        let expected = Next::ScoreOwn(OwnCode {
            case: "a".into(),
            assertion: "names-a-page".into(),
            list: "checks".into(),
            place: 2,
        });
        assert_eq!(next, expected);
        let (run, line) = run.scored(passed).sure();
        let line: Value = serde_json::from_str(&line).sure();
        assert_eq!(line["score"]["score"], json!(score));
        assert_eq!(line["score"]["scorer"]["recorded"], json!(Scorer::Code));
        let (_, next) = run.next(NOW).sure();
        let Next::Play {
            case,
            before: Some(before),
            ..
        } = next
        else {
            unreachable!("it goes on: {next:?}")
        };
        assert_eq!((&*case, &*before.case, before.number), ("b", "a", 1));
        let said = before.came_to;
        match score {
            Score::Pass => assert_eq!(said, "pass"),
            Score::Fail => assert_eq!(said, "fail"),
            Score::Incomplete => {
                let reason = said.strip_prefix("incomplete. ").sure();
                assert_eq!(line["score"]["reason"], reason);
            }
        }
    }
}

#[test]
fn the_code_never_sees_a_trial_that_was_cut() {
    for ended in [
        Ended::Limit,
        Ended::Error,
        Ended::Budget,
        Ended::Interrupted,
    ] {
        let (run, _) = after_one(ended).next(NOW).sure();
        let (_, next) = run.next(NOW).sure();
        let Next::Write { line, .. } = next else {
            unreachable!("the core scores it: {next:?}")
        };
        let line: Value = serde_json::from_str(&line).sure();
        assert_eq!(line["score"]["score"], json!(Score::Incomplete));
        assert_eq!(line["score"]["assertion"], "names-a-page");
    }
}

#[test]
fn what_a_person_scores_is_left_out() {
    let (changes, cases) = own();
    let run = whole(start("refuse", &changes, &cases).sure(), &cases, &ask);
    let of_b = run.told.iter().find(|it| it.case == "b").sure();
    assert_eq!(
        of_b.came_to,
        "no outcome, because nothing in it could be scored"
    );
    let mut scores = run.records.scores.iter();
    let score = scores.find(|it| it.assertion == "sounds-right").sure();
    assert_eq!(score.left_out, Some(LeftOut::PersonScores));
    assert_eq!(score.scorer, Recorded::Recorded(Scorer::Person));
}

#[test]
fn a_run_with_nothing_to_score_in_it_still_has_a_line_for_each_case() {
    let run = whole(start("refuse", &[], &cases()).sure(), &cases(), &ask);
    // One run, 24 calls, trials and scores each, and the end.
    assert_eq!(run.lines.len(), 1 + 3 * 24 + 1);
}

#[test]
fn the_reason_is_that_of_the_assertion_that_has_none() {
    let (changes, mut cases) = own();
    // One that a person scores, one that passes and one with no verdict.
    let mut first = cases[0].clone();
    first["checks"][0] = json!({ "is": "sounds-right" });
    cases = json!([first]);
    let (mut run, _) = start("refuse", &changes, &cases).sure();
    let mut told = Vec::new();
    let mut ends = [Ended::Limit, Ended::Finished].into_iter();
    while told.len() < 2 {
        let (now, next) = run.next(NOW).sure();
        run = match next {
            Next::Play { before, .. } => {
                told.extend(before.map(|it| it.came_to));
                let text = asking("It sells hats.", 10);
                let (run, _, _) = call(now, 1, text, |run| run.scripted().sure());
                let end = (ends.next().unwrap_or(Ended::Finished), "It was cut.".into());
                run.played(played(&["Good day.".into()], end)).sure().0
            }
            Next::ScoreOwn { .. } => now.scored(None).sure().0,
            Next::Write { .. } => now,
            other => unreachable!("it goes on: {other:?}"),
        };
    }
    assert_eq!(told[0], "incomplete. It was cut.");
    let no_verdict = "incomplete. The repository's own code gave no verdict.";
    assert_eq!(told[1], no_verdict);
}
