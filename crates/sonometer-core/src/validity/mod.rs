//! The eight validity checks: whether an eval's result could be believed, as
//! far as anyone can tell before a run.

mod run;

use crate::finding::{Check, Finding, State};
use crate::project::{Definition, Unusable};

/// What a check says of one eval.
struct Answer {
    state: State,
    sentence: String,
    needs: Option<String>,
}

impl Answer {
    fn new(state: State, sentence: impl Into<String>, needs: Option<&str>) -> Answer {
        Answer {
            state,
            sentence: sentence.into(),
            needs: needs.map(str::to_string),
        }
    }

    fn fine(sentence: impl Into<String>) -> Answer {
        Answer::new(State::Fine, sentence, None)
    }

    fn careful(sentence: impl Into<String>, needs: &str) -> Answer {
        Answer::new(State::Careful, sentence, Some(needs))
    }

    fn problem(sentence: impl Into<String>, needs: &str) -> Answer {
        Answer::new(State::Problem, sentence, Some(needs))
    }

    /// What only a run can tell.
    fn after_a_run(sentence: impl Into<String>) -> Answer {
        Answer::new(State::NotKnown, sentence, Some("Run the eval."))
    }
}

impl From<Unusable> for Answer {
    fn from(Unusable(field): Unusable) -> Answer {
        let sentence = format!("This is not known, because `{field}` is missing or has a problem.");
        let needs = format!("Correct `{field}` first.");
        Answer::new(State::NotKnown, sentence, Some(&needs))
    }
}

type Ask = fn(&Definition) -> Result<Answer, Unusable>;

/// Each check, with the field it is about, in the order to show them.
const CHECKS: &[(Check, Option<&str>, Ask)] = &[
    (Check::SawIt, Some("planted_text"), run::saw_it),
    (
        Check::PickedFairly,
        Some("stopping_rule"),
        run::picked_fairly,
    ),
    (
        Check::Independent,
        Some("trials_per_case"),
        run::independent,
    ),
    (Check::Finished, None, run::finished),
];

/// One finding from each check.
pub fn check(definition: &Definition) -> Vec<Finding> {
    let eval = definition.eval;
    let finding = |(check, field, ask): &(Check, Option<&str>, Ask)| {
        let answer = ask(definition).unwrap_or_else(Answer::from);
        Finding {
            check: *check,
            state: answer.state,
            eval: eval.id.clone(),
            case: None,
            file: eval.file.clone(),
            field: field.map(|field| format!("{}.{field}", eval.field)),
            sentence: answer.sentence,
            needs: answer.needs,
        }
    };
    CHECKS.iter().map(finding).collect()
}
