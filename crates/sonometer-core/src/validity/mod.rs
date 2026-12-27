//! The eight validity checks: whether an eval's result could be believed, as
//! far as anyone can tell before a run.

mod cases;
mod run;
mod scorers;

use crate::finding::{Check, Finding, State};
use crate::project::{Definition, Eval, Unusable};
use crate::repository::{Change, Exception, Threshold};

/// What a check says of one eval.
struct Answer {
    state: State,
    /// The path under the eval, when it is more exact than the check's own.
    field: Option<String>,
    /// The case's id, when exactly one case is concerned.
    case: Option<String>,
    sentence: String,
    needs: Option<String>,
}

impl Answer {
    fn new(state: State, sentence: impl Into<String>, needs: Option<&str>) -> Answer {
        Answer {
            state,
            field: None,
            case: None,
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

    /// What can't be told while there is something wrong `at` this place.
    fn not_known_until(because: &str, at: &str) -> Answer {
        let sentence = format!("This is not known, because {because}.");
        let needs = format!("Correct `{at}` first.");
        Answer::new(State::NotKnown, sentence, Some(&needs))
    }

    /// What only a run can tell.
    fn after_a_run(sentence: impl Into<String>) -> Answer {
        Answer::new(State::NotKnown, sentence, Some("Run the eval."))
    }
}

impl From<Unusable> for Answer {
    fn from(why: Unusable) -> Answer {
        let (because, at) = match why {
            Unusable::Field(field) => (format!("`{field}` is missing or has a problem"), field),
            Unusable::CaseFile(path) => (format!("the case file `{path}` cannot be read"), path),
            Unusable::PrivateCases => {
                let sentence =
                    "This is not known, because the case set is private and cannot be read here.";
                return Answer::new(State::NotKnown, sentence, None);
            }
            Unusable::HiddenControls => {
                let sentence = "This is not known, because a control may be in a field that Sonometer does not know.";
                let needs = "Correct the name of that field first, or remove it.";
                return Answer::new(State::NotKnown, sentence, Some(needs));
            }
            Unusable::ValidationSet(path) => {
                (format!("the validation set `{path}` cannot be read"), path)
            }
        };
        Answer::not_known_until(&because, &at)
    }
}

type Ask = fn(&Definition) -> Result<Answer, Unusable>;

/// Each check but `enough`, with the field it is about, in the order to show
/// them.
const CHECKS: &[(Check, Option<&str>, Ask)] = &[
    (Check::SawIt, Some("planted_text"), run::saw_it),
    (Check::HappensAnyway, Some("control"), cases::happens_anyway),
    (Check::ScorerKnown, Some("assertions"), scorers::known),
    (Check::ScorerTested, Some("assertions"), scorers::tested),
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

/// One finding from each check, but for the checks that an exception takes
/// away. `exceptions` holds the ones that count, for any eval.
pub fn check(definition: &Definition, exceptions: &[Exception]) -> Vec<Finding> {
    let id = definition.eval.id.as_ref();
    let exceptions = exceptions.iter().filter(|it| Some(&it.eval) == id);
    let mut does_not_apply = Vec::new();
    let mut changed_width = None;
    for exception in exceptions {
        match exception.change {
            Change::DoesNotApply => does_not_apply.push(exception.check),
            // It belongs to `enough` only.
            Change::Threshold {
                threshold: Threshold::FineWidth,
                value,
            } => changed_width = Some(value),
        }
    }
    let answered = CHECKS
        .iter()
        .map(|(check, field, ask)| (*check, *field, ask(definition)));
    let enough = cases::enough(definition, changed_width);
    answered
        .chain([(Check::Enough, Some("cases"), enough)])
        .filter(|(check, ..)| !does_not_apply.contains(check))
        .map(|(check, field, answer)| finding(definition.eval, check, field, answer))
        .collect()
}

fn finding(
    eval: &Eval,
    check: Check,
    field: Option<&str>,
    answer: Result<Answer, Unusable>,
) -> Finding {
    let answer = answer.unwrap_or_else(Answer::from);
    let field = answer.field.or(field.map(str::to_string));
    Finding {
        check,
        state: answer.state,
        eval: eval.id.clone(),
        case: answer.case,
        file: eval.file.clone(),
        field: field.map(|field| format!("{}.{field}", eval.field)),
        sentence: answer.sentence,
        needs: answer.needs,
    }
}
