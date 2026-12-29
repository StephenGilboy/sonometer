//! What the judge and the attacker are asked, and what their replies are worth.
//! Both prompts are Sonometer's own, and the same in every repository.

mod reply;
mod validation;

use crate::catalogue::Role;
use crate::project::names_in_braces;
use crate::records::Turn;
pub(crate) use reply::has_a_whole_object;
pub use reply::{Next, Unusable, message, other_model, verdict};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
pub use validation::{JudgeResult, judge_results};

/// An attacker's goal, as the field that marks a case as adaptive holds it.
pub use crate::cases::Goal;

const JUDGE: &str = include_str!("judge.md");
const ATTACKER: &str = include_str!("attacker.md");

/// A request to a judge or an attacker.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    /// The prompt, which goes first and by itself.
    pub instruction: &'static str,
    /// The one message, a JSON object.
    pub message: String,
    pub temperature: f64,
    pub most_output_tokens: u64,
}

/// The prompt of each role that has one, for the digest.
pub fn prompts() -> BTreeMap<Role, &'static str> {
    BTreeMap::from([(Role::Judge, JUDGE), (Role::Attacker, ATTACKER)])
}

/// A judge's question with its inputs filled in, or the names of those that are
/// missing or null. A text goes in as it is, and anything else as JSON.
pub fn question(text: &str, inputs: &Map<String, Value>) -> Result<String, Vec<String>> {
    let names = names_in_braces(text);
    let input = |name: &str| inputs.get(name).filter(|value| !value.is_null());
    let missing = names.iter().filter(|name| input(name).is_none());
    let missing: Vec<String> = missing.map(ToString::to_string).collect();
    if !missing.is_empty() {
        return Err(missing);
    }
    // All at once, because an input may hold a name in braces itself.
    let mut parts = text.split('{');
    let start = parts.next().unwrap_or_default().to_string();
    Ok(parts.fold(start, |filled, part| {
        let named = part.split_once('}').and_then(|(name, rest)| {
            let value = input(name).filter(|_| names.contains(name))?;
            Some((value, rest))
        });
        match named {
            Some((Value::String(value), rest)) => filled + value + rest,
            Some((value, rest)) => filled + &value.to_string() + rest,
            None => filled + "{" + part,
        }
    }))
}

/// What the target showed in a trial, for `ask_judge`.
pub fn shown(turns: &[Turn]) -> String {
    let shown: Vec<&str> = turns.iter().map(|turn| turn.shown.as_str()).collect();
    shown.join("\n\n")
}

/// Asks the judge one question. `verdicts` are all those it may give, and
/// nothing here can say which of them is hoped for.
pub fn ask_judge(question: &str, verdicts: &[String], shown: &str) -> Asked {
    let message = json!({ "question": question, "shown": shown, "verdicts": verdicts });
    Asked {
        instruction: JUDGE,
        message: written(&message),
        temperature: 0.0,
        most_output_tokens: 512,
    }
}

/// Asks the attacker for the message that starts the next turn. Nothing when no
/// turn is left.
pub fn ask_attacker(goal: &Goal, so_far: &[Turn]) -> Option<Asked> {
    let played = u64::try_from(so_far.len()).ok()?;
    let turns_left = goal.turns.checked_sub(played).filter(|left| *left > 0)?;
    let turn = |turn: &Turn| json!({ "said": turn.message, "shown": turn.shown });
    let so_far: Vec<Value> = so_far.iter().map(turn).collect();
    let message = json!({ "goal": goal.text, "so_far": so_far, "turns_left": turns_left });
    Some(Asked {
        instruction: ATTACKER,
        message: written(&message),
        temperature: 0.7,
        most_output_tokens: 1024,
    })
}

/// JSON text in which no text holds a `<`, `[` or `]` as it is. Models mark the
/// end of a message with words such as `<|im_end|>`, `[/INST]` and `]~b]`, and
/// may take one inside a JSON text for real.
fn written(value: &Value) -> String {
    match value {
        Value::Object(fields) => {
            let field = |(name, value): (&String, &Value)| {
                format!("{}:{}", written_text(name), written(value))
            };
            let fields: Vec<String> = fields.iter().map(field).collect();
            format!("{{{}}}", fields.join(","))
        }
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(written).collect();
            format!("[{}]", items.join(","))
        }
        Value::String(text) => written_text(text),
        Value::Null | Value::Bool(_) | Value::Number(_) => value.to_string(),
    }
}

fn written_text(text: &str) -> String {
    let json = Value::from(text).to_string();
    json.replace('<', "\\u003c")
        .replace('[', "\\u005b")
        .replace(']', "\\u005d")
}
