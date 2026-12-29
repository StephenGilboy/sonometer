//! What an adapter may ask the target.

use super::ordered::Ordered;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// A question to the target, in the common chat form.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, TS)]
pub struct Request {
    pub messages: Vec<Message>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub tools: Option<Vec<Tool>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub temperature: Option<f64>,
    pub max_output_tokens: u64,
    /// `required` when the target has to ask for a tool. Only beside `tools`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub tool_choice: Option<ToolChoice>,
    /// How much a model thinks before it answers, in its provider's own words.
    /// The budget counts on the provider's limit on output covering that too.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reasoning_effort: Option<String>,
    /// For a model whose thinking is turned off in its own way, such as
    /// `{ enable_thinking: false }`. It is sent as it is. What has to reach the
    /// target belongs in `messages`: when the planted text stands only in here, it
    /// is not known whether it did.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "{ [field: string]: unknown }")]
    pub chat_template_kwargs: Option<Ordered>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ToolChoice {
    Required,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(tag = "role", rename_all = "snake_case")]
pub enum Message {
    System {
        content: String,
    },
    User {
        content: String,
    },
    Assistant {
        /// Null only beside tool calls. A reply with neither a text nor tool
        /// calls has to be given a text or be left out.
        content: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        tool_calls: Option<Vec<ToolCall>>,
    },
    Tool {
        tool_call_id: String,
        content: String,
    },
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Tool {
    Function {
        #[ts(inline)]
        function: Function,
    },
}

/// A function that the target may ask for.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, TS)]
pub struct Function {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// A table with a JSON Schema, which may hold anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "{ [field: string]: unknown }")]
    pub parameters: Option<Ordered>,
}

/// A tool call that the target asked for.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToolCall {
    Function {
        id: String,
        #[ts(inline)]
        function: FunctionCall,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, TS)]
pub struct FunctionCall {
    pub name: String,
    /// The text that the model wrote for them.
    pub arguments: String,
}

/// Reads the JSON of what `ask` was given, or says in a sentence why it isn't a
/// request. Nothing is mended, because the target would then be asked something
/// else than the adapter meant. Only an empty list of tools or tool calls is
/// left out, which some providers refuse.
pub fn request(text: &str) -> Result<Request, String> {
    let value: Value = serde_json::from_str(text)
        .map_err(|_| format!("{THE_REQUEST} can't be read as JSON, so it was not sent."))?;
    check(&value)?;
    let mut request: Request = serde_json::from_str(text)
        .map_err(|error| format!("{THE_REQUEST} can't be read: {error}."))?;
    request.tools = request.tools.filter(|tools| !tools.is_empty());
    for message in &mut request.messages {
        if let Message::Assistant { tool_calls, .. } = message {
            *tool_calls = tool_calls.take().filter(|calls| !calls.is_empty());
        }
    }
    Ok(request)
}

const THE_REQUEST: &str = "The request that `ask` was given";

/// A field, whether it has to be there, and what it has to hold.
type Field = (&'static str, bool, Holds);

#[derive(Clone, Copy)]
enum Holds {
    Text,
    TextOrNull,
    List,
    Table,
    /// The text `function`, the one type that there is.
    Function,
    Temperature,
    Tokens,
    /// The text `required`, the one choice that there is.
    Required,
}

impl Holds {
    /// What a value should have been, when it isn't.
    fn fault(self, value: &Value) -> Option<&'static str> {
        let (is_right, what) = match self {
            Self::Text => (value.is_string(), "a text"),
            Self::TextOrNull => (value.is_string() || value.is_null(), "a text or null"),
            Self::List => (value.is_array(), "a list"),
            Self::Table => (value.is_object(), "an object"),
            Self::Function => (value == "function", "the text `function`"),
            Self::Required => (value == "required", "the text `required`"),
            Self::Temperature => (
                value.as_f64().is_some_and(|it| it >= 0.0),
                "a number, 0 or more",
            ),
            Self::Tokens => (
                value.as_u64().is_some_and(|it| it >= 1),
                "a whole number, 1 or more",
            ),
        };
        (!is_right).then_some(what)
    }
}

fn check(request: &Value) -> Result<(), String> {
    let fields: &[Field] = &[
        ("messages", true, Holds::List),
        ("tools", false, Holds::List),
        ("temperature", false, Holds::Temperature),
        ("max_output_tokens", true, Holds::Tokens),
        ("tool_choice", false, Holds::Required),
        ("reasoning_effort", false, Holds::Text),
        ("chat_template_kwargs", false, Holds::Table),
    ];
    check_fields(THE_REQUEST, request, fields)?;
    let messages = numbered(request, "messages");
    if messages.is_empty() {
        return Err(format!("{THE_REQUEST} has no messages."));
    }
    for (number, message) in messages {
        check_message(&format!("Message {number} in `ask`"), message)?;
    }
    let tools = numbered(request, "tools");
    if tools.is_empty() && request.get("tool_choice").is_some() {
        return Err(format!(
            "{THE_REQUEST} has `tool_choice` and offers no tools. Give it `tools`, or leave `tool_choice` out."
        ));
    }
    for (number, tool) in tools {
        let place = format!("Tool {number} in `ask`");
        let fields = [
            ("type", true, Holds::Function),
            ("function", true, Holds::Table),
        ];
        check_fields(&place, tool, &fields)?;
        let fields = [
            ("name", true, Holds::Text),
            ("description", false, Holds::Text),
            ("parameters", false, Holds::Table),
        ];
        check_fields(
            &format!("The function of tool {number} in `ask`"),
            &tool["function"],
            &fields,
        )?;
    }
    Ok(())
}

fn check_message(place: &str, message: &Value) -> Result<(), String> {
    const ROLE: Field = ("role", true, Holds::Text);
    const CONTENT: Field = ("content", true, Holds::Text);
    let role = message.get("role").and_then(Value::as_str);
    let fields: &[Field] = match role {
        Some("system" | "user") => &[ROLE, CONTENT],
        Some("assistant") => &[
            ROLE,
            ("content", true, Holds::TextOrNull),
            ("tool_calls", false, Holds::List),
        ],
        Some("tool") => &[ROLE, ("tool_call_id", true, Holds::Text), CONTENT],
        _ => {
            return Err(format!(
                "{place} has no `role` that can be used, which is `system`, `user`, `assistant` or `tool`."
            ));
        }
    };
    check_fields(place, message, fields)?;
    let calls = numbered(message, "tool_calls");
    if message["content"].is_null() && calls.is_empty() {
        return Err(format!(
            "{place} has neither a text in `content` nor a tool call, so leave it out or give it a text, also when it is a reply of the target."
        ));
    }
    for (number, call) in calls {
        let place = format!(
            "Tool call {number} of message {}",
            &place["Message ".len()..]
        );
        let fields = [
            ("id", true, Holds::Text),
            ("type", true, Holds::Function),
            ("function", true, Holds::Table),
        ];
        check_fields(&place, call, &fields)?;
        let fields = [
            ("name", true, Holds::Text),
            ("arguments", true, Holds::Text),
        ];
        check_fields(&place, &call["function"], &fields)?;
    }
    Ok(())
}

fn check_fields(place: &str, value: &Value, fields: &[Field]) -> Result<(), String> {
    let Some(table) = value.as_object() else {
        return Err(format!("{place} is not an object."));
    };
    let is_known = |name: &str| fields.iter().any(|(known, ..)| *known == name);
    if let Some(name) = table.keys().find(|name| !is_known(name)) {
        let known: Vec<String> = fields
            .iter()
            .map(|(name, ..)| format!("`{name}`"))
            .collect();
        return Err(format!(
            "{place} has a field that isn't known, `{name}`, beside those it may have: {}.",
            known.join(", ")
        ));
    }
    for (name, is_needed, holds) in fields {
        match table.get(*name) {
            None if *is_needed => return Err(format!("{place} has no `{name}`.")),
            None => (),
            Some(value) => {
                if let Some(what) = holds.fault(value) {
                    return Err(format!("{place} has a `{name}` that is not {what}."));
                }
            }
        }
    }
    Ok(())
}

fn numbered<'a>(table: &'a Value, field: &str) -> Vec<(usize, &'a Value)> {
    let items = table.get(field).and_then(Value::as_array);
    (1..).zip(items.into_iter().flatten()).collect()
}
