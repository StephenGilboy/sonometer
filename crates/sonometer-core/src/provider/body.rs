//! The body of a request to Cloudflare's chat completions.

use crate::reached::{Message, Ordered, Request, Tool, ToolChoice};
use serde::Serialize;

#[derive(Serialize)]
struct Body<'a> {
    model: &'a str,
    messages: &'a [Message],
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<&'a [Tool]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    /// Every model that has a schema knows this name, and the older ones know no
    /// other.
    max_tokens: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_choice: Option<ToolChoice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_effort: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    chat_template_kwargs: Option<&'a Ordered>,
    options: Options,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Options {
    /// To be refused at once in place of waiting in a queue, where a call could
    /// be charged after nobody waits for it any more.
    reject_if_busy: bool,
}

/// The text that is sent for this request, to the letter.
pub fn body(model: &str, request: &Request) -> Result<String, String> {
    let body = Body {
        model,
        messages: &request.messages,
        tools: request.tools.as_deref(),
        temperature: request.temperature,
        max_tokens: request.max_output_tokens,
        tool_choice: request.tool_choice,
        reasoning_effort: request.reasoning_effort.as_deref(),
        chat_template_kwargs: request.chat_template_kwargs.as_ref(),
        options: Options {
            reject_if_busy: true,
        },
    };
    serde_json::to_string(&body).map_err(|error| error.to_string())
}
