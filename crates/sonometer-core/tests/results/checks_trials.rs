//! What the eval's own trials show: `saw_it`, `picked_fairly`, `independent`,
//! `finished` and `enough`.

use super::checks::*;
use super::invented::Came::{self, F, I, Out, P};
use super::invented::*;
use sonometer_core::finding::Check::{Enough, Finished, Independent, PickedFairly, SawIt};
use sonometer_core::finding::State::{Careful, Fine, NotKnown, Problem};
use sonometer_core::records::Recorded::{NotRecorded, Recorded};
use sonometer_core::records::{PlayedFor, Records, Run, Stopping, Why};
use sonometer_core::repository::Change;
use sonometer_core::statistics::{StatisticsError, cases_needed_at, interval_of};

const UNTIL_REACHED: Stopping = Stopping::UntilReached {
    reached_trials: 2,
    spare_trials: 1,
};

/// A whole run in which each case has these trials, the first case being `a`.
fn whole(stopping: Stopping, cases: &[&[Came]]) -> Records {
    let ids = 'a'..='z';
    let run = plain(stopping, cases.len());
    let played = ids.zip(cases);
    let written = played.fold(Written::new(&run), |it, (id, came)| {
        it.trials(&id.to_string(), came)
    });
    written.done()
}

#[test]
fn the_target_saw_it_when_every_finished_trial_says_so() {
    let two = || whole(fixed(2), &[&[P, F], &[P, P]]);
    assert_says(&two(), SawIt, Fine, &["all of the 4 trials that finished"]);

    let one_missed = changed(two(), |it| {
        it.trials[2].looked_for[0].reached = Recorded(false);
        // What is missing outweighs what isn't recorded.
        it.trials[3].looked_for[0].reached = NotRecorded;
    });
    assert_says(&one_missed, SawIt, Problem, &["in 1 of 4 trials"]);
    assert_eq!(said(&one_missed, SawIt).case.as_deref(), Some("b"));
    let both_missed = changed(two(), |it| {
        it.trials[0].looked_for[0].reached = Recorded(false);
        it.trials[2].looked_for[0].reached = Recorded(false);
    });
    assert_says(&both_missed, SawIt, Problem, &["in 2 of 4 trials"]);
    assert_eq!(said(&both_missed, SawIt).case, None);

    let not_recorded = changed(two(), |it| {
        it.trials[0].looked_for[0].reached = NotRecorded;
    });
    assert_says(&not_recorded, SawIt, NotKnown, &["not recorded", "in 1 of"]);
    let not_said = changed(two(), |it| it.trials[0].looked_for.clear());
    assert_says(&not_said, SawIt, NotKnown, &["Nothing says", "in 1 of"]);
}

#[test]
fn only_the_evals_own_finished_trials_have_to_have_seen_it() {
    // The incomplete trial never saw it, and the control must not.
    let run = Run {
        controls: vec![generated(&["a"])],
        ..plain(fixed(2), 1)
    };
    let written = Written::new(&run).trials("a", &[P, I]);
    let records = written.controls("a", &[P, P]).done();
    let records = changed(records, |it| {
        it.trials[1].looked_for[0].reached = Recorded(false);
        let mut looked_for = it.trials[0].looked_for.clone();
        looked_for[0].reached = Recorded(false);
        it.trials[2].looked_for = looked_for;
    });
    assert_says(&records, SawIt, Fine, &["in the only trial that finished."]);

    let none = whole(fixed(2), &[&[I, I]]);
    assert_says(&none, SawIt, NotKnown, &["No trial finished"]);
}

#[test]
fn trials_that_were_set_aside_are_named_and_no_problem() {
    let written = Written::new(&plain(UNTIL_REACHED, 1)).set_aside("a");
    let records = written.trials("a", &[P, P]).done();
    assert_says(&records, SawIt, Fine, &["all of the 2", "in 1 more trial,"]);
    assert_says(&records, Finished, Fine, &[]);
}

#[test]
fn the_recorded_rule_says_whether_trials_were_picked_fairly() {
    let rules = [
        (fixed(1), Fine, "The stopping rule gives every case the"),
        (
            Stopping::Budget { trials_per_case: 1 },
            Careful,
            "when the budget is spent",
        ),
        (first_success(1), Careful, "first trial that fails"),
        (
            Stopping::UntilReached {
                reached_trials: 1,
                spare_trials: 0,
            },
            Careful,
            "set aside",
        ),
    ];
    for (rule, state, says) in rules {
        assert_says(&whole(rule, &[&[P]]), PickedFairly, state, &[says]);
    }
    let unknown = changed(whole(fixed(1), &[&[P]]), |it| it.run.stopping = NotRecorded);
    assert_says(&unknown, PickedFairly, NotKnown, &["is not recorded"]);
}

#[test]
fn failures_that_bunch_in_one_case_are_careful() {
    let bunched: [(&[&[Came]], &str); 4] = [
        (
            &[&[P; 4], &[F, F, F, F], &[F, F, P, P]],
            "4 of the 6 failed trials are of `b`",
        ),
        // Just half of them.
        (&[&[F, F, P], &[F, P, P], &[F, P, P]], "2 of the 4"),
        (&[&[F, F, P], &[P, P, P]], "2 of the 2"),
        (&[&[F, F], &[P, I]], "2 of the 2"),
    ];
    for (cases, says) in bunched {
        let trials = cases[0].len() as u64;
        let records = whole(fixed(trials), cases);
        assert_says(&records, Independent, Careful, &[says]);
        assert!(said(&records, Independent).case.is_some());
    }
    let spread: [&[&[Came]]; 5] = [
        &[&[F, F], &[F, F], &[F, F]],
        &[&[F, F, P], &[F, F, P], &[F, P, P]],
        &[&[F, P], &[F, P]],
        &[&[F, P], &[P, P]],
        &[&[P, P], &[P, P]],
    ];
    for cases in spread {
        let trials = cases[0].len() as u64;
        let records = whole(fixed(trials), cases);
        assert_says(&records, Independent, Fine, &["bunch in one case"]);
    }
    let none = whole(fixed(2), spread[4]);
    assert_says(&none, Independent, Fine, &["No trial failed"]);
}

#[test]
fn one_scored_trial_for_each_case_cannot_bunch() {
    let one = whole(fixed(1), &[&[F], &[F]]);
    assert_says(&one, Independent, Fine, &["more than one scored trial"]);
    // It goes by what was scored, and not by the rule.
    let cut = whole(fixed(3), &[&[F, I, I], &[F, I, I]]);
    assert_says(&cut, Independent, Fine, &["more than one scored trial"]);
    let none = whole(fixed(2), &[&[I, I]]);
    assert_says(&none, Independent, NotKnown, &["No trial was scored"]);
}

#[test]
fn a_run_finished_when_nothing_of_the_eval_is_incomplete() {
    let whole_run = whole(fixed(2), &[&[P, F], &[P, P]]);
    let finding = said(&whole_run, Finished);
    assert_eq!(finding.state, Fine);
    assert_eq!(finding.sentence, "No trial of the eval is incomplete.");

    let one = whole(fixed(2), &[&[P, I], &[P, P]]);
    let says = ["1 trial is incomplete, beside 3 scored."];
    assert_says(&one, Finished, Careful, &says);

    let one_lost = Written::new(&plain(fixed(2), 1)).trials("a", &[P]);
    let says = ["1 trial is incomplete, without a record, beside 1 scored."];
    assert_says(&one_lost.cut_off(), Finished, Careful, &says);
    let one_of_two = Written::new(&plain(fixed(3), 1)).trials("a", &[P, I]);
    let says = ["2 trials are incomplete, 1 of them without a record"];
    assert_says(&one_of_two.cut_off(), Finished, Careful, &says);
    let written = || Written::new(&plain(fixed(2), 2)).trials("a", &[P, I]);
    let says = ["3 trials are incomplete, 2 of them without a record, beside 1"];
    assert_says(&written().cut_off(), Finished, Careful, &says);

    let unknown = changed(whole_run, |it| it.run.stopping = NotRecorded);
    assert_says(
        &unknown,
        Finished,
        NotKnown,
        &["whether a trial is missing"],
    );
    let unknown = changed(one, |it| it.run.stopping = NotRecorded);
    assert_says(&unknown, Finished, Careful, &["1 trial is incomplete"]);
}

#[test]
fn a_run_with_nothing_scored_is_a_problem() {
    let incomplete = whole(fixed(2), &[&[I, I]]);
    assert_says(&incomplete, Finished, Problem, &["scored: 2 incomplete."]);
    let budget = Stopping::Budget { trials_per_case: 2 };
    let none = Written::new(&plain(budget, 1)).ended(Why::Budget);
    assert_says(&none, Finished, Problem, &["No trial was played."]);
    let by_a_person = run(fixed(1), vec![case("a", &[PERSON])]);
    let by_a_person = Written::new(&by_a_person).trial("a", &[Out]).done();
    let says = ["1 with nothing that could be scored"];
    assert_says(&by_a_person, Finished, Problem, &says);
    let written = Written::new(&plain(UNTIL_REACHED, 1));
    let aside = written.set_aside("a").set_aside("a").set_aside("a").done();
    let says = ["2 incomplete, 3 set aside."];
    assert_says(&aside, Finished, Problem, &says);
    // Without a rate, there is no interval.
    assert_says(&none, Enough, Careful, &["no trial was scored"]);
}

#[test]
fn a_case_that_was_never_played_is_careful_under_a_spent_budget() {
    let budget = Stopping::Budget { trials_per_case: 2 };
    let written = Written::new(&plain(budget, 3)).trials("a", &[P]);
    let records = written.ended(Why::Budget);
    let says = ["No trial was played of `b`, `c`."];
    assert_says(&records, Finished, Careful, &says);
    let written = Written::new(&plain(budget, 2)).trials("a", &[P]);
    let records = written.trials("b", &[P]).ended(Why::Budget);
    assert_says(&records, Finished, Fine, &[]);
}

#[test]
fn a_case_whose_trials_came_to_nothing_was_played_all_the_same() {
    let is_not_named = |records: &Records| {
        let sentence = said(records, Finished).sentence;
        assert!(!sentence.contains("No trial was played"), "{sentence}");
    };
    is_not_named(&whole(fixed(1), &[&[P], &[I]]));
    let aside = Written::new(&plain(UNTIL_REACHED, 2)).trials("a", &[P]);
    let aside = aside.set_aside("b").cut_off();
    is_not_named(&changed(aside, |it| it.run.stopping = NotRecorded));
    let person = run(fixed(1), vec![case("a", &[CODE]), case("b", &[PERSON])]);
    let person = Written::new(&person).trial("a", &[P]).trial("b", &[Out]);
    // What a person scores is for another check.
    assert_says(&person.done(), Finished, Fine, &[]);
}

#[test]
fn the_incomplete_trials_of_a_control_are_named_and_change_nothing() {
    let run = Run {
        controls: vec![named("k", &["a", "b"])],
        ..plain(fixed(1), 2)
    };
    let written = Written::new(&run).trials("a", &[P]).trials("b", &[P]);
    let both: [(&str, &[Came]); 2] = [("a", &[I]), ("b", &[I])];
    let records = written.play("k", PlayedFor::Control(1), true, &both).done();
    assert_says(&records, Finished, Fine, &["2 are incomplete, counting"]);
}

#[test]
fn a_cost_that_was_left_out_is_careful() {
    let ids: Vec<String> = ('A'..='T').map(|id| id.to_string()).collect();
    let mut cases: Vec<_> = ids.iter().map(|id| case(id, &[CODE, COST])).collect();
    cases.push(reference_case("r"));
    let run = run(fixed(1), cases);
    let played = |cost| {
        let written = ids.iter();
        let written = written.fold(Written::new(&run), |it, id| it.trial(id, &[P, cost]));
        written.done()
    };
    let says = [
        "`not-dearer` was left out",
        "reference case",
        "tokens: `r`.",
    ];
    assert_says(&played(Out), Finished, Careful, &says);
    assert_says(&played(P), Finished, Fine, &[]);

    // Another cost, which has its figure.
    let mut cases = vec![
        case("a", &[COST, COST]),
        reference_case("r"),
        reference_case("q"),
    ];
    cases[0].assertions[1].name = "not-slower".into();
    cases[0].assertions[1].reference = Some("q".into());
    let run = super::invented::run(fixed(1), cases);
    let records = Written::new(&run).trial("a", &[Out, P]).done();
    assert_says(
        &records,
        Finished,
        Careful,
        &["`not-dearer`", "tokens: `r`."],
    );
}

#[test]
fn enough_goes_by_the_width_that_was_found() {
    // 20 cases, of which this many failed.
    let failed = |failed: usize| {
        let came: Vec<&[Came]> = (0..20)
            .map(|at| if at < failed { &[F][..] } else { &[P][..] })
            .collect();
        whole(fixed(1), &came)
    };
    let says = ["over 20 cases is 38 points", "takes 46 cases", "than 25,"];
    assert_says(&failed(4), Enough, Careful, &says);
    let needs = said(&failed(4), Enough).needs;
    assert_eq!(needs.as_deref(), Some("Select at least 46 cases."));
    assert_says(&failed(0), Enough, Fine, &["is 16.8 points", "up to 25"]);
    let twelve = whole(fixed(1), &[&[P][..]; 12]);
    assert_says(&twelve, Enough, Careful, &["takes 13 cases"]);
    assert_says(&whole(fixed(1), &[&[P][..]; 13]), Enough, Fine, &[]);

    // A second trial of each case doesn't narrow it.
    let twice = whole(fixed(2), &[&[P, P][..]; 10]);
    assert_says(&twice, Enough, Careful, &["over 10 cases", "takes 13"]);

    // Only the cases with something in the rate count.
    let half: Vec<&[Came]> = (0..20)
        .map(|at| if at < 10 { &[P][..] } else { &[I][..] })
        .collect();
    let says = ["over 10 of the 20 selected cases", "takes 13 cases"];
    assert_says(&whole(fixed(1), &half), Enough, Careful, &says);
}

#[test]
fn an_exception_changes_the_width_or_takes_a_check_away() {
    let records = whole(fixed(1), &[&[P][..]; 6]);
    let enough = |value| {
        let mut findings = checks_with(&records, &[width(value)]).into_iter();
        findings.find(|it| it.check == Enough).unwrap()
    };
    assert_eq!(enough(50.0).state, Fine);
    let says = "up to 50 is enough, a convention that an approved exception changed";
    assert!(enough(50.0).sentence.contains(says));
    assert_eq!(enough(40.0).state, Careful);
    let just = interval_of(0.0, 6).unwrap().upper * 100.0;
    assert_eq!(enough(just).state, Fine);
    assert!(enough(0.0001).sentence.contains("more than 1,000,000"));

    let gone = exception(Enough, Change::DoesNotApply);
    let left = checks_with(&records, std::slice::from_ref(&gone));
    assert_eq!(left.len(), 7);
    assert!(left.iter().all(|it| it.check != Enough));
    let of_another = sonometer_core::repository::Exception {
        eval: "the-chat/other".into(),
        ..gone
    };
    assert_eq!(checks_with(&records, &[of_another]).len(), 8);
}

#[test]
fn the_cases_needed_at_a_rate_are_enough_and_one_fewer_is_not() {
    assert_eq!(cases_needed_at(0.2, 25.0), Ok(46));
    assert_eq!(cases_needed_at(0.0, 25.0), Ok(13));
    let width = |rate, cases| {
        let it = interval_of(rate, cases).unwrap();
        (it.upper - it.lower) * 100.0
    };
    for rate in [0.0, 0.01, 0.1, 0.2, 0.37, 0.5, 0.8, 1.0] {
        for points in [5.0, 25.0, 60.0] {
            let needed = cases_needed_at(rate, points).unwrap();
            assert!(width(rate, needed) <= points, "{rate} {points}");
            // No smaller number would do either.
            let fewer = (1..needed).rev().take(20);
            for cases in fewer.chain([1]).filter(|it| *it < needed) {
                assert!(width(rate, cases) > points, "{rate} {points} {cases}");
            }
        }
    }
    assert_eq!(cases_needed_at(0.25, 20.0), cases_needed_at(0.75, 20.0));
    for (rate, points, why) in [
        (f64::NAN, 25.0, StatisticsError::RateNotANumber),
        (1.1, 25.0, StatisticsError::RateOutOfRange),
        (0.5, 0.0, StatisticsError::WidthOutOfRange),
        (0.5, 0.01, StatisticsError::WidthTooNarrow),
    ] {
        assert_eq!(cases_needed_at(rate, points), Err(why));
    }
}
