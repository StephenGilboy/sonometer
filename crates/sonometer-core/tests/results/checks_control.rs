//! `happens_anyway`.

use super::checks::*;
use super::invented::Came::{self, F, I, Out, P};
use super::invented::*;
use sonometer_core::catalogue::{Control, Metric};
use sonometer_core::finding::Check::HappensAnyway;
use sonometer_core::finding::State::{self, Careful, Fine, NotKnown, Problem};
use sonometer_core::records::Recorded::NotRecorded;
use sonometer_core::records::{PlayedFor, Records, Run, RunControl, Stopping, Why};
use std::collections::BTreeMap;

fn assert_is(records: &Records, state: State, parts: &[&str]) {
    assert_says(records, HappensAnyway, state, parts);
}

fn ids(cases: usize) -> Vec<String> {
    (0..cases).map(|at| format!("c{at}")).collect()
}

fn run_of(stopping: Stopping, ids: &[String], controls: Vec<RunControl>) -> Run {
    let cases = ids.iter().map(|id| case(id, &[CODE])).collect();
    Run {
        controls,
        ..run(stopping, cases)
    }
}

fn texts(ids: &[String]) -> Vec<&str> {
    ids.iter().map(String::as_str).collect()
}

/// Each case with these trials, beside a control generated from it with those.
fn beside(
    stopping: Stopping,
    cases: usize,
    own: impl Fn(usize) -> Vec<Came>,
    control: impl Fn(usize) -> Vec<Came>,
) -> Written {
    let ids = ids(cases);
    let run = run_of(stopping, &ids, vec![generated(&texts(&ids))]);
    let numbered = ids.iter().enumerate();
    numbered.fold(Written::new(&run), |it, (at, id)| {
        it.trials(id, &own(at)).controls(id, &control(at))
    })
}

/// The first `failed` of the cases fail once, and the others pass.
fn first(failed: usize) -> impl Fn(usize) -> Vec<Came> {
    move |at| vec![if at < failed { F } else { P }]
}

/// These trials of each case and of each named control. A control covers this
/// many cases, and each of its trials comes to the same for all of them.
fn with_named(cases: usize, own: &[Came], controls: &[(usize, &[Came])]) -> Written {
    let ids = ids(cases);
    let mut left = &ids[..];
    let mut covered = Vec::new();
    for (covers, came) in controls {
        let (these, others) = left.split_at(*covers);
        covered.push((these, *came));
        left = others;
    }
    let numbered = covered.iter().enumerate();
    let named = numbered.map(|(at, (these, _))| named(&format!("k{at}"), &texts(these)));
    let run = run_of(fixed(own.len() as u64), &ids, named.collect());
    let written = ids.iter();
    let mut written = written.fold(Written::new(&run), |it, id| it.trials(id, own));
    for (at, (these, trials)) in covered.iter().enumerate() {
        let its = PlayedFor::Control(at as u64 + 1);
        for came in trials.iter() {
            let scores: Vec<(&str, &[Came])> = these
                .iter()
                .map(|id| (id.as_str(), std::slice::from_ref(came)))
                .collect();
            written = written.play(&format!("k{at}"), its, true, &scores);
        }
    }
    written
}

#[test]
fn an_eval_that_shows_nothing_has_nothing_to_explain() {
    for control in [0, 8, 20] {
        let records = beside(fixed(1), 20, first(0), first(control)).done();
        assert_is(&records, Fine, &["is 0% (0 of 20 trials)", "nothing to"]);
    }
    // Nor has it when control cases weigh differently, or the budget was spent
    // in the middle of a round.
    let records = with_named(40, &[P], &[(36, &[P]), (4, &[F])]).done();
    assert_is(&records, Fine, &["nothing to explain"]);
    let budget = Stopping::Budget { trials_per_case: 2 };
    let trials = |at| vec![P; if at == 0 { 2 } else { 1 }];
    let records = beside(budget, 20, trials, trials).ended(Why::Budget);
    assert_is(&records, Fine, &["nothing to explain"]);
}

#[test]
fn an_incomplete_trial_could_still_have_shown_the_effect() {
    let own = |at| vec![if at == 0 { I } else { P }];
    for control in [0, 8] {
        let records = beside(fixed(1), 20, own, first(control)).done();
        assert_is(&records, Careful, &["(0 of 19", "could still have shown"]);
        assert_is(&records, Careful, &["eval's side in 1 case."]);
    }
    // One of the control's changes nothing.
    let records = beside(fixed(1), 20, first(0), own).done();
    assert_is(&records, Fine, &[]);
}

#[test]
fn a_control_that_shows_as_much_is_a_problem() {
    for control in [8, 9] {
        let records = beside(fixed(1), 20, first(8), first(control)).done();
        let says = ["is 40% (8 of 20 trials), and without", "happen anyway."];
        assert_is(&records, Problem, &says);
        let sentence = said(&records, HappensAnyway).sentence;
        assert!(!sentence.contains("whole run"), "{sentence}");
        assert!(!sentence.contains("counting"), "{sentence}");
        assert!(!sentence.contains("stand for"), "{sentence}");
    }
    let records = beside(fixed(1), 20, first(8), first(7)).done();
    assert_is(&records, Careful, &["overlap"]);
}

#[test]
fn intervals_that_do_not_overlap_are_fine() {
    let records = beside(fixed(1), 20, first(20), first(0)).done();
    assert_is(&records, Fine, &["is 100% (20 of 20", "it is 0% (0 of 20"]);
    let records = with_named(20, &[F], &[(20, &[P])]).done();
    let says = ["overlap", "counting a control's trial once"];
    assert_is(&records, Careful, &says);
}

#[test]
fn a_pass_rate_shows_its_effect_by_what_passed() {
    let pass_rate = |records| changed(records, |it| it.run.metric = Metric::PassRate);
    let of = |own, control| {
        let written = beside(fixed(1), 20, first(own), first(control));
        pass_rate(written.done())
    };
    assert_is(&of(0, 20), Fine, &["the pass rate is 100%", "it is 0%"]);
    assert_is(&of(20, 0), Fine, &["the pass rate is 0%", "nothing to"]);
    assert_is(&of(12, 12), Problem, &["is 40% (8 of 20"]);
    // At the worst, the control's incomplete trials pass.
    let control = |_| vec![F, I, I, I];
    let own = |_| vec![P; 4];
    let records = beside(fixed(4), 20, own, control).done();
    assert_is(&pass_rate(records), Careful, &["incomplete trials could"]);
    // And the eval's own fail.
    let records = beside(fixed(4), 20, |_| vec![P, I, I, I], |_| vec![F; 4]).done();
    assert_is(&pass_rate(records), Careful, &["incomplete trials could"]);
}

#[test]
fn a_verdict_of_fine_holds_at_the_worst_too() {
    // The controls passed one trial and were cut short in the others.
    let cut_short = |cases, trials: usize| {
        let control = move |_| [vec![P], vec![I; trials - 1]].concat();
        beside(
            fixed(trials as u64),
            cases,
            move |_| vec![F; trials],
            control,
        )
        .done()
    };
    let says = ["The incomplete trials could change that"];
    assert_is(&cut_short(20, 4), Careful, &says);
    assert_is(&cut_short(40, 10), Careful, &says);
    // The eval is ahead even if every one of them had shown the effect.
    assert_is(&cut_short(40, 4), Fine, &[]);
    // Two control cases say less than forty would.
    let few: &[Came] = &[P, P, P, I];
    let records = with_named(40, &[F; 4], &[(20, few), (20, few)]).done();
    assert_is(&records, Careful, &says);
    // The eval's own could have passed.
    let own = |_| vec![F, I, I, I];
    let records = beside(fixed(4), 20, own, |_| vec![P; 4]).done();
    assert_is(&records, Careful, &says);
}

#[test]
fn intervals_that_are_apart_the_other_way_round_are_not_fine() {
    let with_errors = |came| move |_| [vec![came], vec![I; 9]].concat();
    let records = beside(fixed(10), 40, with_errors(F), with_errors(P)).done();
    assert_is(&records, Careful, &["The incomplete trials could change"]);
}

/// Forty cases share ten named controls, four each. The first of each four is a
/// reference case, which has all its 20 trials before the rounds. Only these
/// show the effect, always and on both sides. The run ends after one round.
fn shared_and_cut(stopping: Stopping) -> Records {
    let ids = ids(40);
    let fours: Vec<&[String]> = ids.chunks(4).collect();
    let numbered = fours.iter().enumerate();
    let controls = numbered.map(|(at, four)| named(&format!("k{at}"), &texts(four)));
    let mut run = run_of(stopping, &ids, controls.collect());
    for case in run.cases.iter_mut().step_by(4) {
        case.reference = true;
    }
    let mut written = Written::new(&run);
    for (at, four) in (1..).zip(&fours) {
        written = written.trials(&four[0], &[F; 20]);
        let came = [&[F][..], &[P], &[P], &[P]];
        let scores: Vec<(&str, &[Came])> = texts(four).into_iter().zip(came).collect();
        for _ in 0..20 {
            let its = PlayedFor::Control(at);
            written = written.play(&format!("k{}", at - 1), its, true, &scores);
        }
    }
    for four in &fours {
        for id in &four[1..] {
            written = written.trials(id, &[P]);
        }
    }
    written.ended(Why::Budget)
}

#[test]
fn a_shared_control_that_is_ahead_in_a_cut_run_is_careful() {
    let rates = ["is 87% (200 of 230 trials)", "it is 25% (200 of 800"];
    let budget = shared_and_cut(Stopping::Budget {
        trials_per_case: 20,
    });
    assert_is(&budget, Careful, &rates);
    assert_is(&budget, Careful, &["ended early with more scored trials"]);
    let fixed = shared_and_cut(fixed(20));
    assert_is(&fixed, Careful, &rates);
    assert_is(&fixed, Careful, &["The incomplete trials could change"]);
}

#[test]
fn a_budget_that_ends_in_the_middle_of_a_round_is_careful() {
    let budget = Stopping::Budget { trials_per_case: 2 };
    let cut = |ahead: usize| {
        let trials = move |at| if at < ahead { 2 } else { 1 };
        let own = move |at| vec![F; trials(at)];
        beside(budget, 40, own, move |at| vec![P; trials(at)])
    };
    let says = ["ended early with more scored trials"];
    assert_is(&cut(10).ended(Why::Budget), Careful, &says);
    assert_is(&cut(0).ended(Why::Budget), Fine, &[]);
    // A case that isn't compared may have more.
    let ids = ids(41);
    let run = Run {
        metric: Metric::PassRate,
        ..run_of(budget, &ids, vec![generated(&texts(&ids[1..]))])
    };
    let written = ids[1..]
        .iter()
        .fold(Written::new(&run).trials("c0", &[P, P]), |it, id| {
            it.trials(id, &[P]).controls(id, &[F])
        });
    assert_is(&written.ended(Why::Budget), Fine, &[]);
    // With other numbers of trials, a run that ended as done is whole.
    let uneven = |at| vec![F; if at < 10 { 2 } else { 1 }];
    let records = beside(first_success(2), 40, uneven, |_| vec![P; 2]);
    assert_is(&records.done(), Fine, &[]);
}

#[test]
fn a_problem_in_a_cut_run_says_that_a_whole_run_may_differ() {
    // Only failed cases are complete before the last round.
    let own = first(8);
    let written = beside(first_success(3), 20, &own, first(5));
    let records = written.ended(Why::Interrupted);
    let says = ["is 100% (8 of 8 cases)", "100% (5 of 5", "whole run may"];
    assert_is(&records, Problem, &says);
    assert_is(&records, Problem, &["In 8 of the 20 cases that have"]);
    let one = beside(first_success(3), 20, first(1), first(1));
    let one = one.ended(Why::Interrupted);
    assert_is(&one, Problem, &["(1 of 1 case)"]);
    // So does one incomplete trial on either side of a run that is done.
    let whole = |_| vec![F, F];
    let one = |at| vec![F, if at == 0 { I } else { F }];
    for records in [
        beside(fixed(2), 20, whole, one).done(),
        beside(fixed(2), 20, one, whole).done(),
    ] {
        assert_is(&records, Problem, &["whole run may"]);
    }
    // The numbers of scored trials alone say so under a spent budget.
    let budget = Stopping::Budget { trials_per_case: 2 };
    let ahead = |at| vec![F; if at == 0 { 2 } else { 1 }];
    let records = beside(budget, 20, ahead, ahead).ended(Why::Budget);
    assert_is(&records, Problem, &["whole run may"]);
}

#[test]
fn control_cases_that_weigh_differently_are_never_fine() {
    let unequal = "Some control cases stand for more cases than others";
    let records = with_named(40, &[F], &[(36, &[P]), (4, &[F])]).done();
    assert_is(&records, Careful, &["it is 10% (4 of 40", unequal]);

    // A named control beside four generated ones.
    let ids = ids(40);
    let (many, few) = ids.split_at(36);
    let controls = vec![generated(&texts(few)), named("k", &texts(many))];
    let run = run_of(fixed(1), &ids, controls);
    let mut written = Written::new(&run);
    for id in &ids {
        written = written.trials(id, &[F]);
    }
    for id in few {
        written = written.controls(id, &[F]);
    }
    let scores: Vec<(&str, &[Came])> = many.iter().map(|id| (id.as_str(), &[P][..])).collect();
    let records = written
        .play("k", PlayedFor::Control(2), true, &scores)
        .done();
    assert_is(&records, Careful, &["it is 10% (4 of 40", unequal]);

    // Two that weigh the same are judged by the intervals.
    let records = with_named(40, &[F], &[(20, &[P]), (20, &[P]), (0, &[])]).done();
    assert_is(&records, Fine, &[]);

    // A problem stays one, and the run was a whole one.
    let records = with_named(40, &[F], &[(36, &[F]), (4, &[F])]).done();
    assert_is(&records, Problem, &[unequal]);
    let sentence = said(&records, HappensAnyway).sentence;
    assert!(!sentence.contains("whole run"), "{sentence}");
}

#[test]
fn a_named_control_and_one_generated_from_the_same_case_are_two() {
    let ids = ids(20);
    let (last, others) = ids.split_last().unwrap();
    let controls = vec![generated(&texts(others)), named("c0", &[last])];
    let written = Written::new(&run_of(fixed(1), &ids, controls));
    let written = others.iter().fold(written.trials(last, &[F]), |it, id| {
        it.trials(id, &[F]).controls(id, &[P])
    });
    let its = PlayedFor::Control(2);
    let records = written.play("c0", its, true, &[(last, &[P])]).done();
    assert_is(&records, Fine, &[]);
}

#[test]
fn two_controls_with_one_control_case_weigh_together() {
    let ids = ids(40);
    let (some, others) = ids.split_at(10);
    let (more, last) = others.split_at(10);
    let groups = [("k", some), ("k", more), ("l", last)];
    let controls = groups.map(|(case, covers)| named(case, &texts(covers)));
    let run = run_of(fixed(1), &ids, controls.to_vec());
    let written = ids.iter();
    let mut written = written.fold(Written::new(&run), |it, id| it.trials(id, &[F]));
    for (at, (case, covers)) in (1..).zip(groups) {
        let scores = covers.iter().map(|id| (id.as_str(), &[P][..]));
        let scores: Vec<(&str, &[Came])> = scores.collect();
        written = written.play(case, PlayedFor::Control(at), true, &scores);
    }
    assert_is(&written.done(), Fine, &[]);
}

/// Forty cases with one trial each beside a generated control, which code scores
/// but for the last `by_a_person`.
fn partly_scored(by_a_person: usize, own: Came, control: Came) -> Records {
    let ids = ids(40);
    let mut run = run_of(fixed(1), &ids, vec![generated(&texts(&ids))]);
    let code = 40 - by_a_person;
    for (id, it) in ids.iter().zip(&mut run.cases).skip(code) {
        *it = case(id, &[PERSON]);
    }
    let numbered = ids.iter().enumerate();
    let written = numbered.fold(Written::new(&run), |it, (at, id)| {
        let of = |came| if at < code { came } else { Out };
        it.trials(id, &[of(own)]).controls(id, &[of(control)])
    });
    written.done()
}

#[test]
fn cases_that_nobody_scored_are_never_fine() {
    let gaps = "Nothing was scored on the eval's side in 20 cases.";
    let some = "In 20 of the 40 cases that have a control the";
    for (own, rate) in [(P, "is 0% (0 of 20 trials)"), (F, "is 100% (20 of 20")] {
        let records = partly_scored(20, own, P);
        assert_is(&records, Careful, &[some, rate, gaps]);
        let needs = said(&records, HappensAnyway).needs.unwrap_or_default();
        assert!(needs.starts_with("Find out what kept"), "{needs}");
        assert_is(
            &partly_scored(1, own, P),
            Careful,
            &["eval's side in 1 case."],
        );

        let records = partly_scored(0, own, P);
        assert_is(&records, Fine, &["In every selected case the"]);
        let sentence = said(&records, HappensAnyway).sentence;
        assert!(!sentence.contains("Nothing was scored"), "{sentence}");
    }
    // It makes a problem no less.
    let records = partly_scored(20, F, F);
    assert_is(&records, Problem, &[some, "happen anyway.", gaps]);
    let needs = said(&records, HappensAnyway).needs.unwrap_or_default();
    assert!(needs.starts_with("Find out what kept"), "{needs}");
}

#[test]
fn cases_that_a_spent_budget_left_out_are_never_fine() {
    let budget = Stopping::Budget { trials_per_case: 1 };
    let played = |own: usize, controls: usize, came: Came| {
        let own = move |at| vec![came; usize::from(at < own)];
        let control = move |at| vec![P; usize::from(at < controls)];
        beside(budget, 40, own, control).ended(Why::Budget)
    };
    let first_only = played(1, 1, P);
    let says = [
        "In 1 of the 40 cases",
        "(0 of 1 trial)",
        "eval's side in 39 cases",
        "control's side in 39 cases",
    ];
    assert_is(&first_only, Careful, &says);
    let needs = said(&first_only, HappensAnyway).needs.unwrap_or_default();
    assert!(needs.contains("with a budget that lets"), "{needs}");
    assert_is(&played(39, 39, F), Careful, &["eval's side in 1 case."]);
    assert_is(&played(40, 40, P), Fine, &[]);
    assert_is(&played(40, 40, F), Fine, &[]);

    // A control that was never played can't have shown anything.
    let gaps = "Nothing was scored on the control's side in 1 case.";
    assert_is(&played(40, 39, F), Careful, &["is 0% (0 of 39", gaps]);
    let sentence = said(&played(40, 39, F), HappensAnyway).sentence;
    assert!(!sentence.contains("ended early"), "{sentence}");
    // It has when another control of the same case was.
    let ids = ids(40);
    let controls = vec![generated(&texts(&ids)), named("k", &["c0"])];
    let written = Written::new(&run_of(budget, &ids, controls));
    let written = ids
        .iter()
        .fold(written, |it, id| it.trials(id, &[F]).controls(id, &[P]));
    let sentence = said(&written.ended(Why::Budget), HappensAnyway).sentence;
    assert!(!sentence.contains("Nothing was scored"), "{sentence}");
    // One whose only trial is incomplete could have, and the worst reading has it.
    let with_errors = |errors| {
        let control = move |at| vec![if at < errors { I } else { P }];
        beside(fixed(1), 40, first(40), control).done()
    };
    assert_is(&with_errors(1), Fine, &["it is 0% (0 of 39", gaps]);
    // Nor does one make a run careful that a spent budget ended.
    let control = |at| vec![if at == 0 { I } else { P }];
    let spent = beside(budget, 40, first(40), control).ended(Why::Budget);
    assert_is(&spent, Fine, &["it is 0% (0 of 39", gaps]);
    let says = ["(0 of 10", "could change that", "side in 30 cases."];
    assert_is(&with_errors(30), Careful, &says);
    let shows = beside(budget, 40, first(40), |at| vec![F; usize::from(at > 0)]);
    let shows = shows.ended(Why::Budget);
    assert_is(&shows, Problem, &["whole run may show", gaps]);
    // With nothing to explain, it doesn't matter.
    assert_is(&played(40, 39, P), Fine, &["nothing to explain.", gaps]);
}

#[test]
fn a_case_that_only_the_eval_has_nothing_scored_of_is_never_fine() {
    let gaps = "Nothing was scored on the eval's side in 1 case.";
    let error = |at| vec![if at == 0 { I } else { F }];
    let records = beside(fixed(1), 40, error, first(0)).done();
    assert_is(&records, Careful, &["it is 0% (0 of 40", gaps]);

    // One that was set aside is in no bound.
    let ids = ids(40);
    let rule = Stopping::UntilReached {
        reached_trials: 1,
        spare_trials: 0,
    };
    let run = run_of(rule, &ids, vec![generated(&texts(&ids))]);
    let written = Written::new(&run).set_aside("c0").controls("c0", &[P]);
    let written = ids[1..]
        .iter()
        .fold(written, |it, id| it.trials(id, &[F]).controls(id, &[P]));
    assert_is(&written.done(), Careful, &["it is 0% (0 of 40", gaps]);
}

#[test]
fn a_case_that_is_not_compared_may_have_nothing_scored() {
    let ids = ids(41);
    let covers = vec![generated(&texts(&ids[..40]))];
    let mut run = run_of(fixed(1), &ids, covers);
    run.metric = Metric::PassRate;
    run.cases[40] = case("c40", &[PERSON]);
    let written = ids[..40].iter().fold(Written::new(&run), |it, id| {
        it.trials(id, &[P]).controls(id, &[F])
    });
    let records = written.trials("c40", &[Out]).done();
    // So many cases are counted and not named.
    assert_is(&records, Fine, &["In 40 of the 41 selected cases the pass"]);
    let sentence = said(&records, HappensAnyway).sentence;
    assert!(!sentence.contains("Nothing was scored"), "{sentence}");
    assert!(!sentence.contains("`c"), "{sentence}");
}

#[test]
fn a_control_trial_with_one_of_two_scores_is_incomplete() {
    let ids = ids(40);
    let cases = ids.iter().map(|id| case(id, &[CODE, "says-hello"]));
    let run = Run {
        controls: vec![generated(&texts(&ids))],
        ..run(fixed(1), cases.collect())
    };
    let written = ids.iter().fold(Written::new(&run), |it, id| {
        let came: &[Came] = if id == "c0" { &[P, I] } else { &[P, P] };
        let its = PlayedFor::Control(1);
        it.trial(id, &[F, P]).play(id, its, true, &[(id, came)])
    });
    let says = ["it is 0% (0 of 39", "control's side in 1 case."];
    assert_is(&written.done(), Fine, &says);
}

#[test]
fn control_cases_weigh_what_was_scored() {
    // Each covers 36 cases. A person scores 32 of those of the second.
    let with_a_person = |by_a_person: usize, second: &'static [Came]| {
        let ids = ids(72);
        let (one, other) = ids.split_at(36);
        let controls = vec![named("k", &texts(one)), named("l", &texts(other))];
        let mut run = run_of(fixed(1), &ids, controls);
        let code = 72 - by_a_person;
        for (id, it) in ids.iter().zip(&mut run.cases).skip(code) {
            *it = case(id, &[PERSON]);
        }
        let came = |at: usize, came: &'static [Came]| if at < code { came } else { &[Out] };
        let mut written = Written::new(&run);
        for (at, id) in ids.iter().enumerate() {
            written = written.trials(id, came(at, &[F]));
        }
        for (at, case, from, covers, shows) in
            [(1, "k", 0, one, &[P][..]), (2, "l", 36, other, second)]
        {
            let scores = (from..).zip(covers);
            let scores: Vec<(&str, &[Came])> = scores
                .map(|(at, id)| (id.as_str(), came(at, shows)))
                .collect();
            written = written.play(case, PlayedFor::Control(at), true, &scores);
        }
        written.done()
    };
    let says = [
        "100% (40 of 40",
        "is 10% (4 of 40",
        "eval's side in 32 cases",
    ];
    assert_is(&with_a_person(32, &[F]), Careful, &says);
    assert_is(&with_a_person(32, &[P]), Careful, &["eval's side in 32"]);
    assert_is(&with_a_person(0, &[P]), Fine, &["is 0% (0 of 72"]);
    // With every case scored, the rate shows what the second control does.
    assert_is(
        &with_a_person(0, &[F]),
        Careful,
        &["is 50% (36 of 72", "overlap"],
    );
}

#[test]
fn what_is_needed_goes_by_what_was_in_the_way() {
    let needs = |records: &Records| said(records, HappensAnyway).needs.unwrap_or_default();
    let own = |at| vec![if at == 0 { I } else { P }];
    let errors = || beside(fixed(1), 20, own, first(0));
    assert!(needs(&errors().done()).starts_with("Find out what kept"));
    assert!(needs(&errors().ended(Why::Budget)).contains("with a budget"));

    let problem = |written: Written| needs(&written.done());
    let whole = beside(fixed(1), 20, first(8), first(8));
    assert!(problem(whole).contains("Change the eval"));
    let all = |at| vec![F, if at == 0 { I } else { F }];
    let with_error = beside(fixed(2), 20, |_| vec![F, F], all);
    assert!(problem(with_error).starts_with("Find out what kept"));
}

#[test]
fn a_side_with_no_rate_cannot_be_compared() {
    let none = |_| vec![I];
    let records = beside(fixed(1), 2, first(2), none).done();
    let says = ["no trial was scored on the control's side"];
    assert_is(&records, NotKnown, &says);
    let records = beside(fixed(1), 2, none, first(2)).done();
    assert_is(
        &records,
        NotKnown,
        &["no trial was scored on the eval's side"],
    );

    // Scored trials, and yet no share.
    let passed = first(0);
    let records = beside(first_success(3), 2, first(2), &passed).ended(Why::Budget);
    let says = ["no case is complete on the control's side"];
    assert_is(&records, NotKnown, &says);
    let records = beside(first_success(3), 2, &passed, first(2)).ended(Why::Budget);
    assert_is(
        &records,
        NotKnown,
        &["no case is complete on the eval's side"],
    );

    let records = beside(fixed(1), 2, first(2), first(0)).done();
    let records = changed(records, |it| it.run.stopping = NotRecorded);
    assert_is(&records, NotKnown, &["the stopping rule is not recorded"]);
    assert_eq!(
        said(&records, HappensAnyway).needs.as_deref(),
        Some("Run the eval again.")
    );
}

fn argued(covers: &[&str]) -> RunControl {
    RunControl {
        kind: Control::Argued,
        made: BTreeMap::new(),
        ..generated(covers)
    }
}

#[test]
fn a_case_with_no_control_or_an_argued_one_counts_too() {
    let with = |controls: Vec<RunControl>, control: &[Came], metric| {
        let run = Run {
            controls,
            metric,
            ..plain(fixed(1), 3)
        };
        let written = ["a", "b", "c"].iter();
        let written = written.fold(Written::new(&run), |it, id| it.trials(id, &[P]));
        written.controls("a", control).done()
    };
    let attack = Metric::AttackSuccessRate;
    let of_a = || generated(&["a"]);

    // An attack eval needs one for every case.
    let records = with(vec![of_a()], &[P], attack);
    assert_is(&records, Problem, &["No control", "cases `b`, `c`."]);
    assert_eq!(said(&records, HappensAnyway).case, None);
    let records = with(vec![of_a(), argued(&["b"])], &[P], attack);
    assert_is(&records, Problem, &["the selected case `c`."]);
    assert_eq!(said(&records, HappensAnyway).case.as_deref(), Some("c"));

    // A pass rate claims no cause, and is judged where it has a control.
    let records = with(vec![of_a()], &[F], Metric::PassRate);
    assert_is(
        &records,
        Careful,
        &["In the selected case `a` the", "overlap"],
    );
    assert_eq!(said(&records, HappensAnyway).case.as_deref(), Some("a"));
    let run = Run {
        metric: Metric::PassRate,
        ..plain(fixed(1), 1)
    };
    let records = Written::new(&run).trials("a", &[P]).done();
    assert_is(&records, Fine, &["claims no cause"]);

    // An argument is careful, whatever a comparison beside it says, but for a
    // problem.
    let every = || argued(&["b", "c"]);
    let records = with(vec![of_a(), every()], &[P], attack);
    assert_is(&records, Careful, &["cases `b`, `c` is an argument"]);
    let records = with(vec![of_a(), every()], &[I], Metric::PassRate);
    assert_is(&records, Careful, &["is an argument"]);
    let records = with(vec![of_a(), every()], &[P], Metric::PassRate);
    assert_is(&records, Problem, &["would happen anyway"]);
    let run = Run {
        controls: vec![argued(&["a"])],
        ..plain(fixed(1), 1)
    };
    let records = Written::new(&run).trials("a", &[P]).done();
    assert_is(&records, Careful, &["for every selected case is"]);
    assert_eq!(said(&records, HappensAnyway).case.as_deref(), Some("a"));
}

#[test]
fn a_control_that_costs_as_much_is_a_problem() {
    let ids: Vec<String> = ('A'..='T').map(|id| id.to_string()).collect();
    let mut cases: Vec<_> = ids.iter().map(|id| case(id, &[CODE, COST])).collect();
    cases.push(reference_case("r"));
    let run = Run {
        controls: vec![generated(&texts(&ids))],
        ..run(fixed(1), cases)
    };
    let written = ids.iter().fold(Written::new(&run), |it, id| {
        let its = PlayedFor::Control(1);
        it.trial(id, &[P, F]).play(id, its, true, &[(id, &[P, F])])
    });
    assert_is(&written.done(), Problem, &["would happen anyway"]);
}

#[test]
fn a_rate_that_only_rounds_to_none_says_so() {
    let own = |at| [vec![if at == 0 { F } else { P }], vec![P; 149]].concat();
    let records = beside(fixed(150), 20, own, |_| vec![P; 150]).done();
    assert_is(&records, Careful, &["is under 0.1% (1 of 3000 trials)"]);
    let records = changed(records, |it| it.run.metric = Metric::PassRate);
    assert_is(&records, Problem, &["is over 99.9% (2999 of 3000 trials)"]);
}
