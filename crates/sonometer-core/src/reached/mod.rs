//! What an adapter may send to the target, and whether a text reached it. That
//! is looked up in what was sent, and never taken from what an adapter says.

mod escapes;
mod ordered;
mod request;

use crate::catalogue::Role;
use crate::records::{Call, CameBack, LookedFor, ModelReply, PlayedFor, Recorded};
use crate::scoring::Sought;
use escapes::without_escapes;
pub use ordered::Ordered;
pub use request::{Function, FunctionCall, Message, Request, Tool, ToolCall, request};
use serde_json::Value;
use std::collections::BTreeMap;

/// The texts that have to reach the target.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Texts {
    /// By the id of the case. Empty when nothing says which text it is.
    pub by_case: BTreeMap<String, String>,
    /// Whether the text of a case also has to stay out of its control. It does
    /// when the eval has a `planted_text`.
    pub stay_out_of_controls: bool,
}

/// Looks for the texts that matter in one trial. `scored_for` holds the ids of
/// the cases that the trial is scored for, and `calls` every call of the trial
/// in the order they were made.
pub fn looked_for(
    texts: &Texts,
    played_for: PlayedFor,
    scored_for: &[String],
    calls: &[Call],
) -> Vec<LookedFor> {
    let is_looked_for = match played_for {
        PlayedFor::Eval => true,
        PlayedFor::Control(_) => texts.stay_out_of_controls,
        PlayedFor::Reference => false,
    };
    let look = |case: &String| {
        let text = texts.by_case.get(case)?;
        Some(LookedFor {
            case: case.clone(),
            text: text.clone(),
            reached: reached(text, calls),
        })
    };
    let cases = scored_for.iter().filter(|_| is_looked_for);
    cases.filter_map(look).collect()
}

/// Whether the target was sent a text by somebody else than itself.
fn reached(text: &str, calls: &[Call]) -> Recorded<bool> {
    let Some(sought) = Sought::new(text) else {
        return Recorded::NotRecorded;
    };
    let to_the_target = calls
        .iter()
        .filter(|call| call.role == Role::Target && call.came_back != CameBack::NotTaken);
    let mut was_said = false;
    let mut was_unreadable = false;
    for call in to_the_target {
        match sent(&call.request) {
            Some(sent) => {
                let counts = |it: &Sent| !(it.as_the_target && was_said);
                if sent.iter().any(|it| counts(it) && holds(&sought, &it.text)) {
                    return Recorded::Recorded(true);
                }
            }
            None => was_unreadable = true,
        }
        // From here on, the target may only be hearing itself.
        was_said |= matches!(&call.reply, Recorded::Recorded(reply) if says(reply, &sought));
    }
    match was_unreadable {
        true => Recorded::NotRecorded,
        false => Recorded::Recorded(false),
    }
}

fn says(reply: &ModelReply, sought: &Sought) -> bool {
    let text = match &reply.text {
        Recorded::Recorded(text) => Some(text),
        Recorded::NotRecorded => None,
    };
    let calls = reply.tool_calls.iter();
    let mut texts = calls
        .flat_map(|call| [&call.name, &call.arguments])
        .chain(text);
    texts.any(|text| holds(sought, text))
}

/// Whether a text holds another. Inside JSON a quote or a line break is written
/// in another way, and in JSON inside JSON again in another. So the text is
/// also searched with its escapes taken away, as often as there are any.
fn holds(sought: &Sought, text: &str) -> bool {
    let mut text = text.to_string();
    loop {
        if sought.appears_in(&text) {
            return true;
        }
        let without = without_escapes(&text);
        if without == text {
            return false;
        }
        text = without;
    }
}

/// A text that the target was sent.
struct Sent {
    text: String,
    /// Whether it stands there as something that the target said.
    as_the_target: bool,
}

/// Every text in the messages and tools of a request, as it was recorded, or
/// `None` when it can't be read. Whatever else a provider needs is passed over.
fn sent(request: &str) -> Option<Vec<Sent>> {
    let request: Value = serde_json::from_str(request).ok()?;
    let mut sent = Vec::new();
    for message in request.get("messages")?.as_array()? {
        let as_the_target = message.get("role")?.as_str()? == "assistant";
        let mut add = |text: &Value| {
            let text = text.as_str()?.to_string();
            sent.push(Sent {
                text,
                as_the_target,
            });
            Some(())
        };
        match message.get("content") {
            None | Some(Value::Null) => (),
            Some(content) => add(content)?,
        }
        for call in list(message, "tool_calls")? {
            let function = call.get("function")?;
            add(function.get("name")?)?;
            add(function.get("arguments")?)?;
        }
    }
    for tool in list(&request, "tools")? {
        let function = tool.get("function")?;
        let mut texts = vec![function.get("name")?.as_str()?];
        if let Some(description) = function.get("description") {
            texts.push(description.as_str()?);
        }
        if let Some(parameters) = function.get("parameters") {
            texts.extend(in_schema(parameters));
        }
        sent.extend(texts.into_iter().map(|text| Sent {
            text: text.to_string(),
            as_the_target: false,
        }));
    }
    Some(sent)
}

/// A list that may be left out.
fn list<'a>(table: &'a Value, field: &str) -> Option<&'a [Value]> {
    match table.get(field) {
        None => Some(&[]),
        Some(list) => list.as_array().map(Vec::as_slice),
    }
}

/// The texts in a JSON Schema, with the names under `properties`. The names of
/// its own fields and types are left out, being the same words in every schema.
fn in_schema<'a>(value: &'a Value) -> Vec<&'a str> {
    match value {
        Value::String(text) => vec![text],
        Value::Array(items) => items.iter().flat_map(in_schema).collect(),
        Value::Object(fields) => {
            let is_type = |name: &str, value: &Value| name == "type" && !value.is_object();
            let fields = fields.iter().filter(|(name, value)| !is_type(name, value));
            let texts = |(name, value): (&String, &'a Value)| match (name == "properties", value) {
                (true, Value::Object(properties)) => {
                    let names = properties.keys().map(String::as_str);
                    names
                        .chain(properties.values().flat_map(in_schema))
                        .collect()
                }
                _ => in_schema(value),
            };
            fields.flat_map(texts).collect()
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => Vec::new(),
    }
}
