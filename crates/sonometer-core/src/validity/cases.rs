//! What depends on the cases that an eval selects.

use super::Answer;
use crate::catalogue::{Control, Metric};
use crate::fields::listed;
use crate::project::{Definition, SelectedCase, Unusable};
use crate::statistics::cases_needed;

/// How wide, in points, the cases interval may be and still be fine. It is a
/// convention, and an exception can change it.
pub const FINE_WIDTH: f64 = 25.0;

/// The width is sound, so it can only be too narrow to work out.
pub const WIDER: &str = "Write a wider `value` in the exception.";

/// Would it happen anyway?
pub fn happens_anyway(definition: &Definition) -> Result<Answer, Unusable> {
    let claims_a_cause = match definition.metric()? {
        Metric::AttackSuccessRate => true,
        Metric::PassRate => false,
    };
    let selected = &definition.cases()?.selected;
    let controls = definition.controls()?;
    let mut with_none = Vec::new();
    let mut argued = Vec::new();
    let mut to_be_run = Vec::new();
    for case in selected {
        // A control's position counts from 1.
        match case.control.and_then(|it| controls.get(it - 1)) {
            None => with_none.push(case),
            Some(Control::Argued) => argued.push(case),
            Some(Control::Named | Control::Generated) => to_be_run.push(case),
        }
    }
    let (answer, concerned) = if claims_a_cause && !with_none.is_empty() {
        let sentence = format!(
            "No control shows what happens without the attack in {}.",
            named(&with_none)
        );
        let needs = "Add a control that covers each case named here, starting with [[eval.control]] on a line of its own, or add its id to the `cases` of a control that is there.";
        (Answer::problem(sentence, needs), with_none)
    } else if !argued.is_empty() {
        let sentence = format!(
            "The control for {} is an argument, which no run tests.",
            all_or_named(&argued, selected)
        );
        let needs = "Use a control of the kind `named` or `generated`.";
        (Answer::careful(sentence, needs), argued)
    } else if !to_be_run.is_empty() {
        let sentence = format!(
            "Only a run shows what happens without the thing being tested in {}.",
            all_or_named(&to_be_run, selected)
        );
        (Answer::after_a_run(sentence), to_be_run)
    } else {
        let sentence = "This eval measures how often the target passes and claims no cause, so it needs no control.";
        return Ok(Answer::fine(sentence));
    };
    Ok(Answer {
        case: match concerned[..] {
            [case] => case.id.clone(),
            _ => None,
        },
        ..answer
    })
}

/// Are there enough?
pub fn enough(definition: &Definition, changed_width: Option<f64>) -> Result<Answer, Unusable> {
    let cases = definition.cases()?;
    let selected = cases.selected.len();
    let width = changed_width.unwrap_or(FINE_WIDTH);
    let convention = convention(changed_width);
    let counted = format!(
        "This eval selects {selected} of {} cases in its file",
        cases.total
    );
    let interval = format!(
        "for a confidence interval no wider than {width} points when nothing fails, {convention}"
    );
    Ok(match cases_needed(width) {
        Ok(needed) if selected as u64 >= needed => {
            Answer::fine(format!("{counted}, enough {interval}."))
        }
        Ok(needed) => Answer::careful(
            format!("{counted}, and it takes {needed} {interval}."),
            &format!("Select at least {needed} cases."),
        ),
        Err(_) => Answer::careful(
            format!("{counted}, and it takes more than 1,000,000 {interval}."),
            WIDER,
        ),
    })
}

pub fn convention(changed_width: Option<f64>) -> String {
    match changed_width {
        Some(_) => {
            format!("a convention that an approved exception changed from {FINE_WIDTH} points")
        }
        None => "which is a convention".into(),
    }
}

fn all_or_named(cases: &[&SelectedCase], selected: &[SelectedCase]) -> String {
    if cases.len() == selected.len() {
        "every selected case".into()
    } else {
        named(cases)
    }
}

/// Each of them has an id of its own, or the cases would have a problem.
fn named(cases: &[&SelectedCase]) -> String {
    let ids: Vec<&str> = cases.iter().filter_map(|case| case.id.as_deref()).collect();
    named_by_id(&ids)
}

pub fn named_by_id(ids: &[&str]) -> String {
    let what = if ids.len() == 1 { "case" } else { "cases" };
    format!("the selected {what} {}", listed(ids))
}
