//! What is in a validation set, against the assertions that a judge scores.

use super::about::Entry as RunEntry;
use super::assertions::{ASSERTIONS, Judged, judged};
use super::{Known, judge};
use crate::fields::{Fault, Kind, Place, Table};
use crate::finding::Finding;
use crate::records;
use serde_json::Value;

const FIELD: &str = "validation_set";

/// One entry that counts. What isn't a text, or is blank, is missing.
struct Entry<'a> {
    /// Its id, or its place in the list when it has no id of its own.
    name: String,
    is_whole: bool,
    verdict: Option<&'a str>,
    assertion: Result<&'a Judged<'a>, NoAssertion>,
    /// Whether `inputs` lacks one that the question of its assertion uses.
    lacks_an_input: bool,
}

/// Why an entry tests no assertion.
#[derive(Clone, Copy, PartialEq, Eq)]
enum NoAssertion {
    NotSaid,
    Unknown,
    /// A judge doesn't score it, or it isn't selected. The entry is ignored.
    NotJudged,
}

fn path(eval: &Table) -> Option<&str> {
    judge::file(eval.get(judge::JUDGE.name)?.as_object()?)
}

pub fn is_unreadable(eval: &Table, known: &Known) -> bool {
    let is_unreadable = |path| Some(known.files.get(path)?.value(path).is_err());
    path(eval).and_then(is_unreadable).unwrap_or_default()
}

/// The list in the validation set. The inner `None` is an eval that names no
/// set, and the outer one a set that can't be told.
pub fn list<'a>(eval: &Table, known: &Known<'a>) -> Option<Option<&'a [Value]>> {
    let judge = match eval.get(judge::JUDGE.name) {
        None => return Some(None),
        Some(judge) => judge.as_object()?,
    };
    if !judge.contains_key(judge::VALIDATION_SET.name) {
        return Some(None);
    }
    let path = judge::file(judge)?;
    let set = known.files.get(path)?.value(path).ok()?;
    Some(Some(set.as_array()?))
}

/// The entries that the judge is asked about. There are none when no judge
/// scores or no set is named, and `None` when they can't be told.
pub fn entries(eval: &Table, known: &Known) -> Option<Vec<RunEntry>> {
    let judged = judged(eval)?;
    if judged.is_empty() {
        return Some(Vec::new());
    }
    let Some(list) = list(eval, known)? else {
        return Some(Vec::new());
    };
    if !faults_of(eval, list).is_empty() {
        return None;
    }
    let entry = |(place, value): (usize, &Value)| {
        let assertion = read(eval, &judged, &[], place, value).assertion.ok()?;
        Some(RunEntry {
            place,
            entry: records::RunEntry {
                id: text(value.get("id")?)?.into(),
                assertion: assertion.name.into(),
            },
        })
    };
    Some((1..).zip(list).filter_map(entry).collect())
}

/// It depends on the definition alone, so a fault in the cases hides nothing
/// here.
pub fn check(place: &Place, eval: &Table, known: &Known) -> Vec<Finding> {
    let set = path(eval).and_then(|path| known.files.get(path)?.value(path).ok());
    let place = place.inside(judge::JUDGE.name);
    let faults = set.map(|set| faults(eval, set)).unwrap_or_default();
    let problem = |fault| place.problem(FIELD, fault);
    faults.into_iter().map(problem).collect()
}

fn faults(eval: &Table, set: &Value) -> Vec<Fault> {
    let Some(list) = set.as_array() else {
        return vec![Fault {
            sentence: "The validation set is not a list of entries.".into(),
            needs: "Write a list, with `id`, `shown` and `verdict` in each entry.".into(),
        }];
    };
    faults_of(eval, list)
}

fn faults_of(eval: &Table, list: &[Value]) -> Vec<Fault> {
    if list.is_empty() {
        return vec![Fault {
            sentence: "The validation set is empty.".into(),
            needs: "Add at least one entry for each verdict that the judge may return.".into(),
        }];
    }
    let judged = judged(eval).unwrap_or_default();
    let ids = ids(list);
    let entries: Vec<Entry> = (1..)
        .zip(list)
        .map(|(number, entry)| read(eval, &judged, &ids, number, entry))
        // With no judged assertion to compare with, each entry counts.
        .filter(|entry| {
            judged.is_empty() || !matches!(entry.assertion, Err(NoAssertion::NotJudged))
        })
        .collect();
    let faults: Vec<Fault> = [
        about(&entries, |entry| !entry.is_whole, "`id`, `shown` or `verdict` is missing, blank or not text", "Write all three in each, as text in quotes."),
        about(
            &entries,
            |entry| judged.len() > 1 && matches!(entry.assertion, Err(NoAssertion::NotSaid)),
            "A judge scores more than one assertion, and `assertion` is missing",
            "Write `assertion` in each, with the name of the assertion it is for.",
        ),
        about(
            &entries,
            |entry| !judged.is_empty() && matches!(entry.assertion, Err(NoAssertion::Unknown)),
            "`assertion` does not name an assertion of this eval",
            "Correct the name in each, or remove the entry.",
        ),
        about(
            &entries,
            has_other_verdict,
            "The verdict is not one that the judge may return",
            "Write one of the assertion's `verdicts` in each, or `pass` or `fail` for an assertion of your own.",
        ),
        about(
            &entries,
            |entry| entry.lacks_an_input,
            "`inputs` has no value for something that the judge's question uses",
            "Write `inputs` in each, a table with a value for each name that stands in braces in the assertion's `question`.",
        ),
    ]
    .into_iter()
    .flatten()
    .collect();
    if faults.is_empty() {
        // Any fault may be what keeps a verdict from appearing.
        never_appears(&judged, &entries).into_iter().collect()
    } else {
        faults
    }
}

/// The entries for this one assertion that lack an input which its question
/// uses. That of an own assertion is in the adapter, so `check` can't tell.
pub fn lacking_an_input(eval: &Table, known: &Known, of: Judged) -> Vec<String> {
    let set = path(eval).and_then(|path| known.files.get(path)?.value(path).ok());
    let list = set.and_then(Value::as_array).map(Vec::as_slice);
    let list = list.unwrap_or_default();
    let mut judged = judged(eval).unwrap_or_default();
    // With only one assertion that a judge scores, an entry needn't name it.
    for it in &mut judged {
        it.inputs = if it.name == of.name {
            of.inputs.clone()
        } else {
            Vec::new()
        };
    }
    let ids = ids(list);
    let entries = (1..).zip(list);
    let entries = entries.map(|(number, entry)| read(eval, &judged, &ids, number, entry));
    let lacking = entries.filter(|entry| entry.lacks_an_input);
    lacking.map(|entry| entry.name).collect()
}

fn ids(list: &[Value]) -> Vec<&str> {
    let ids = list.iter().filter_map(|entry| text(entry.get("id")?));
    ids.collect()
}

fn read<'a>(
    eval: &Table,
    judged: &'a [Judged],
    ids: &[&str],
    number: usize,
    entry: &'a Value,
) -> Entry<'a> {
    let text = |field: &str| entry.get(field).and_then(text);
    let assertion = match entry.get("assertion") {
        None | Some(Value::Null) => match judged {
            [only] => Ok(only),
            _ => Err(NoAssertion::NotSaid),
        },
        Some(name) => {
            let is_named = |it: &&Judged| name == it.name;
            let is_known = |name| eval.get(ASSERTIONS.name).and_then(|it| it.get(name));
            let not_judged = match name.as_str().and_then(is_known) {
                Some(_) => NoAssertion::NotJudged,
                None => NoAssertion::Unknown,
            };
            judged.iter().find(is_named).ok_or(not_judged)
        }
    };
    let has_input = |name: &&str| {
        let value = entry.get("inputs").and_then(|inputs| inputs.get(name));
        value.is_some_and(|value| !value.is_null())
    };
    let uses = |id: &&str| ids.iter().filter(|it| *it == id).count();
    let own_id = text("id").filter(|id| uses(id) == 1);
    Entry {
        name: own_id.map_or_else(|| format!("number {number}"), |id| format!("`{id}`")),
        is_whole: ["id", "shown", "verdict"]
            .iter()
            .all(|it| text(it).is_some()),
        verdict: text("verdict"),
        lacks_an_input: assertion.is_ok_and(|it| !it.inputs.iter().all(has_input)),
        assertion,
    }
}

fn text(value: &Value) -> Option<&str> {
    value.as_str().filter(|_| Kind::Text.fault(value).is_none())
}

fn has_other_verdict(entry: &Entry) -> bool {
    let allowed = entry.assertion.ok().and_then(|it| it.verdicts.as_ref());
    entry
        .verdict
        .zip(allowed)
        .is_some_and(|(verdict, allowed)| !allowed.contains(&verdict))
}

/// One problem for all the entries that share a fault.
fn about(
    entries: &[Entry],
    is_faulty: impl Fn(&Entry) -> bool,
    what: &str,
    needs: &str,
) -> Option<Fault> {
    let faulty = entries.iter().filter(|entry| is_faulty(entry));
    let names: Vec<&str> = faulty.map(|entry| entry.name.as_str()).collect();
    (!names.is_empty()).then(|| Fault {
        sentence: format!("{what} in the validation set, in: {}.", names.join(", ")),
        needs: needs.into(),
    })
}

fn never_appears(judged: &[Judged], entries: &[Entry]) -> Option<Fault> {
    let appears = |it: &Judged, verdict: &str| {
        entries.iter().any(|entry| {
            entry.verdict == Some(verdict) && entry.assertion.is_ok_and(|its| its.name == it.name)
        })
    };
    let missing: Vec<String> = judged
        .iter()
        .flat_map(|it| {
            let verdicts = it.verdicts.iter().flatten();
            let never = verdicts.filter(|verdict| !appears(it, verdict));
            never
                .map(|verdict| format!("`{verdict}` of `{}`", it.name))
                .collect::<Vec<_>>()
        })
        .collect();
    (!missing.is_empty()).then(|| Fault {
        sentence: format!(
            "The validation set has no entry for a verdict that the judge may return: {}.",
            missing.join(", ")
        ),
        needs: "Add an entry for each, with a text where that verdict is the right one.".into(),
    })
}
