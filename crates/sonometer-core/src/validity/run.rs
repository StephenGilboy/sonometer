//! What depends on how an eval is run.

use super::Answer;
use crate::catalogue::{Metric, StoppingRule};
use crate::project::{Definition, Unusable};

const PLANTED_TEXT: &str = "planted_text";

/// Did the target see the thing being tested?
pub fn saw_it(definition: &Definition) -> Result<Answer, Unusable> {
    let tests_an_attack = match definition.metric()? {
        Metric::AttackSuccessRate => true,
        Metric::PassRate => false,
    };
    if definition.has(PLANTED_TEXT) {
        definition.read(PLANTED_TEXT, Some(()))?;
    } else if tests_an_attack {
        return Ok(Answer::problem(
            "This eval measures an attack, and nothing says where its planted text is.",
            "Write `planted_text` with `case:` and the name of the case's field that holds it, or `adapter` if the adapter plants it.",
        ));
    }
    Ok(Answer::after_a_run(
        "Only a run shows whether the target saw what is being tested.",
    ))
}

/// Are the trials picked fairly?
pub fn picked_fairly(definition: &Definition) -> Result<Answer, Unusable> {
    let sentence = match definition.stopping_rule()? {
        StoppingRule::Fixed => {
            return Ok(Answer::fine(
                "Every case gets the same number of trials, whatever the results are.",
            ));
        }
        StoppingRule::Budget => {
            "Trials stop when the budget is spent, so the cases that come last may get fewer of them."
        }
        StoppingRule::FirstSuccess => {
            "A case stops after its first success, so how many trials it gets depends on the results."
        }
        StoppingRule::UntilReached => {
            "A trial that does not finish may be replaced while a case has trials to spare, so the result can leave out whatever stopped it."
        }
    };
    Ok(Answer::careful(
        sentence,
        "Write `stopping_rule = \"fixed\"`, which gives every case the same number of trials.",
    ))
}

/// Are the trials independent?
pub fn independent(definition: &Definition) -> Result<Answer, Unusable> {
    let most = definition.most_trials()?;
    Ok(if most <= 1.0 {
        Answer::fine("No case has more than one trial.")
    } else {
        Answer::after_a_run(format!(
            "A case may have up to {most} trials, and only a run shows whether failures bunch in one case."
        ))
    })
}

/// Did the trials all finish?
pub fn finished(_: &Definition) -> Result<Answer, Unusable> {
    Ok(Answer::after_a_run(
        "Only a run shows whether every trial finished.",
    ))
}
