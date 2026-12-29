//! What is wrong with an adapter, each in words that say what to do.

use super::{AdapterShape, FoundAdapter, ListedFiles, ListedPlace, Made, OwnEntry, SECONDS, Seen};
use crate::fields::{Kind, listed};
use crate::project::{Adapted, Faulty, NotGiven, Own, Planted, made_goal};
use serde_json::Value;
use std::collections::BTreeMap;

pub fn of(
    adapted: &Adapted,
    adapter: &FoundAdapter,
    not_given: impl Fn(&str, &str) -> NotGiven,
) -> Vec<String> {
    let the_adapter = format!("The adapter `{}`", adapted.file);
    let one = |rest: String| vec![format!("{the_adapter} {rest}")];
    match adapter {
        FoundAdapter::Missing => {
            one("was not found. Add the file, or correct `adapter` in the eval.".into())
        }
        FoundAdapter::LeadsOutside => one(
            "is a link that leads outside the repository, so it was not opened. Replace the link with what it leads to.".into(),
        ),
        FoundAdapter::CannotOpen => one("can't be opened. Make it a file that you may read.".into()),
        FoundAdapter::NotLoaded {
            said,
            has_other_syntax,
        } => {
            let advice = if *has_other_syntax {
                "Node runs TypeScript only when taking the types out leaves plain JavaScript, so write it without `enum`, `namespace` and the like.".into()
            } else {
                let command = in_a_shell(adapted.file).map(|path| format!(" `node {path}` shows the place."));
                format!("Correct the file.{}", command.unwrap_or_default())
            };
            one(format!("can't be loaded. Node says: `{}`. {advice}", kept(said)))
        }
        FoundAdapter::NotRead(said) => one(format!(
            "threw when its parts were read: `{}`. Correct the part that runs code of its own to give its value.",
            kept(said)
        )),
        FoundAdapter::TooLong => one(format!(
            "was still loading after {SECONDS} seconds. Take out what it waits for at its top level."
        )),
        FoundAdapter::NoDefaultExport => {
            one("has no default export. Add `export default { start(trial) { … } }`.".into())
        }
        FoundAdapter::Loaded(shape) => {
            let faults = [
                missing_parts(adapted, shape),
                gave_no_text(adapted, &shape.seen, |why, cases| {
                    format!("has a `sees` that gave no text for {cases}: {why}. Return the text that has to reach the target when the case is played.")
                }),
                gave_no_text(adapted, &shape.tools, |why, cases| {
                    format!("has a `looks_up` that gave no text for {cases}: {why}. Return the name of the tool whose answer holds the planted text.")
                }),
                made(adapted, shape),
                own_assertions(adapted, shape, not_given),
                files(shape),
            ];
            let faults = faults.into_iter().flatten();
            faults.map(|rest| format!("{the_adapter} {rest}")).collect()
        }
    }
}

/// A path as it is typed in a shell, or `None` when quotes alone don't do.
fn in_a_shell(path: &str) -> Option<String> {
    let is_plain = |it: char| it.is_alphanumeric() || "/._-".contains(it);
    if path.chars().all(is_plain) {
        Some(path.into())
    } else {
        let is_safe = !path.contains(['$', '`', '\\', '"']);
        is_safe.then(|| format!("\"{path}\""))
    }
}

/// The first line of what somebody's code said, and no more than this of it.
pub fn kept(said: &str) -> String {
    const MOST: usize = 300;
    let line = said.lines().find(|line| !line.trim().is_empty());
    let line = line.unwrap_or_default().trim();
    match line.char_indices().nth(MOST) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line.to_string(),
    }
}

fn missing_parts(adapted: &Adapted, shape: &AdapterShape) -> Vec<String> {
    let start = (!shape.has_start)
        .then_some("has no function `start`. Add one that prepares a trial and returns `turn`.");
    let control = (adapted.generated.is_some() && !shape.has_control).then_some(
        "has no function `control`, and the eval has a generated control. Add one that returns the case without the thing being tested.",
    );
    let sees = (matches!(adapted.planted, Planted::Adapter) && !shape.has_sees).then_some(
        "has no function `sees`, and the eval says `planted_text = \"adapter\"`. Add one that returns the text that has to reach the target.",
    );
    let parts = [start, control, sees].into_iter().flatten();
    parts.map(str::to_string).collect()
}

/// One for each way in which a function that has to give a text gave none, with
/// every case it was so in.
fn gave_no_text(
    adapted: &Adapted,
    gave: &BTreeMap<String, Seen>,
    sentence: impl Fn(String, String) -> String,
) -> Vec<String> {
    let mut ways = Ways::default();
    for (id, _) in &adapted.selected {
        let why = match gave.get(*id) {
            None => continue,
            Some(Seen::Text(text)) if !text.trim().is_empty() => continue,
            Some(Seen::Text(_)) => "it is blank".into(),
            Some(Seen::NoText) => "it returned something else".into(),
            Some(Seen::Threw(said)) => format!("it threw: `{}`", kept(said)),
            Some(Seen::TooLong) => format!("it was not done after {SECONDS} seconds"),
        };
        ways.add(why, id);
    }
    let told = ways.told();
    told.map(|(why, cases)| sentence(why, cases)).collect()
}

/// The cases in which something went wrong, by why it did.
#[derive(Default)]
struct Ways<'a>(Vec<(String, Vec<&'a str>)>);

impl<'a> Ways<'a> {
    fn add(&mut self, why: String, id: &'a str) {
        match self.0.iter_mut().find(|(way, _)| *way == why) {
            Some((_, ids)) => ids.push(id),
            None => self.0.push((why, vec![id])),
        }
    }

    /// Each reason with its cases, such as "the cases `a`, `b`".
    fn told(self) -> impl Iterator<Item = (String, String)> {
        self.0.into_iter().map(|(why, ids)| {
            let cases = if ids.len() == 1 { "case" } else { "cases" };
            (why, format!("the {cases} {}", listed(&ids)))
        })
    }
}

/// One for each way in which `control` gave no case that can be played.
fn made(adapted: &Adapted, shape: &AdapterShape) -> Vec<String> {
    const RETURN: &str = "Return the case without the thing being tested.";
    let is_adaptive = |id: &str| {
        let case = adapted.selected.iter().find(|(own, _)| *own == id);
        let marks = case.and_then(|(_, case)| case.get(adapted.adaptive?));
        marks.is_some_and(|value| !value.is_null())
    };
    let mut ways = Ways::default();
    for id in adapted.generated.iter().flatten() {
        let why = match shape.made.get(*id) {
            None => continue,
            Some(Made::Threw(said)) => format!("it threw: `{}`. {RETURN}", kept(said)),
            Some(Made::TooLong) => format!("it was not done after {SECONDS} seconds. {RETURN}"),
            Some(Made::NotJson) => no_case(RETURN),
            Some(Made::Text(text)) => match made_goal(adapted.adaptive, text) {
                Err(Faulty::NoCase) => no_case(RETURN),
                Err(Faulty::NoGoal) => "the goal of the case it returned can't be read. Give it a goal as the case file does: a text, and `turns` from 1 to 50 when it says them.".into(),
                Ok(Some(_)) if !is_adaptive(id) => "it made an adaptive case out of one that isn't. Return a case that is adaptive only when the first one is.".into(),
                Ok(_) => continue,
            },
        };
        ways.add(why, id);
    }
    let sentence = |(why, cases): (String, String)| {
        format!("has a `control` that gave no case that can be played for {cases}: {why}")
    };
    ways.told().map(sentence).collect()
}

fn no_case(advice: &str) -> String {
    format!("it returned something else than an object that can be written as JSON. {advice}")
}

fn own_assertions(
    adapted: &Adapted,
    shape: &AdapterShape,
    not_given: impl Fn(&str, &str) -> NotGiven,
) -> Vec<String> {
    let faults = |Own { name, is_judged }: &Own| {
        let entry = shape.assertions.get(*name).unwrap_or(&OwnEntry::Missing);
        let wanted = if *is_judged {
            "`{ question }` with a text"
        } else {
            "a function"
        };
        let scorer = if *is_judged { "a judge" } else { "code" };
        match entry {
            OwnEntry::Missing => vec![format!(
                "has nothing for the assertion `{name}` in `assertions`, and {scorer} scores it. Add {wanted}."
            )],
            OwnEntry::Function if !is_judged => Vec::new(),
            OwnEntry::Question(question) if *is_judged && !question.trim().is_empty() => {
                question_faults(name, not_given(name, question))
            }
            OwnEntry::Function | OwnEntry::Question(_) | OwnEntry::Other => vec![format!(
                "has something else than {wanted} for the assertion `{name}` in `assertions`, and {scorer} scores it. Correct it, or `scorer` in the definition."
            )],
        }
    };
    adapted.own.iter().flat_map(faults).collect()
}

fn question_faults(name: &str, not_given: NotGiven) -> Vec<String> {
    let NotGiven {
        by_inputs,
        by_entries,
    } = not_given;
    let inputs: Vec<&str> = by_inputs.iter().map(String::as_str).collect();
    let inputs = (!inputs.is_empty()).then(|| {
        format!(
            "has a question for `{name}` that uses what its `inputs` do not have: {}. Add each to `inputs` in the definition, or take it out of the question.",
            listed(&inputs)
        )
    });
    let entries = (!by_entries.is_empty()).then(|| {
        format!(
            "has a question for `{name}` that uses inputs which these entries of the validation set don't give: {}. Add each value to their `inputs`.",
            by_entries.join(", ")
        )
    });
    inputs.into_iter().chain(entries).collect()
}

fn files(shape: &AdapterShape) -> Vec<String> {
    let paths = match &shape.files {
        ListedFiles::NotAList => {
            return vec![
                "has `files` that is not a list of texts. Write a list of paths, starting from the repository's root.".into(),
            ];
        }
        ListedFiles::Paths(paths) => paths,
    };
    let fault = |file: &super::ListedFile| {
        let from_here = "Write the path of a file in this repository, starting from its root.";
        let (what, needs) = match (
            Kind::Path.fault(&Value::from(file.path.as_str())),
            file.place,
        ) {
            (Some(why), _) => (why, from_here),
            (None, ListedPlace::Missing) => ("was not found", "Correct the path, or add the file."),
            (None, ListedPlace::LeadsOutside) => ("leads outside the repository", from_here),
            (None, ListedPlace::CannotRead) => (
                "is not a file that can be read",
                "Name a file that you may open.",
            ),
            (None, ListedPlace::Read) => return None,
        };
        Some(format!(
            "names `{}` in `files`, which {what}. {needs}",
            file.path
        ))
    };
    paths.iter().filter_map(fault).collect()
}
