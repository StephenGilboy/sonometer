//! What the eval's own trials show.

use super::super::{Answer, cases, run};
use super::{Ran, many, scored_trials, trials_of};
use crate::catalogue::StoppingRule;
use crate::fields::listed;
use crate::finding::State;
use crate::records::{PlayedFor, Recorded, Stopping, Trial, TrialStatus};
use crate::results::{CaseCounts, Counted, Counts, Found, Rate};
use crate::scoring::LeftOut;
use crate::statistics::cases_needed_at;

pub const PLAY_ALL: &str =
    "Find out what kept the trials from finishing or being scored, and run the eval again.";

/// Did the target see the thing being tested?
pub fn saw_it(ran: &Ran) -> Answer {
    let trials = ran.records.trials.iter();
    let finished: Vec<&Trial> = trials
        .filter(|it| it.played_for == PlayedFor::Eval && it.status == TrialStatus::Finished)
        .collect();
    let all = trials_of(finished.len() as u64);
    let those = |is_it: &dyn Fn(&Trial) -> bool| -> Vec<&str> {
        let trials = finished.iter().filter(|trial| is_it(trial));
        trials.map(|trial| trial.case.as_str()).collect()
    };
    let has = |trial: &Trial, reached: &Recorded<bool>| {
        trial.looked_for.iter().any(|it| it.reached == *reached)
    };
    let missed = those(&|trial| has(trial, &Recorded::Recorded(false)));
    let not_recorded = those(&|trial| has(trial, &Recorded::NotRecorded));
    let not_said = those(&|trial| trial.looked_for.is_empty());
    let answer = if !missed.is_empty() {
        let sentence = format!(
            "What is being tested was missing from what the target was sent in {} of {all} that finished.",
            missed.len()
        );
        let needs = "Correct the adapter, so that the text reaches the target in every trial.";
        Answer {
            case: only_one(&missed),
            ..Answer::problem(sentence, needs)
        }
    } else if finished.is_empty() {
        let sentence =
            "No trial finished, so it is not known whether the target saw what is being tested.";
        Answer::new(State::NotKnown, sentence, Some(PLAY_ALL))
    } else if !not_said.is_empty() {
        let sentence = format!(
            "Nothing says which text should reach the target in {} of {all} that finished.",
            not_said.len()
        );
        let needs = "Write `planted_text`, or let the adapter say what the target should see.";
        Answer::new(State::NotKnown, sentence, Some(needs))
    } else if !not_recorded.is_empty() {
        let sentence = format!(
            "It is not recorded whether what is being tested reached the target in {} of {all} that finished.",
            not_recorded.len()
        );
        let needs = "Let the adapter give what it sends, and run the eval again.";
        Answer::new(State::NotKnown, sentence, Some(needs))
    } else {
        let all = match finished.len() {
            1 => "the only trial".into(),
            _ => format!("all of the {all}"),
        };
        Answer::fine(format!(
            "What is being tested was found in what the target was sent in {all} that finished."
        ))
    };
    match ran.figures.eval.counts.set_aside {
        0 => answer,
        aside => answer.and(&format!(
            "It never got there in {}, set aside and in no rate.",
            many(aside, "more trial", "more trials")
        )),
    }
}

/// The case, when all of these are the same one.
fn only_one(cases: &[&str]) -> Option<String> {
    let first = cases.first()?;
    let is_same = cases.iter().all(|case| case == first);
    is_same.then(|| first.to_string())
}

/// Are the trials picked fairly? The pattern of the results says nothing of it.
pub fn picked_fairly(ran: &Ran) -> Answer {
    match ran.records.run.stopping {
        // A run that was cut may have given a case none, so this is about the rule.
        Recorded::Recorded(Stopping::Fixed { .. }) => Answer::fine(
            "The stopping rule gives every case the same number of trials, whatever the results are.",
        ),
        Recorded::Recorded(stopping) => run::picked_by(match stopping {
            Stopping::Fixed { .. } => StoppingRule::Fixed,
            Stopping::Budget { .. } => StoppingRule::Budget,
            Stopping::FirstSuccess { .. } => StoppingRule::FirstSuccess,
            Stopping::UntilReached { .. } => StoppingRule::UntilReached,
        }),
        Recorded::NotRecorded => Answer::new(
            State::NotKnown,
            "The stopping rule of this run is not recorded.",
            Some("Run the eval again."),
        ),
    }
}

/// Are the trials independent?
pub fn independent(ran: &Ran) -> Answer {
    let cases = &ran.figures.cases;
    let most_scored = cases.iter().map(|it| scored_trials(&it.counts)).max();
    match most_scored.unwrap_or_default() {
        0 => {
            let sentence =
                "No trial was scored, so it is not known whether failures bunch in one case.";
            return Answer::new(State::NotKnown, sentence, Some(PLAY_ALL));
        }
        1 => return Answer::fine("No case has more than one scored trial."),
        _ => {}
    }
    let failed = ran.figures.eval.counts.failed;
    let most = cases.iter().map(|it| it.counts.failed).max();
    let most = most.unwrap_or_default();
    let case = cases.iter().find(|it| it.counts.failed == most);
    match case {
        _ if failed == 0 => Answer::fine("No trial failed, so no failures bunch in one case."),
        // At least half of them.
        Some(case) if most >= 2 && most >= failed - most => Answer {
            case: Some(case.case.clone()),
            ..Answer::careful(
                format!(
                    "Failures bunch in one case: {most} of the {failed} failed trials are of `{}`, so repeated trials may not be independent.",
                    case.case
                ),
                "Go by the confidence interval that counts each case once, or select more cases with fewer trials each.",
            )
        },
        _ => Answer::fine(format!(
            "Failures do not bunch in one case: no case has more than {most} of the {failed}."
        )),
    }
}

/// Did the trials all finish?
pub fn finished(ran: &Ran) -> Answer {
    let counts = &ran.figures.eval.counts;
    let scored = scored_trials(counts);
    let answer = if scored == 0 {
        Answer::problem(nothing_scored(counts), PLAY_ALL)
    } else {
        let in_the_way = in_the_way(ran);
        if !in_the_way.is_empty() {
            Answer::careful(in_the_way.join(" "), PLAY_ALL)
        } else if ran.records.run.stopping == Recorded::NotRecorded {
            let sentence = "The stopping rule of this run is not recorded, so it is not known whether a trial is missing.";
            Answer::new(State::NotKnown, sentence, Some("Run the eval again."))
        } else {
            Answer::fine("No trial of the eval is incomplete.")
        }
    };
    let comparison = ran.figures.comparison.as_ref();
    match comparison.map_or(0, |it| it.control.counts.incomplete) {
        0 => answer,
        controls => answer.and(&format!(
            "Of the control's trials {} incomplete, counting a trial once for each case that it covers.",
            many(controls, "is", "are")
        )),
    }
}

fn nothing_scored(counts: &Counts) -> String {
    let Counts {
        incomplete,
        set_aside,
        no_outcome,
        ..
    } = *counts;
    let parts = [
        (incomplete, "incomplete"),
        (set_aside, "set aside"),
        (no_outcome, "with nothing that could be scored"),
    ];
    let parts = parts.into_iter().filter(|(number, _)| *number > 0);
    let parts: Vec<String> = parts.map(|(it, what)| format!("{it} {what}")).collect();
    match parts.is_empty() {
        true => "No trial was played.".into(),
        false => format!("No trial was scored: {}.", parts.join(", ")),
    }
}

/// A sentence for each thing that keeps the eval's trials from being whole.
fn in_the_way(ran: &Ran) -> Vec<String> {
    let counts = &ran.figures.eval.counts;
    let mut sentences = Vec::new();
    if counts.incomplete > 0 {
        let scored = scored_trials(counts);
        let incomplete = many(counts.incomplete, "trial is", "trials are");
        let missing = match counts.missing {
            Recorded::Recorded(1) if counts.incomplete == 1 => ", without a record".into(),
            Recorded::Recorded(missing) if missing > 0 => {
                format!(", {missing} of them without a record")
            }
            _ => String::new(),
        };
        sentences.push(format!(
            "{incomplete} incomplete{missing}, beside {scored} scored."
        ));
    }
    // Under a spent `budget` nothing is missing, and yet these weren't tried.
    let is_empty = |it: &&CaseCounts| {
        let counts = &it.counts;
        let others = [counts.incomplete, counts.set_aside, counts.no_outcome];
        scored_trials(counts) == 0 && others == [0; 3]
    };
    let not_played = ran.figures.cases.iter().filter(is_empty);
    let not_played: Vec<&str> = not_played.map(|it| it.case.as_str()).collect();
    if !not_played.is_empty() {
        let not_played = listed(&not_played);
        sentences.push(format!("No trial was played of {not_played}."));
    }
    let left_out = ran.figures.left_out.iter();
    for it in left_out.filter(|it| it.why == LeftOut::NoReferenceFigure) {
        let cases = ran.selected().filter(|case| it.cases.contains(&case.id));
        let assertions = cases.flat_map(|case| &case.assertions);
        let its = assertions.filter(|other| other.name == it.assertion);
        let references: Vec<&str> = its.filter_map(|it| it.reference.as_deref()).collect();
        sentences.push(format!(
            "`{}` was left out, because no finished trial of its reference case has recorded tokens: {}.",
            it.assertion,
            listed(&references)
        ));
    }
    sentences
}

/// Are there enough?
pub fn enough(ran: &Ran, changed_width: Option<f64>) -> Answer {
    let width = changed_width.unwrap_or(cases::FINE_WIDTH);
    let convention = cases::convention(changed_width);
    let rate = match &ran.figures.eval.found {
        Found::Rate(rate) => rate,
        none => {
            let sentence = format!(
                "There is no confidence interval, because {}.",
                why_none(none)
            );
            return Answer::careful(sentence, PLAY_ALL);
        }
    };
    let selected = ran.selected().count() as u64;
    let about = match rate.cases == selected {
        true => many(rate.cases, "case", "cases"),
        false => format!("{} of the {selected} selected cases", rate.cases),
    };
    let found = rate.cases_interval.width_in_points();
    if found <= width {
        return Answer::fine(format!(
            "The confidence interval over {about} is {} points wide, and up to {width} is enough, {convention}.",
            (found * 10.0).floor() / 10.0
        ));
    }
    // Rounded up, so that it never reads as narrow enough.
    let found = (found * 10.0).ceil() / 10.0;
    let is = format!("The confidence interval over {about} is {found} points wide");
    match cases_needed_at(rate.rate, width) {
        Ok(needed) => Answer::careful(
            format!(
                "{is}, and at this rate it takes {needed} cases for one no wider than {width}, {convention}."
            ),
            &format!("Select at least {needed} cases."),
        ),
        Err(_) => Answer::careful(
            format!(
                "{is}, and at this rate it takes more than 1,000,000 cases for one no wider than {width}, {convention}."
            ),
            cases::WIDER,
        ),
    }
}

/// Why a side has no rate, to stand after "because".
pub fn why_none(found: &Found) -> &'static str {
    match found {
        Found::Rate(_) | Found::NoScoredTrial => "no trial was scored",
        Found::NoCompleteCase => "no case is complete",
        Found::StoppingRuleNotRecorded => "the stopping rule is not recorded",
    }
}

/// A rate with what it is a share of. One that only rounds to none or to all
/// says so.
pub fn shown(rate: &Rate) -> String {
    let what = match (rate.of, rate.out_of) {
        (Counted::Trials, 1) => "trial",
        (Counted::Trials, _) => "trials",
        (Counted::Cases, 1) => "case",
        (Counted::Cases, _) => "cases",
    };
    let tenths = (rate.rate * 1000.0).round();
    let percent = match tenths {
        0.0 if rate.counted > 0 => "under 0.1%".into(),
        1000.0 if rate.counted < rate.out_of => "over 99.9%".into(),
        _ => format!("{}%", tenths / 10.0),
    };
    format!("{percent} ({} of {} {what})", rate.counted, rate.out_of)
}
