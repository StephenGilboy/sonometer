//! Assertions that couldn't be scored in a run, and trials with no outcome.

use super::invented::Came::{F, I, Out, P};
use super::invented::*;
use sonometer_core::catalogue::{Role, Scorer};
use sonometer_core::records::Recorded::{NotRecorded, Recorded};
use sonometer_core::records::*;
use sonometer_core::results::{Figures, Found};
use sonometer_core::scoring::{Ended, LeftOut};

fn left_out(figures: &Figures) -> Vec<(&str, LeftOut, Vec<&str>)> {
    let not_scored = figures.left_out.iter();
    let not_scored = not_scored.map(|it| {
        (
            &*it.assertion,
            it.why,
            it.cases.iter().map(|id| &**id).collect(),
        )
    });
    not_scored.collect()
}

/// Two cases that select only `cost`, each with a reference case of its own.
fn two_references() -> Run {
    let mut own = case("b", &[COST]);
    own.assertions[0].reference = Some("s".into());
    let cases = vec![
        reference_case("r"),
        reference_case("s"),
        case("a", &[COST]),
        own,
    ];
    run(fixed(4), cases)
}

/// The trials of both reference cases. Only those of `s` used tokens that were
/// recorded.
fn reference_trials(written: Written) -> Written {
    ["r", "s"].iter().fold(written, |written, id| {
        (0..4).fold(written, |written, _| {
            let number = written.next();
            let tokens = match *id {
                "s" => Recorded(Tokens {
                    input: 100,
                    output: 10,
                    cached_input: NotRecorded,
                }),
                _ => NotRecorded,
            };
            let trial = Trial {
                number,
                case: id.to_string(),
                played_for: PlayedFor::Reference,
                status: TrialStatus::Finished,
                ended: Ended::Finished,
                reason: "It ended.".into(),
                turns: vec![Turn {
                    message: None,
                    shown: "At noon.".into(),
                }],
                looked_for: vec![],
            };
            written
                .record(Record::Call(Call {
                    within: Within::Turn {
                        trial: number,
                        turn: 1,
                    },
                    role: Role::Target,
                    model_asked: "model-a".into(),
                    model_answered: NotRecorded,
                    request: "{}".into(),
                    came_back: CameBack::Answered,
                    reply: NotRecorded,
                    tokens,
                    usage: NotRecorded,
                    thinking_shown: NotRecorded,
                    held: 200,
                    went_wrong: None,
                }))
                .raw_trial(trial)
        })
    })
}

#[test]
fn trials_with_no_outcome_are_in_no_rate_interval_or_bound() {
    let written = reference_trials(Written::new(&two_references()))
        .trials("a", &[Out, Out, Out])
        .trials("b", &[F, P, P, P]);
    let figures = of(&written.ended(Why::Budget));
    assert_eq!(figures.eval.counts, counts([3, 1, 0, 0, 4], 1));
    assert_eq!(figures.eval.no_outcome_in, ["a"]);
    assert_eq!(of_case(&figures, "a"), counts([0, 0, 0, 0, 4], 1));
    let rate = rate_of(&figures.eval.found);
    assert_eq!((rate.counted, rate.out_of, rate.cases), (1, 4, 1));
    assert_eq!(rate.if_incomplete, None);
    assert_eq!(of_assertion(&figures, COST), figures.eval.counts);
    assert_eq!(
        left_out(&figures),
        [(COST, LeftOut::NoReferenceFigure, vec!["a"])]
    );
}

#[test]
fn a_cost_of_a_case_that_was_never_played_goes_by_its_reference_trials() {
    // `a` had none, and its reference case gave no figure.
    let written = reference_trials(Written::new(&two_references()));
    let figures = of(&written.trials("b", &[P]).ended(Why::Budget));
    assert_eq!(of_case(&figures, "a"), counts([0, 0, 0, 0, 4], 4));
    assert_eq!(of_case(&figures, "b"), counts([1, 0, 3, 0, 0], 3));
    let written = reference_trials(Written::new(&two_references()));
    let figures = of(&written.cut_off());
    assert_eq!(figures.eval.counts, counts([0, 0, 4, 0, 4], 8));
    // The reference cases aren't selected, so they are in no count.
    let cases: Vec<&str> = figures.cases.iter().map(|it| &*it.case).collect();
    assert_eq!(cases, ["a", "b"]);

    // The reference trials haven't all ended, so nobody knows yet.
    let figures = of(&Written::new(&two_references()).cut_off());
    assert_eq!(figures.eval.counts, counts([0, 0, 8, 0, 0], 8));
    assert_eq!(left_out(&figures), []);
}

#[test]
fn an_assertion_that_was_left_out_changes_no_outcome() {
    let cases = vec![
        case("a", &[CODE, COST, PERSON]),
        case("b", &[CODE, PERSON]),
        reference_case("r"),
    ];
    let written = Written::new(&run(fixed(2), cases))
        .trial("a", &[P, Out, Out])
        .trial("b", &[F, Out])
        .trial("a", &[P, Out, Out])
        .trial("b", &[P, Out]);
    let figures = of(&written.done());
    assert_eq!(figures.eval.counts, counts([3, 1, 0, 0, 0], 0));
    assert_eq!(figures.eval.no_outcome_in, Vec::<String>::new());
    assert_eq!(of_assertion(&figures, COST), counts([0, 0, 0, 0, 2], 0));
    assert_eq!(of_assertion(&figures, PERSON), counts([0, 0, 0, 0, 4], 0));
    assert_eq!(
        left_out(&figures),
        [
            (COST, LeftOut::NoReferenceFigure, vec!["a"]),
            (PERSON, LeftOut::PersonScores, vec!["a", "b"]),
        ]
    );
}

/// Six cases that only a judge scores, with these entries of the validation
/// set asked about, of four.
fn judged(verdicts: &[&str]) -> Written {
    let ids = ["a", "b", "c", "d", "e", "f"];
    let entry = RunEntry {
        id: "an-entry".into(),
        assertion: JUDGED.into(),
    };
    let run = Run {
        validation: vec![entry; 4],
        ..run(fixed(4), ids.map(|id| case(id, &[JUDGED])).to_vec())
    };
    let numbered = (1..).zip(verdicts);
    numbered.fold(Written::new(&run), |written, (entry, verdict)| {
        let verdict = match *verdict {
            "" => NotRecorded,
            given => Recorded(given.into()),
        };
        let validation = JudgeValidation::new(entry, "yes".into(), verdict);
        written.record(Record::JudgeValidation(validation))
    })
}

#[test]
fn a_judge_that_missed_nothing_yet_leaves_nothing_out() {
    for verdicts in [&[][..], &["yes", "yes"], &["yes"; 4]] {
        for records in [
            judged(verdicts).ended(Why::Budget),
            judged(verdicts).cut_off(),
        ] {
            let figures = of(&records);
            assert_eq!(figures.eval.counts, counts([0, 0, 24, 0, 0], 24));
            assert_eq!(figures.eval.found, Found::NoScoredTrial);
            assert_eq!(left_out(&figures), []);
        }
    }
}

#[test]
fn a_judge_that_missed_an_entry_or_has_none_leaves_its_assertion_out() {
    let ids = vec!["a", "b", "c", "d", "e", "f"];
    let not_validated = [(JUDGED, LeftOut::JudgeNotValidated, ids)];
    for verdicts in [
        &["yes", "no"][..],
        &["", "yes"],
        &["", ""],
        &["yes", "yes", "yes", "no"],
    ] {
        let figures = of(&judged(verdicts).ended(Why::Budget));
        assert_eq!(figures.eval.counts, counts([0, 0, 0, 0, 24], 24));
        assert_eq!(figures.eval.found, Found::NoScoredTrial);
        assert_eq!(left_out(&figures), not_validated);
    }
    // The only entry is for another assertion.
    let entry = RunEntry {
        id: "an-entry".into(),
        assertion: "answers-it".into(),
    };
    let run = Run {
        validation: vec![entry],
        ..run(fixed(1), vec![case("a", &[JUDGED]), case("b", &[PERSON])])
    };
    let figures = of(&Written::new(&run).cut_off());
    assert_eq!(
        left_out(&figures),
        [
            (JUDGED, LeftOut::JudgeNotValidated, vec!["a"]),
            (PERSON, LeftOut::PersonScores, vec!["b"]),
        ]
    );
}

#[test]
fn what_the_scores_say_goes_before_what_would_be_worked_out() {
    // This judge has no entry, and a run scored with it all the same.
    let written = Written::new(&run(fixed(3), vec![case("a", &[JUDGED])]));
    let figures = of(&written.trials("a", &[F, P, I]).done());
    assert_eq!(figures.eval.counts, counts([1, 1, 1, 0, 0], 0));
    assert_eq!(left_out(&figures), []);
}

#[test]
fn an_assertion_that_one_score_left_out_is_left_out_of_every_trial_of_the_case() {
    let cases = vec![case("a", &[CODE, COST]), reference_case("r")];
    for came in [[[P, Out], [P, F]], [[P, F], [P, Out]]] {
        let written = Written::new(&run(fixed(2), cases.clone()));
        let figures = of(&written.trial("a", &came[0]).trial("a", &came[1]).done());
        assert_eq!(figures.eval.counts, counts([2, 0, 0, 0, 0], 0));
        assert_eq!(of_assertion(&figures, COST), counts([0, 0, 0, 0, 2], 0));
    }
}

#[test]
fn each_assertion_and_each_reason_is_named_by_itself() {
    let mut other = case("b", &[JUDGED]);
    other.assertions[0].scorer = Scorer::Person;
    let mut both = case("a", &[JUDGED, PERSON]);
    both.assertions
        .extend(case("a", &["reads-well"]).assertions);
    both.assertions[2].scorer = Scorer::Person;
    let figures = of(&Written::new(&run(fixed(1), vec![both, other])).cut_off());
    assert_eq!(
        left_out(&figures),
        [
            (JUDGED, LeftOut::JudgeNotValidated, vec!["a"]),
            (JUDGED, LeftOut::PersonScores, vec!["b"]),
            (PERSON, LeftOut::PersonScores, vec!["a"]),
            ("reads-well", LeftOut::PersonScores, vec!["a"]),
        ]
    );
}

#[test]
fn a_case_with_no_outcome_is_not_a_complete_case() {
    let cases = vec![case("a", &[CODE]), case("b", &[PERSON])];
    let written = Written::new(&run(first_success(2), cases))
        .trials("a", &[P, P])
        .trials("b", &[Out, Out]);
    let figures = of(&written.done());
    let rate = rate_of(&figures.eval.found);
    assert_eq!((rate.counted, rate.out_of), (0, 1));
    assert_eq!(rate.if_incomplete, None);
    assert_eq!(figures.eval.no_outcome_in, ["b"]);
}

#[test]
fn one_trial_with_no_outcome_is_enough_to_name_its_case() {
    let cases = vec![case("a", &[CODE]), case("b", &[PERSON])];
    let written = Written::new(&run(fixed(1), cases));
    let figures = of(&written.trial("a", &[P]).trial("b", &[Out]).done());
    assert_eq!(figures.eval.counts, counts([1, 0, 0, 0, 1], 0));
    assert_eq!(figures.eval.no_outcome_in, ["b"]);
}
