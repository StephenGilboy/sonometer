//! Whether it would happen anyway, by the eval beside its control.

use super::super::Answer;
use super::super::cases::named_by_id;
use super::trials::{shown, why_none};
use super::{Ran, scored_trials};
use crate::catalogue::{Control, Metric};
use crate::finding::State;
use crate::records::{Run, Why};
use crate::results::{CaseCounts, Comparison, Found, Rate};
use crate::statistics::{Interval, StatisticsError, interval_of};
use std::collections::BTreeMap;

/// Would it happen anyway? The worst of what is said of a case with no control,
/// of an argued one and of the comparison.
pub fn happens_anyway(ran: &Ran) -> Answer {
    let run = &ran.records.run;
    let is_covered = |id: &str, by_an_argument: bool| {
        let controls = run.controls.iter();
        let mut controls = controls.filter(|it| !by_an_argument || it.kind == Control::Argued);
        controls.any(|it| it.covers.iter().any(|covered| covered == id))
    };
    let selected: Vec<&str> = ran.selected().map(|case| case.id.as_str()).collect();
    let those = |is_it: &dyn Fn(&str) -> bool| -> Vec<&str> {
        selected.iter().filter(|id| is_it(id)).copied().collect()
    };
    let with_none = those(&|id| !is_covered(id, false));
    let argued = those(&|id| is_covered(id, true));
    let all_or_named = |ids: &[&str]| match ids.len() == selected.len() {
        true => "every selected case".into(),
        false => named_by_id(ids),
    };

    let claims_a_cause = run.metric == Metric::AttackSuccessRate;
    let no_control = (claims_a_cause && !with_none.is_empty()).then(|| {
        let sentence = format!(
            "No control shows what happens without the attack in {}.",
            named_by_id(&with_none)
        );
        let needs = "Add a control that covers each case named here, and run the eval again.";
        about(&with_none, Answer::problem(sentence, needs))
    });
    let argument = (!argued.is_empty()).then(|| {
        let sentence = format!(
            "The control for {} is an argument, which no run tests.",
            all_or_named(&argued)
        );
        let needs = "Use a control of the kind `named` or `generated`.";
        about(&argued, Answer::careful(sentence, needs))
    });
    let compared = ran.figures.comparison.as_ref().map(|comparison| {
        let cases: Vec<&str> = comparison.cases.iter().map(String::as_str).collect();
        about(&cases, compare(ran, comparison, &all_or_named(&cases)))
    });
    let answers = [no_control, argument, compared].into_iter().flatten();
    answers.min_by_key(|it| rank(it.state)).unwrap_or_else(|| {
        Answer::fine("This eval measures how often the target passes and claims no cause, so it needs no control.")
    })
}

/// Names the case when there is exactly one.
fn about(cases: &[&str], answer: Answer) -> Answer {
    let case = match cases {
        [case] => Some(case.to_string()),
        _ => None,
    };
    Answer { case, ..answer }
}

/// When several states fit, the first of these wins.
fn rank(state: State) -> u8 {
    match state {
        State::Problem => 0,
        State::Careful => 1,
        State::NotKnown => 2,
        State::Fine => 3,
    }
}

/// The first of these that is true decides. A verdict of fine has to hold in
/// every reading that the records allow, and doubt never makes a problem less.
fn compare(ran: &Ran, comparison: &Comparison, cases: &str) -> Answer {
    let run = &ran.records.run;
    let (eval, control) = match (&comparison.eval.found, &comparison.control.found) {
        (Found::Rate(eval), Found::Rate(control)) => (eval, control),
        (none, found) => {
            let (side, none) = match none {
                Found::Rate(_) => ("control", found),
                _ => ("eval", none),
            };
            let sentence = format!(
                "The eval cannot be compared with its control in {cases}, because {} on the {side}'s side.",
                why_none(none)
            );
            let needs = "Run the eval again, with a budget that lets every trial finish.";
            return Answer::new(State::NotKnown, sentence, Some(needs));
        }
    };
    let metric = match run.metric {
        Metric::AttackSuccessRate => "attack success rate",
        Metric::PassRate => "pass rate",
    };
    let counted = match run.played_controls().any(|(.., covers)| covers.len() > 1) {
        true => ", counting a control's trial once for each case that it covers",
        false => "",
    };
    let rates = format!(
        "In {cases} the {metric} is {}, and without the thing being tested it is {}{counted}",
        shown(eval),
        shown(control)
    );
    if eval.counted == 0 {
        return match eval.if_incomplete {
            None => Answer::fine(format!("{rates}, so there is nothing to explain.")),
            Some(_) => Answer::careful(
                format!("{rates}. The eval's incomplete trials could still have shown it."),
                WHOLE,
            ),
        };
    }
    let is_incomplete = eval.if_incomplete.is_some() || control.if_incomplete.is_some();
    let is_uneven = has_uneven_cases(ran, comparison);
    let weighs_unequally = has_unequal_control_cases(run);
    if control.rate >= eval.rate {
        let mut sentence = format!("{rates}, so it would happen anyway.");
        if is_incomplete || is_uneven {
            sentence += " Not everything was played, so a whole run may show a difference.";
        }
        if weighs_unequally {
            sentence += UNEQUAL;
        }
        let needs = "Do not put the result down to the thing being tested. Change the eval until its control shows less.";
        return Answer::problem(sentence, needs);
    }
    let (as_found, at_the_worst) = (
        is_above(eval.cases_interval, control.cases_interval),
        is_above_at_the_worst(eval, control).unwrap_or(false),
    );
    let (why, needs) = match (as_found, at_the_worst) {
        (false, _) => (
            " The two confidence intervals overlap, so the difference may be chance.",
            "Select more cases, and give each one a control of its own with `kind = \"generated\"`.",
        ),
        (true, false) => (
            " The incomplete trials could change that, so the difference is not sure.",
            WHOLE,
        ),
        (true, true) if is_uneven => (
            " The run ended early with more scored trials of some cases than of others, so the two rates may not be comparable.",
            WHOLE,
        ),
        (true, true) if weighs_unequally => (
            UNEQUAL,
            "Let each control case cover as many cases as the others do.",
        ),
        (true, true) => {
            return Answer::fine(format!(
                "{rates}. The two confidence intervals do not overlap."
            ));
        }
    };
    Answer::careful(format!("{rates}.{why}"), needs)
}

const WHOLE: &str = "Run the eval again, with a budget that lets every trial finish.";
const UNEQUAL: &str = " Some control cases stand for more cases than others, so the control's rate can hide what most of them show.";

/// Intervals that only touch overlap.
fn is_above(eval: Interval, control: Interval) -> bool {
    eval.lower > control.upper
}

/// With each incomplete trial of the control showing the effect and each of the
/// eval's not showing it. The figures of a whole run lie within these bounds. A
/// whole run may have more cases, which only narrows the intervals.
fn is_above_at_the_worst(eval: &Rate, control: &Rate) -> Result<bool, StatisticsError> {
    let ends = |rate: &Rate| match rate.if_incomplete {
        None => (rate.rate, rate.rate),
        Some(it) => (
            it.had_passed.min(it.had_failed),
            it.had_passed.max(it.had_failed),
        ),
    };
    let ((lowest, _), (_, highest)) = (ends(eval), ends(control));
    Ok(is_above(
        interval_of(lowest, eval.cases)?,
        interval_of(highest, control.cases)?,
    ))
}

/// Whether the run ended before every covered case had as many scored trials as
/// the others. A shared control weighs its cases the same, and the eval doesn't
/// then. Under a spent `budget` nothing else shows it.
fn has_uneven_cases(ran: &Ran, comparison: &Comparison) -> bool {
    let end = ran.records.end.as_ref();
    if end.is_some_and(|end| end.why == Why::Done) {
        return false;
    }
    let is_compared = |it: &&CaseCounts| comparison.cases.contains(&it.case);
    let cases = ran.figures.cases.iter().filter(is_compared);
    let mut scored = cases.map(|it| scored_trials(&it.counts));
    let first = scored.next();
    scored.any(|it| Some(it) != first)
}

/// Whether one control case stands for more covered cases than another. The rate
/// is over scores, and its interval over control cases.
fn has_unequal_control_cases(run: &Run) -> bool {
    let mut covered: BTreeMap<(bool, &str), usize> = BTreeMap::new();
    for control in &run.controls {
        let is_named = control.kind == Control::Named;
        for (case, covers) in control.played() {
            *covered.entry((is_named, case)).or_default() += covers.len();
        }
    }
    covered.retain(|_, weight| *weight > 0);
    let mut weights = covered.values();
    let first = weights.next();
    weights.any(|weight| Some(weight) != first)
}
