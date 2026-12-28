//! The parts of an eval's definition that its digest covers.

use super::judge::{self, JUDGE, VALIDATION_SET};
use super::roles::ROLES;
use super::{Known, assertions, case_file, eval, fit};
use crate::catalogue::Role;
use crate::fields::Table;
use serde_json::Value;

/// These change no result.
const NOT_COVERED: [&str; 3] = ["name", "requirements", "budget"];

/// Another model gives another run, and not an older definition.
const NOT_COVERED_IN_A_ROLE: [&str; 4] = ["provider", "model", "input_tokens", "output_tokens"];

/// What a run is made from. `None` is a part that can't be told.
pub struct Digested<'a> {
    /// The eval's table without what isn't covered.
    pub eval: Table,
    /// Each case that a run plays, whole and in the order of the file.
    pub cases: Option<Vec<&'a Table>>,
    /// There are none when no judge scores, and when the eval names no
    /// validation set, which an exception allows.
    pub validation_set: Option<&'a [Value]>,
    /// The path of the adapter's file.
    pub adapter: Option<&'a str>,
    /// The roles that a run needs beside the target.
    pub roles: Option<Vec<Role>>,
}

pub fn digested<'a>(eval: &'a Table, known: &Known<'a>) -> Digested<'a> {
    let uses_judge = assertions::judged(eval).map(|judged| !judged.is_empty());
    let file = case_file::of(eval, known);
    let played = file.as_ref().map(|file| fit::played(eval, file));
    let is_adaptive = file.as_ref().zip(played.as_ref()).map(|(file, played)| {
        let mut played = played.iter();
        played.any(|case| file.shape.is_adaptive(case))
    });
    let roles = uses_judge.zip(is_adaptive).map(|(judge, attacker)| {
        let judge = judge.then_some(Role::Judge);
        let attacker = attacker.then_some(Role::Attacker);
        attacker.into_iter().chain(judge).collect()
    });
    Digested {
        eval: covered(eval),
        cases: played.map(|played| played.into_iter().map(|case| case.whole()).collect()),
        validation_set: uses_judge.and_then(|uses_judge| match uses_judge {
            true => entries(eval, known),
            false => Some(&[]),
        }),
        adapter: eval::adapter(eval),
        roles,
    }
}

fn covered(eval: &Table) -> Table {
    let mut eval = eval.clone();
    eval.retain(|name, _| !NOT_COVERED.contains(&name.as_str()));
    let roles = eval.get_mut(ROLES.name).and_then(Value::as_object_mut);
    let roles = roles.into_iter().flat_map(Table::values_mut);
    for role in roles.filter_map(Value::as_object_mut) {
        role.retain(|name, _| !NOT_COVERED_IN_A_ROLE.contains(&name.as_str()));
    }
    eval
}

fn entries<'a>(eval: &'a Table, known: &Known<'a>) -> Option<&'a [Value]> {
    let judge = match eval.get(JUDGE.name) {
        None => return Some(&[]),
        Some(judge) => judge.as_object()?,
    };
    if !judge.contains_key(VALIDATION_SET.name) {
        return Some(&[]);
    }
    let path = judge::file(judge)?;
    let entries = known.files.get(path)?.value(path).ok()?;
    entries.as_array().map(Vec::as_slice)
}
