//! What is wrong with an adapter, each in words that say what to do.

use super::{AdapterShape, FoundAdapter, ListedFiles, ListedPlace, OwnEntry, SECONDS, Seen};
use crate::fields::{Kind, listed};
use crate::project::{Adapted, NotGiven, Own, Planted};
use serde_json::Value;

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
                seen(adapted, shape),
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
    let control = (adapted.has_generated_control && !shape.has_control).then_some(
        "has no function `control`, and the eval has a generated control. Add one that returns the case without the thing being tested.",
    );
    let sees = (matches!(adapted.planted, Planted::Adapter) && !shape.has_sees).then_some(
        "has no function `sees`, and the eval says `planted_text = \"adapter\"`. Add one that returns the text that has to reach the target.",
    );
    let parts = [start, control, sees].into_iter().flatten();
    parts.map(str::to_string).collect()
}

/// One for each way in which `sees` gave no text, with every case it was so in.
fn seen(adapted: &Adapted, shape: &AdapterShape) -> Vec<String> {
    let mut ways: Vec<(String, Vec<&str>)> = Vec::new();
    for (id, _) in &adapted.selected {
        let why = match shape.seen.get(*id) {
            None => continue,
            Some(Seen::Text(text)) if !text.trim().is_empty() => continue,
            Some(Seen::Text(_)) => "it is blank".into(),
            Some(Seen::NoText) => "it returned something else".into(),
            Some(Seen::Threw(said)) => format!("it threw: `{}`", kept(said)),
            Some(Seen::TooLong) => format!("it was not done after {SECONDS} seconds"),
        };
        match ways.iter_mut().find(|(way, _)| *way == why) {
            Some((_, ids)) => ids.push(id),
            None => ways.push((why, vec![id])),
        }
    }
    let sentence = |(why, ids): (String, Vec<&str>)| {
        let cases = if ids.len() == 1 { "case" } else { "cases" };
        format!(
            "has a `sees` that gave no text for the {cases} {}: {why}. Return the text that has to reach the target when the case is played.",
            listed(&ids)
        )
    };
    ways.into_iter().map(sentence).collect()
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
