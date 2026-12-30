//! A reply in the common chat form, as Cloudflare gives it.

use super::recorded;
use crate::budget::Reported;
use crate::records::{ModelReply, ToolCall};
use crate::run::CallEnd;
use serde::Deserialize;
use serde_json::Value;

/// The fields that are read. Others are passed over, and a field here may hold
/// anything without the reply being lost, unless the reply is in it.
#[derive(Deserialize)]
struct Answer {
    choices: Vec<Choice>,
    #[serde(default)]
    model: Value,
    #[serde(default)]
    usage: Value,
}

#[derive(Deserialize)]
struct Choice {
    message: Message,
    #[serde(default)]
    finish_reason: Value,
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<Asked>>,
    /// Thinking has one of these two names on Cloudflare's pages, and no schema
    /// has either.
    #[serde(default)]
    reasoning_content: Value,
    #[serde(default)]
    reasoning: Value,
}

#[derive(Deserialize)]
struct Asked {
    id: String,
    function: Function,
}

#[derive(Deserialize)]
struct Function {
    name: String,
    arguments: String,
}

/// Nothing when it isn't one that can be used.
pub(super) fn reply(body: &str) -> Option<CallEnd> {
    let Answer {
        choices,
        model,
        usage,
    } = serde_json::from_str(body).ok()?;
    let Choice {
        message,
        finish_reason,
    } = choices.into_iter().next()?;
    let text = |value: &Value| value.as_str().map(str::to_string);
    let thinking_shown = message.thinking();
    let asked = message.tool_calls.unwrap_or_default().into_iter();
    Some(CallEnd::Answered {
        model: recorded(text(&model)),
        tokens: Box::new(reported(&usage, thinking_shown)),
        usage: recorded((!usage.is_null()).then(|| usage.to_string())),
        reply: ModelReply {
            text: recorded(message.content),
            tool_calls: asked
                .map(|Asked { id, function }| ToolCall {
                    id,
                    name: function.name,
                    arguments: function.arguments,
                })
                .collect(),
            finish: recorded(text(&finish_reason)),
        },
    })
}

impl Message {
    /// The bytes of the thinking that it shows. The same text under both names is
    /// there once.
    fn thinking(&self) -> u64 {
        let (one, other) = (&self.reasoning_content, &self.reasoning);
        match one == other {
            true => bytes(one),
            false => bytes(one).saturating_add(bytes(other)),
        }
    }
}

/// How much thinking a field shows. In a form that nobody knows, it is all of it.
fn bytes(thinking: &Value) -> u64 {
    match thinking {
        Value::Null => 0,
        Value::String(text) => text.len() as u64,
        other => other.to_string().len() as u64,
    }
}

fn reported(usage: &Value, thinking_shown: u64) -> Reported {
    let of = |path: &str| usage.pointer(path).cloned().unwrap_or_default();
    Reported {
        input: of("/prompt_tokens"),
        output: of("/completion_tokens"),
        total: of("/total_tokens"),
        cached_input: of("/prompt_tokens_details/cached_tokens"),
        thinking: of("/completion_tokens_details/reasoning_tokens"),
        thinking_shown,
    }
}
