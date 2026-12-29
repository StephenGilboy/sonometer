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
pub use request::{Function, FunctionCall, Message, Request, Tool, ToolCall, ToolChoice, request};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use ts_rs::TS;

/// The texts that have to reach the target.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize, TS)]
#[ts(rename = "SoughtTexts")]
pub struct Texts {
    /// By the id of the case. Empty when nothing says which text it is.
    pub by_case: BTreeMap<String, String>,
    /// Whether the text of a case also has to stay out of its control. It does
    /// when the eval has a `planted_text`.
    pub stay_out_of_controls: bool,
    /// The tool that a script asks for, by the id of the case, where the adapter
    /// names one.
    pub tools: BTreeMap<String, String>,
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
                let counts = |it: &&Sent| !(it.as_the_target && was_said);
                let texts = sent.iter().filter(counts).map(|it| &it.text);
                match any_holds(&sought, texts) {
                    Some(true) => return Recorded::Recorded(true),
                    Some(false) => (),
                    None => was_unreadable = true,
                }
                was_unreadable |= may_be_in_the_template(&sought, &call.request);
            }
            None => was_unreadable = true,
        }
        // From here on, the target may only be hearing itself.
        if let Recorded::Recorded(reply) = &call.reply {
            match says(reply, &sought) {
                Some(says) => was_said |= says,
                // It may have said it, so what it is given back proves nothing.
                None => (was_said, was_unreadable) = (true, true),
            }
        }
    }
    match was_unreadable {
        true => Recorded::NotRecorded,
        false => Recorded::Recorded(false),
    }
}

/// Whether a text stands in what a request gives the model's own template. Some
/// templates show the model documents from there, and others pass over them.
fn may_be_in_the_template(sought: &Sought, request: &str) -> bool {
    let request: Value = serde_json::from_str(request).unwrap_or_default();
    let given = request.get("chat_template_kwargs");
    given.is_some_and(|it| holds(sought, &it.to_string()) != Some(false))
}

fn says(reply: &ModelReply, sought: &Sought) -> Option<bool> {
    let text = match &reply.text {
        Recorded::Recorded(text) => Some(text),
        Recorded::NotRecorded => None,
    };
    let calls = reply.tool_calls.iter();
    let texts = calls.flat_map(|call| [&call.name, &call.arguments]);
    any_holds(sought, texts.chain(text))
}

/// `None` when no text holds it and one of them couldn't be searched to its end.
fn any_holds<'a>(sought: &Sought, texts: impl Iterator<Item = &'a String>) -> Option<bool> {
    let mut found = Some(false);
    for text in texts {
        match holds(sought, text) {
            Some(true) => return Some(true),
            Some(false) => (),
            None => found = None,
        }
    }
    found
}

/// How deep JSON may stand inside JSON. Nobody writes it half as deep, and
/// without a limit a model that repeats an escape could take minutes.
const MOST_ESCAPED: usize = 20;

/// Whether a text holds another. Inside JSON a quote or a line break is written
/// in another way, and in JSON inside JSON again in another. So the text is
/// also searched with its escapes taken away, as often as there are any. `None`
/// when there are still some at the limit.
fn holds(sought: &Sought, text: &str) -> Option<bool> {
    let mut text = text.to_string();
    for _ in 0..=MOST_ESCAPED {
        if sought.appears_in(&text) {
            return Some(true);
        }
        let without = without_escapes(&text);
        if without == text {
            return Some(false);
        }
        text = without;
    }
    None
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

/// The texts in a JSON Schema, with the names under `properties` and no others.
/// Most of the others are the same words in every schema. Those under `$defs`,
/// `patternProperties`, `default` and `examples` aren't, and are passed over too.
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
