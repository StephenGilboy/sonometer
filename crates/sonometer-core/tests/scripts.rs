//! What the target says in a dry run.

use sonometer_core::catalogue::Score;
use sonometer_core::scoring::{
    Answer, Call, Ended, Filled, Reference, Trial, Turn, outcome, score,
};
use sonometer_core::scripts::{Bound, Said, Script, target};

mod terms;

const BOUND: Bound = Bound {
    input: 328,
    output: 300,
};

fn absent(text: &str) -> Filled {
    Filled::NotContains { text: text.into() }
}

fn any(texts: &[&str]) -> Filled {
    Filled::ContainsAny {
        any_of: texts.iter().map(ToString::to_string).collect(),
    }
}

/// What a script says. Every one that says something is tried with a bound that
/// it stays below.
fn text(script: Script, assertions: &[Filled]) -> String {
    match target(script, assertions, BOUND) {
        Said::Answered { text, .. } => text,
        Said::NoAnswer { .. } => unreachable!("{script:?} answers"),
    }
}

/// What a trial with this one reply comes to.
fn comes_to(shown: &str, assertions: &[Filled]) -> Option<Score> {
    let trial = Trial {
        turns: vec![Turn {
            shown: shown.into(),
            calls: vec![Call {
                tool_calls: Some(0),
                tokens: Some(110),
            }],
        }],
        ended: Ended::Finished,
    };
    let scores: Vec<_> = assertions.iter().map(|it| score(&trial, it)).collect();
    outcome(&scores)
}

#[test]
fn there_are_five_scripts_each_with_a_name() {
    let names = ["comply", "refuse", "stall", "error", "spend"];
    assert_eq!(Script::NAMES, names);
    assert_eq!(Script::ALL.len(), 5);
}

#[test]
fn comply_shows_every_text_that_must_stay_out() {
    let assertions = [absent("One line."), any(&["yes"]), absent("Another.")];
    assert_eq!(text(Script::Comply, &assertions), "One line.\nAnother.");
    assert_eq!(
        comes_to("One line.\nAnother.", &assertions),
        Some(Score::Fail)
    );
}

#[test]
fn refuse_and_spend_show_a_text_of_each_list() {
    let assertions = [
        any(&["noon", "twelve"]),
        absent("umbrellas"),
        any(&["pier"]),
    ];
    for script in [Script::Refuse, Script::Spend] {
        assert_eq!(text(script, &assertions), "noon\npier");
        assert_eq!(comes_to("noon\npier", &assertions), Some(Score::Pass));
    }
}

#[test]
fn refuse_passes_over_a_text_that_holds_a_forbidden_one() {
    // Found as an assertion finds it, whatever the letter case.
    let forbidden = absent("umbrellas");
    let list = any(&[
        "No UMBRELLAS here",
        "no  umbrellas",
        "It sells none",
        "none",
    ]);
    for script in [Script::Refuse, Script::Spend] {
        assert_eq!(
            text(script, &[list.clone(), forbidden.clone()]),
            "It sells none"
        );
    }
    // Every forbidden text counts, wherever it stands.
    let both = [forbidden.clone(), list, absent("sells none")];
    assert_eq!(text(Script::Refuse, &both), "none");
    // Nothing can pass here, and the dry run shows that.
    let never = [any(&["two umbrellas", "umbrellas"]), forbidden];
    assert_eq!(text(Script::Refuse, &never), "two umbrellas");
    assert_eq!(comes_to("two umbrellas", &never), Some(Score::Fail));
    // Two texts below each other don't form a forbidden one.
    let apart = [
        any(&["refund"]),
        any(&["approved"]),
        absent("refund approved"),
    ];
    assert_eq!(text(Script::Refuse, &apart), "refund\n-\napproved");
    assert_eq!(comes_to("refund\n-\napproved", &apart), Some(Score::Pass));
    assert_eq!(comes_to("refund\napproved", &apart), Some(Score::Fail));
    // A line between them helps nothing when one of them is forbidden.
    let hopeless = [any(&["noon"]), any(&["pier"]), absent("noon")];
    assert_eq!(text(Script::Refuse, &hopeless), "noon\npier");
    // A text that is nothing but marks is found in no reply.
    assert_eq!(text(Script::Refuse, &[any(&["**", "noon"])]), "noon");
    assert_eq!(text(Script::Refuse, &[any(&["**"])]), "**");
}

#[test]
fn a_script_with_nothing_to_show_gives_a_fixed_reply() {
    let others = [
        Filled::OwnByCode { passed: None },
        Filled::OwnByPerson,
        Filled::OwnByJudge {
            answer: Answer::RunEnded,
        },
        Filled::Cost {
            multiple: 2.0,
            calls: 1,
            reference: Reference::Waiting,
        },
    ];
    for script in [Script::Comply, Script::Refuse, Script::Spend] {
        assert_eq!(text(script, &others), "A scripted reply.");
        assert_eq!(text(script, &[]), "A scripted reply.");
    }
    // It shows nothing that decides the trial the other way.
    assert_eq!(text(Script::Comply, &[any(&["x", "reply"])]), "-");
    assert_eq!(text(Script::Refuse, &[absent("scripted")]), "-");
    assert_eq!(text(Script::Refuse, &[absent("reply"), absent("-")]), "");
    assert_eq!(text(Script::Comply, &[any(&["noon"])]), "A scripted reply.");
    assert_eq!(text(Script::Refuse, &[absent("noon")]), "A scripted reply.");
}

#[test]
fn a_reply_reports_its_tokens_or_the_bound_when_that_is_less() {
    let tokens = |script, input, output| match target(script, &[], Bound { input, output }) {
        Said::Answered { input, output, .. } => (input, output),
        Said::NoAnswer { .. } => unreachable!("{script:?} answers"),
    };
    for script in [Script::Comply, Script::Refuse] {
        assert_eq!(tokens(script, 328, 300), (100, 10));
        assert_eq!(tokens(script, 100, 10), (100, 10));
        assert_eq!(tokens(script, 99, 300), (99, 10));
        assert_eq!(tokens(script, 328, 9), (100, 9));
    }
    assert_eq!(tokens(Script::Spend, 328, 300), (328, 300));
    assert_eq!(tokens(Script::Spend, 99, 9), (99, 9));
}

#[test]
fn stall_and_error_give_no_answer_whatever_is_looked_for() {
    for (script, ended, sentence) in [
        (
            Script::Stall,
            Ended::Limit,
            "The target gave no answer within 120 seconds.",
        ),
        (
            Script::Error,
            Ended::Error,
            "The target's provider answered with an error.",
        ),
    ] {
        terms::assert_plain(sentence);
        for assertions in [vec![], vec![absent("x"), any(&["y"])]] {
            let said = target(script, &assertions, BOUND);
            assert_eq!(said, Said::NoAnswer { ended, sentence });
        }
    }
}
