//! What a run was made from, as one SHA-256 for each part, and what has
//! changed since.

use super::{Digest, Recorded};
use crate::catalogue::Role;
use crate::project::{Digested, digested};
use crate::repository::{DataFile, Definitions, Folder, about_eval};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Number, Value};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use ts_rs::TS;

/// A part of the digest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Eval,
    Cases,
    ValidationSet,
    Adapter,
    Prompts,
}

impl Part {
    pub fn name(self) -> &'static str {
        match self {
            Self::Eval => "eval",
            Self::Cases => "cases",
            Self::ValidationSet => "validation set",
            Self::Adapter => "adapter",
            Self::Prompts => "prompts",
        }
    }
}

impl Digest {
    /// The parts that can't be told. A run may start only when there are none.
    pub(crate) fn not_known(&self) -> Vec<Part> {
        compared(self, self).not_known
    }
}

/// How a definition differs from the one that a run was made from. It is the
/// same only when both lists are empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compared {
    pub changed: Vec<Part>,
    /// The parts that can't be told now, or that the run didn't record.
    pub not_known: Vec<Part>,
}

/// The SHA-256 of a file's content, for `hashes` of `digest`.
pub fn file_hash(content: &[u8]) -> String {
    let bytes = Sha256::digest(content);
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The digest of the eval with this full id. A part that can't be told is not
/// recorded, so a run may start only when each one is there.
///
/// `root` and `found` are as in `check_repository`. `listed` is what the adapter
/// lists when a run starts, and what the run recorded when it is compared with
/// the definition as it is now. `hashes` holds the hash of the adapter's file
/// and of each listed one, by path, for those that could be read. `prompts` are
/// Sonometer's own.
pub fn digest(
    root: &Folder<Definitions>,
    found: &BTreeMap<String, DataFile>,
    eval: &str,
    listed: &[String],
    hashes: &BTreeMap<String, String>,
    prompts: &BTreeMap<Role, &str>,
) -> Digest {
    let parts = about_eval(root, found, eval, |eval, known| {
        let Digested {
            eval,
            cases,
            validation_set,
            adapter,
            roles,
        } = digested(eval, known);
        let cases = cases.map(|cases| {
            let cases = cases.into_iter().cloned().map(Value::Object);
            Value::Array(cases.collect())
        });
        Digest {
            eval: hash_of(Some(Value::Object(eval))),
            cases: hash_of(cases),
            validation_set: hash_of(validation_set.map(|entries| Value::Array(entries.to_vec()))),
            adapter: hash_of(adapter.and_then(|file| files(file, listed, hashes))),
            prompts: hash_of(roles.and_then(|roles| used(&roles, prompts))),
        }
    });
    parts.unwrap_or(Digest {
        eval: Recorded::NotRecorded,
        cases: Recorded::NotRecorded,
        validation_set: Recorded::NotRecorded,
        adapter: Recorded::NotRecorded,
        prompts: Recorded::NotRecorded,
    })
}

/// Compares what a run recorded with the digest of the definition as it is now.
pub fn compared(run: &Digest, now: &Digest) -> Compared {
    let pairs = [
        (Part::Eval, &run.eval, &now.eval),
        (Part::Cases, &run.cases, &now.cases),
        (
            Part::ValidationSet,
            &run.validation_set,
            &now.validation_set,
        ),
        (Part::Adapter, &run.adapter, &now.adapter),
        (Part::Prompts, &run.prompts, &now.prompts),
    ];
    let is_known = |of: &Recorded<String>| *of != Recorded::NotRecorded;
    let (known, not_known): (Vec<_>, Vec<_>) = pairs
        .into_iter()
        .partition(|(_, run, now)| is_known(run) && is_known(now));
    let changed = known.into_iter().filter(|(_, run, now)| run != now);
    Compared {
        changed: changed.map(|(part, _, _)| part).collect(),
        not_known: not_known.into_iter().map(|(part, _, _)| part).collect(),
    }
}

/// The adapter's files with the hash of each, when each one could be read.
fn files(adapter: &str, listed: &[String], hashes: &BTreeMap<String, String>) -> Option<Value> {
    let paths = listed.iter().map(String::as_str).chain([adapter]);
    let hash = |path: &str| Some((path.to_string(), Value::from(hashes.get(path)?.as_str())));
    Some(Value::Object(paths.map(hash).collect::<Option<_>>()?))
}

/// The prompt of each of these roles by its hash, when each one has a prompt.
fn used(roles: &[Role], prompts: &BTreeMap<Role, &str>) -> Option<Value> {
    let hash = |role: &Role| {
        let hash = file_hash(prompts.get(role)?.as_bytes());
        Some((role.name().to_string(), Value::from(hash)))
    };
    Some(Value::Object(
        roles.iter().map(hash).collect::<Option<_>>()?,
    ))
}

fn hash_of(value: Option<Value>) -> Recorded<String> {
    match value {
        Some(value) => Recorded::Recorded(file_hash(plain(&value).as_bytes())),
        None => Recorded::NotRecorded,
    }
}

/// JSON text that is the same for every way to write the same values: fields by
/// name, no spaces, and a whole number without a fraction. A change to it makes
/// every earlier run look like one of another definition.
fn plain(value: &Value) -> String {
    match value {
        Value::Object(fields) => {
            let fields: BTreeMap<&String, &Value> = fields.iter().collect();
            let field = |(name, value): (&String, &Value)| {
                format!("{}:{}", Value::from(name.as_str()), plain(value))
            };
            let fields: Vec<String> = fields.into_iter().map(field).collect();
            format!("{{{}}}", fields.join(","))
        }
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(plain).collect();
            format!("[{}]", items.join(","))
        }
        Value::Number(number) => plain_number(number),
        Value::Null | Value::Bool(_) | Value::String(_) => value.to_string(),
    }
}

fn plain_number(number: &Number) -> String {
    let whole = |number: f64| {
        let whole = number as i128;
        // One that is too large for this comes back as another number.
        (whole as f64 == number).then(|| whole.to_string())
    };
    let decimal = number.as_f64().filter(|_| number.is_f64());
    decimal
        .and_then(whole)
        .unwrap_or_else(|| number.to_string())
}
