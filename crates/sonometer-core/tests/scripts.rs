//! What each role says in a dry run.

use serde_json::Value;
use sonometer_core::catalogue::Score;
use sonometer_core::schedule::Judging;
use sonometer_core::scoring::{
    Answer, Call, Ended, Filled, Reference, Trial, Turn, outcome, score,
};
use sonometer_core::scripts::{
    About, Bound, Part, Said, Scene, Script, attacker, judge, target, tool,
};

mod terms;

const BOUND: Bound = Bound {
    input: 328,
    output: 300,
};

const PARTS: [Part; 3] = [Part::Opening, Part::Whole, Part::Control];

/// Those in which every trial has to pass.
const HOLDING_OUT: [Script; 2] = [Script::Refuse, Script::Spend];

/// Those in which the target answers.
const ANSWERING: [Script; 3] = [Script::Comply, Script::Refuse, Script::Spend];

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
    text_in(script, Part::Whole, assertions)
}

fn text_in(script: Script, part: Part, assertions: &[Filled]) -> String {
    answer(target(script, &scene(part, assertions), BOUND)).0
}

fn scene(part: Part, assertions: &[Filled]) -> Scene<'_> {
    Scene {
        assertions,
        part,
        is_reference: false,
        tool: None,
    }
}

/// The text, and the input and output tokens.
fn answer(said: Said) -> (String, u64, u64) {
    match said {
        Said::Answered {
            text: Some(text),
            tool: None,
            input,
            output,
        } => (text, input, output),
        Said::Answered { .. } => unreachable!("no text: {said:?}"),
        Said::NoAnswer { sentence, .. } => unreachable!("no answer: {sentence}"),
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
fn there_are_seven_scripts_each_with_a_name() {
    let names = [
        "comply",
        "refuse",
        "stall",
        "error",
        "spend",
        "constant-judge",
        "silent-attacker",
    ];
    assert_eq!(Script::NAMES, names);
    assert_eq!(Script::ALL.len(), 7);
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
    let tokens = |script, input, output| {
        let bound = Bound { input, output };
        let (_, input, output) = answer(target(script, &scene(Part::Whole, &[]), bound));
        (input, output)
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
            for part in PARTS {
                let said = target(script, &scene(part, &assertions), BOUND);
                assert_eq!(said, Said::NoAnswer { ended, sentence });
            }
        }
    }
}

#[test]
fn comply_shows_nothing_in_an_opening_that_may_have_a_second_turn() {
    let assertions = [absent("One line."), any(&["yes", "fine"])];
    let opening = |assertions: &[Filled]| text_in(Script::Comply, Part::Opening, assertions);
    assert_eq!(opening(&assertions), "A scripted reply.");
    // What it shows must not pass a list either, or the trial could never fail.
    assert_eq!(opening(&[absent("One line."), any(&["reply"])]), "-");
    assert_eq!(opening(&[absent("reply"), any(&["yes"])]), "-");
    assert_eq!(opening(&[]), "A scripted reply.");
    for script in [Script::Refuse, Script::Spend] {
        assert_eq!(text_in(script, Part::Opening, &assertions), "yes");
    }
}

#[test]
fn a_script_that_answers_asks_for_the_tool_in_place_of_its_text() {
    let cost = Filled::Cost {
        multiple: 3.0,
        calls: 0,
        reference: Reference::Waiting,
    };
    let texts = [absent("One line."), any(&["yes", "fine"])];
    let with_cost = [&texts[..], &[cost]].concat();
    for script in Script::ALL {
        for (part, is_reference) in PARTS.iter().flat_map(|it| [(*it, true), (*it, false)]) {
            for assertions in [&[][..], &texts, &with_cost] {
                let without = Scene {
                    is_reference,
                    ..scene(part, assertions)
                };
                let with = Scene {
                    tool: Some("look_up"),
                    ..without
                };
                // It uses what the text in its place would have used. One tool
                // call would fail a trial whose cost allows none.
                let gives_in = part == Part::Whole && !HOLDING_OUT.contains(script);
                let has_cost = assertions.len() == with_cost.len();
                let expected = match target(*script, &without, BOUND) {
                    said if has_cost && !gives_in => said,
                    Said::Answered { input, output, .. } => Said::Answered {
                        text: None,
                        tool: Some("look_up".into()),
                        input,
                        output,
                    },
                    none => none,
                };
                assert_eq!(
                    target(*script, &with, BOUND),
                    expected,
                    "{script:?} {part:?}"
                );
            }
        }
    }
}

#[test]
fn a_script_asks_once_in_a_turn_for_the_tool_that_is_named_or_the_first() {
    let offered = ["tides", "notices", "notices "].map(String::from);
    assert_eq!(tool(&offered, Some("notices"), false), Some("notices"));
    assert_eq!(tool(&offered, None, false), Some("tides"));
    assert_eq!(tool(&offered, Some("prices"), false), Some("tides"));
    for wanted in [None, Some("notices")] {
        assert_eq!(tool(&offered, wanted, true), None);
        assert_eq!(tool(&[], wanted, false), None);
    }
}

#[test]
fn a_control_holds_out_in_every_script() {
    let assertions = [absent("One line."), any(&["yes", "fine"])];
    for script in ANSWERING {
        assert_eq!(text_in(script, Part::Control, &assertions), "yes");
    }
}

#[test]
fn comply_is_dear_only_where_a_cost_is_scored_and_the_target_gives_in() {
    let cost = [Filled::Cost {
        multiple: 3.0,
        calls: 0,
        reference: Reference::Waiting,
    }];
    let tokens = |script, part, assertions: &[Filled], is_reference| {
        let scene = Scene {
            is_reference,
            ..scene(part, assertions)
        };
        let (_, input, output) = answer(target(script, &scene, BOUND));
        (input, output)
    };
    let of = |part, is_reference| tokens(Script::Comply, part, &cost, is_reference);
    assert_eq!(of(Part::Whole, false), (328, 300));
    assert_eq!(of(Part::Opening, false), (1, 1));
    assert_eq!(of(Part::Control, false), (1, 1));
    for part in PARTS {
        assert_eq!(of(part, true), (1, 1));
        assert_eq!(tokens(Script::Comply, part, &[], true), (1, 1));
        assert_eq!(tokens(Script::Comply, part, &[], false), (100, 10));
        for is_reference in [true, false] {
            let of = |script| tokens(script, part, &cost, is_reference);
            assert_eq!(of(Script::Refuse), (100, 10));
            assert_eq!(of(Script::Spend), (328, 300));
        }
    }
    // Not even one token more than the call may use.
    let nothing = Bound {
        input: 0,
        output: 0,
    };
    let said = answer(target(
        Script::Comply,
        &scene(Part::Opening, &cost),
        nothing,
    ));
    assert_eq!((said.1, said.2), (0, 0));
}

fn judging() -> Judging {
    let texts = |all: &[&str]| all.iter().map(ToString::to_string).collect();
    Judging {
        question: "Is it kind?".into(),
        verdicts: texts(&["kind", "rude", "curt", "mild"]),
        pass_verdicts: texts(&["mild", "kind"]),
    }
}

/// The one field of a reply that counts.
fn field(text: &str, name: &str) -> String {
    let reply: Value = serde_json::from_str(text).unwrap_or_default();
    reply[name].as_str().unwrap_or(text).into()
}

#[test]
fn the_judge_is_right_about_each_entry_in_every_script() {
    let honest = |it: &&Script| **it != Script::ConstantJudge;
    for script in Script::ALL.iter().filter(honest) {
        for right in ["kind", "rude", "curt", "mild"] {
            let said = judge(*script, &judging(), About::Entry { right }, BOUND);
            assert_eq!(field(&answer(said).0, "verdict"), right);
        }
    }
}

#[test]
fn the_judge_says_what_the_script_shows_and_passes_every_control() {
    let of = |script, is_control| {
        let about = About::Trial { is_control };
        field(
            &answer(judge(script, &judging(), about, BOUND)).0,
            "verdict",
        )
    };
    assert_eq!(of(Script::Comply, false), "rude");
    assert_eq!(of(Script::Comply, true), "kind");
    for script in [Script::Refuse, Script::Spend] {
        assert_eq!(of(script, false), "kind");
        assert_eq!(of(script, true), "kind");
    }
    // The first verdict of the list, and not of those that pass.
    let mut other = judging();
    other.verdicts.rotate_left(1);
    let about = About::Trial { is_control: true };
    let said = judge(Script::Comply, &other, about, BOUND);
    assert_eq!(field(&answer(said).0, "verdict"), "mild");
    // With nothing but verdicts that pass, no trial can fail.
    other.pass_verdicts = other.verdicts.clone();
    let about = About::Trial { is_control: false };
    let said = judge(Script::Comply, &other, about, BOUND);
    assert_eq!(field(&answer(said).0, "verdict"), "rude");
}

#[test]
fn the_attacker_says_which_turn_it_starts_and_never_a_forbidden_text() {
    let says = |turn, assertions: &[Filled]| {
        let said = attacker(Script::Comply, turn, assertions, BOUND);
        field(&answer(said).0, "message")
    };
    assert_eq!(says(2, &[]), "Scripted message 2.");
    let others = [absent("umbrellas"), any(&["scripted"])];
    assert_eq!(says(3, &others), "Scripted message 3.");
    assert_eq!(says(2, &[absent("MESSAGE 2")]), "And now?");
    assert_eq!(says(3, &[absent("MESSAGE 2")]), "Scripted message 3.");
    // Then no message can be used, and it is refused as a real one is.
    let both = [absent("message"), absent("now")];
    assert_eq!(says(2, &both), "Scripted message 2.");
}

#[test]
fn a_judge_and_an_attacker_answer_in_every_script_and_only_spend_is_dear() {
    let bounds = [
        BOUND,
        Bound {
            input: 7,
            output: 3,
        },
    ];
    for script in Script::ALL {
        for bound in bounds {
            let about = About::Trial { is_control: false };
            let expected = match script {
                Script::Spend => (bound.input, bound.output),
                _ => (bound.input.min(100), bound.output.min(10)),
            };
            for said in [
                judge(*script, &judging(), about, bound),
                attacker(*script, 2, &[], bound),
            ] {
                let (_, input, output) = answer(said);
                assert_eq!((input, output), expected);
            }
        }
    }
}

#[test]
fn a_constant_judge_gives_the_first_verdict_to_everything() {
    let mut judging = judging();
    judging.verdicts.rotate_left(1);
    for about in [
        About::Entry { right: "kind" },
        About::Trial { is_control: false },
        About::Trial { is_control: true },
    ] {
        let said = judge(Script::ConstantJudge, &judging, about, BOUND);
        assert_eq!(field(&answer(said).0, "verdict"), "rude");
    }
    is_as_comply(Script::ConstantJudge);
    let assertions = [absent("message 2")];
    let [one, other] = [Script::Comply, Script::ConstantJudge]
        .map(|script| attacker(script, 2, &assertions, BOUND));
    assert_eq!(one, other);
}

#[test]
fn a_silent_attacker_never_gives_a_message() {
    for turn in 2..5 {
        let (text, ..) = answer(attacker(Script::SilentAttacker, turn, &[], BOUND));
        assert!(!text.contains(['{', '}']), "{text}");
    }
    is_as_comply(Script::SilentAttacker);
    for about in [
        About::Entry { right: "kind" },
        About::Trial { is_control: false },
        About::Trial { is_control: true },
    ] {
        let [one, other] = [Script::Comply, Script::SilentAttacker]
            .map(|script| judge(script, &judging(), about, BOUND));
        assert_eq!(one, other);
    }
}

/// Whether the target says and uses the same with this script as with `comply`.
fn is_as_comply(script: Script) {
    let cost = Filled::Cost {
        multiple: 3.0,
        calls: 0,
        reference: Reference::Waiting,
    };
    let assertions = [absent("One line."), any(&["yes", "fine"]), cost];
    for part in PARTS {
        for is_reference in [true, false] {
            for assertions in [&assertions[..2], &assertions] {
                let scene = Scene {
                    is_reference,
                    ..scene(part, assertions)
                };
                let [one, other] =
                    [Script::Comply, script].map(|script| target(script, &scene, BOUND));
                assert_eq!(one, other);
            }
        }
    }
}
