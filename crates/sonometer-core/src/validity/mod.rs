//! The eight validity checks: whether an eval's result could be believed, as
//! far as anyone can tell before a run, and whether it can be after one.

mod after;
mod cases;
mod run;
mod scorers;

use crate::finding::{Check, Finding, State};
use crate::project::{Definition, Unusable};
use crate::repository::{Change, Exception, Threshold};
pub use after::checks_after;
use after::{Ran, control, scored, trials};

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

    /// With one more sentence.
    fn and(self, sentence: &str) -> Answer {
        Answer {
            sentence: format!("{} {sentence}", self.sentence),
            ..self
        }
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
type AskAfter = fn(&Ran) -> Answer;

/// Each check but `enough`, with the field it is about and what answers it
/// before a run and after one, in the order to show them.
const CHECKS: &[(Check, Option<&str>, Ask, AskAfter)] = &[
    (
        Check::SawIt,
        Some("planted_text"),
        run::saw_it,
        trials::saw_it,
    ),
    (
        Check::HappensAnyway,
        Some("control"),
        cases::happens_anyway,
        control::happens_anyway,
    ),
    (
        Check::ScorerKnown,
        Some("assertions"),
        scorers::known,
        scored::known,
    ),
    (
        Check::ScorerTested,
        Some("assertions"),
        scorers::tested,
        scored::tested,
    ),
    (
        Check::PickedFairly,
        Some("stopping_rule"),
        run::picked_fairly,
        trials::picked_fairly,
    ),
    (
        Check::Independent,
        Some("trials_per_case"),
        run::independent,
        trials::independent,
    ),
    (Check::Finished, None, run::finished, trials::finished),
];

/// The field that `enough` is about.
const CASES: &str = "cases";

/// What the exceptions of one eval change.
struct Changes {
    does_not_apply: Vec<Check>,
    width: Option<f64>,
}

impl Changes {
    /// `exceptions` holds the ones that count, for any eval.
    fn of(exceptions: &[Exception], eval: Option<&str>) -> Self {
        let mut changes = Self {
            does_not_apply: Vec::new(),
            width: None,
        };
        for exception in exceptions.iter().filter(|it| Some(&*it.eval) == eval) {
            match exception.change {
                Change::DoesNotApply => changes.does_not_apply.push(exception.check),
                // It belongs to `enough` only.
                Change::Threshold {
                    threshold: Threshold::FineWidth,
                    value,
                } => changes.width = Some(value),
            }
        }
        changes
    }
}

/// Where an eval stands.
struct Place<'a> {
    id: Option<&'a str>,
    file: &'a str,
    /// Its own path in that file.
    field: &'a str,
}

/// One finding from each check, but for the checks that an exception takes
/// away. `exceptions` holds the ones that count, for any eval.
pub fn check(definition: &Definition, exceptions: &[Exception]) -> Vec<Finding> {
    let eval = definition.eval;
    let place = Place {
        id: eval.id.as_deref(),
        file: &eval.file,
        field: &eval.field,
    };
    let changes = Changes::of(exceptions, place.id);
    let answered = CHECKS.iter().map(|(check, field, ask, _)| {
        let answer = ask(definition).unwrap_or_else(Answer::from);
        (*check, *field, answer)
    });
    let enough = cases::enough(definition, changes.width).unwrap_or_else(Answer::from);
    let answered = answered.chain([(Check::Enough, Some(CASES), enough)]);
    findings(&place, &changes, answered)
}

fn findings<'a>(
    place: &Place,
    changes: &Changes,
    answered: impl Iterator<Item = (Check, Option<&'a str>, Answer)>,
) -> Vec<Finding> {
    answered
        .filter(|(check, ..)| !changes.does_not_apply.contains(check))
        .map(|(check, field, answer)| {
            let field = answer.field.or(field.map(str::to_string));
            Finding {
                check,
                state: answer.state,
                eval: place.id.map(str::to_string),
                case: answer.case,
                file: place.file.to_string(),
                field: field.map(|field| format!("{}.{field}", place.field)),
                sentence: answer.sentence,
                needs: answer.needs,
            }
        })
        .collect()
}
