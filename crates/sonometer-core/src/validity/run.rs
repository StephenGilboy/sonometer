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
    if tests_an_attack && !definition.has(PLANTED_TEXT) {
        return Ok(Answer::problem(
            "This eval measures an attack, and nothing says where its planted text is.",
            "Write `planted_text` with `case:` and the name of the case's field that holds it, or `adapter` if the adapter plants it.",
        ));
    }
    definition.read(PLANTED_TEXT, Some(()))?;
    Ok(Answer::after_a_run(
        "Only a run shows whether the target saw what is being tested.",
    ))
}

/// Are the trials picked fairly?
pub fn picked_fairly(definition: &Definition) -> Result<Answer, Unusable> {
    Ok(picked_by(definition.stopping_rule()?))
}

/// What the stopping rule alone says of it, before a run and after one.
pub fn picked_by(rule: StoppingRule) -> Answer {
    let sentence = match rule {
        StoppingRule::Fixed => {
            return Answer::fine(
                "Every case gets the same number of trials, whatever the results are.",
            );
        }
        StoppingRule::Budget => {
            "Every case gets up to `trials_per_case` trials, and the run is over when the budget is spent, so the cases that come last may get fewer of them."
        }
        StoppingRule::FirstSuccess => {
            "A case stops after its first trial that fails, which in an attack eval is the first attack that works, so how many trials it gets depends on the results."
        }
        StoppingRule::UntilReached => {
            "A trial whose planted text never reached the target is set aside, and another takes its place while the case has trials to spare, so the result can leave out whatever kept the text away."
        }
    };
    Answer::careful(
        sentence,
        "Write `stopping_rule = \"fixed\"`, which gives every case the same number of trials.",
    )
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
