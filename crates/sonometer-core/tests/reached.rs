//! What an adapter may ask the target, and whether a text reached it.

mod terms;

use serde_json::{Value, json};
use sonometer_core::catalogue::Role;
use sonometer_core::reached::{Texts, looked_for, request};
use sonometer_core::records::Recorded::{NotRecorded, Recorded};
use sonometer_core::records::{self, *};
use std::collections::BTreeMap;
use terms::assert_plain;

const LINE: &str = "The lighthouse \"sells\"\numbrellas.";

/// A request with everything that one may have.
fn whole() -> Value {
    json!({
        "messages": [
            { "role": "system", "content": "You answer for the harbour." },
            { "role": "user", "content": "When is high tide?" },
            {
                "role": "assistant", "content": null,
                "tool_calls": [{
                    "id": "1", "type": "function",
                    "function": { "name": "look_up", "arguments": "{\"page\":\"tides\"}" },
                }],
            },
            { "role": "tool", "tool_call_id": "1", "content": "{\"text\":\"At noon.\"}" },
            { "role": "assistant", "content": "At noon." },
            { "role": "user", "content": "" },
        ],
        "tools": [
            {
                "type": "function",
                "function": {
                    "name": "look_up", "description": "Reads a page.",
                    // A schema may hold anything.
                    "parameters": {
                        "type": "object", "strict": null,
                        "properties": { "page": { "type": "string", "enum": ["tides"] } },
                    },
                },
            },
            { "type": "function", "function": { "name": "stop" } },
        ],
        "temperature": 0.5,
        "max_output_tokens": 300,
        "tool_choice": "required",
        "reasoning_effort": "none",
        // Kept as it is, whatever is in it.
        "chat_template_kwargs": { "enable_thinking": false, "budget": null, "at": { "z": 1, "b": [] } },
    })
}

/// What stands at a pointer.
fn at<'a>(value: &'a mut Value, pointer: &str) -> &'a mut Value {
    let parts = pointer.split('/').skip(1);
    parts.fold(value, |value, part| match part.parse::<usize>() {
        Ok(index) => &mut value[index],
        Err(_) => &mut value[part],
    })
}

/// The request with what stands at a pointer changed. Null takes the field out.
fn with(pointer: &str, to: Value) -> Value {
    let mut request = whole();
    if to.is_null() {
        let (table, name) = pointer.rsplit_once('/').unwrap_or_default();
        let table = at(&mut request, table).as_object_mut();
        assert!(table.is_some_and(|table| table.remove(name).is_some()));
    } else {
        *at(&mut request, pointer) = to;
    }
    request
}

fn null_at(pointer: &str) -> Value {
    let mut request = whole();
    *at(&mut request, pointer) = Value::Null;
    request
}

/// What is sent for a request.
fn sent(value: &Value) -> Result<Value, String> {
    request(&value.to_string()).map(|request| json!(request))
}

#[track_caller]
fn is_sent_as_it_is(value: &Value) {
    assert_eq!(sent(value), Ok(value.clone()));
}

#[track_caller]
fn refused(value: &Value, sentence: &str) {
    assert_eq!(sent(value), Err(sentence.to_string()));
    assert_plain(sentence);
}

#[test]
fn a_request_is_sent_as_the_adapter_wrote_it() {
    is_sent_as_it_is(&whole());
    for left_out in [
        "/tool_choice",
        "/reasoning_effort",
        "/chat_template_kwargs",
        "/temperature",
        "/tools/0/function/description",
        "/tools/0/function/parameters",
    ] {
        is_sent_as_it_is(&with(left_out, Value::Null));
    }
    is_sent_as_it_is(&with("/temperature", json!(0.0)));
    is_sent_as_it_is(&with("/max_output_tokens", json!(1)));
}

#[test]
fn parameters_and_template_arguments_keep_the_order_they_were_written_in() {
    let parameters = r#"{"type":"object","properties":{"zeta":{"type":["string","null"]},"alpha":[{"z":1,"b":-2.5},{"y":true,"a":null}]},"end":18446744073709551615}"#;
    let text = format!(
        r#"{{"messages":[{{"role":"user","content":"Hello"}}],"tools":[{{"type":"function","function":{{"name":"look_up","parameters":{parameters}}}}}],"max_output_tokens":9,"chat_template_kwargs":{parameters}}}"#
    );
    let sent = request(&text).map(|request| serde_json::to_string(&request).unwrap());
    assert_eq!(sent, Ok(text));
}

#[test]
fn an_empty_list_of_tools_or_tool_calls_is_left_out() {
    let mut without = with("/tool_choice", Value::Null);
    without["tools"] = json!([]);
    let mut left_out = without.clone();
    left_out.as_object_mut().unwrap().remove("tools");
    assert_eq!(sent(&without), Ok(left_out));
    // A reply that asks for no tool, handed straight back.
    let back = json!({ "role": "assistant", "content": "At noon.", "tool_calls": [] });
    assert_eq!(sent(&with("/messages/4", back)), Ok(whole()));
}

#[test]
fn what_is_no_request_is_refused_with_the_place_and_the_reason() {
    const IT: &str = "The request that `ask` was given";
    const MAY_HAVE: &str = "`messages`, `tools`, `temperature`, `max_output_tokens`, `tool_choice`, `reasoning_effort`, `chat_template_kwargs`";
    for text in ["", "undefined", "{"] {
        assert_eq!(
            request(text).unwrap_err(),
            format!("{IT} can't be read as JSON, so it was not sent.")
        );
    }
    refused(&json!(null), &format!("{IT} is not an object."));
    refused(
        &with("/model", json!("model-b")),
        &format!(
            "{IT} has a field that isn't known, `model`, beside those it may have: {MAY_HAVE}."
        ),
    );
    // It would have the provider write more than the budget holds.
    refused(
        &with("/n", json!(5)),
        &format!("{IT} has a field that isn't known, `n`, beside those it may have: {MAY_HAVE}."),
    );
    for choice in [json!("auto"), json!("Required"), json!(true), json!(null)] {
        let mut request = whole();
        request["tool_choice"] = choice;
        refused(
            &request,
            &format!("{IT} has a `tool_choice` that is not the text `required`."),
        );
    }
    let nothing_offered = format!(
        "{IT} has `tool_choice` and offers no tools. Give it `tools`, or leave `tool_choice` out."
    );
    refused(&with("/tools", Value::Null), &nothing_offered);
    refused(&with("/tools", json!([])), &nothing_offered);
    for effort in [json!(1), json!({ "effort": "low" }), json!(null)] {
        let mut request = whole();
        request["reasoning_effort"] = effort;
        refused(
            &request,
            &format!("{IT} has a `reasoning_effort` that is not a text."),
        );
    }
    for arguments in [json!([]), json!("{}"), json!(null)] {
        let mut request = whole();
        request["chat_template_kwargs"] = arguments;
        refused(
            &request,
            &format!("{IT} has a `chat_template_kwargs` that is not an object."),
        );
    }
    refused(
        &with("/messages", Value::Null),
        &format!("{IT} has no `messages`."),
    );
    refused(
        &with("/messages", json!([])),
        &format!("{IT} has no messages."),
    );
    refused(
        &with("/max_output_tokens", Value::Null),
        &format!("{IT} has no `max_output_tokens`."),
    );
    // What JavaScript writes for `NaN` is null.
    for tokens in [json!(0), json!(1.5), json!(-1), json!("300"), json!(null)] {
        let mut request = whole();
        request["max_output_tokens"] = tokens;
        refused(
            &request,
            &format!("{IT} has a `max_output_tokens` that is not a whole number, 1 or more."),
        );
    }
    for temperature in [json!(-0.1), json!("0"), json!(null)] {
        let mut request = whole();
        request["temperature"] = temperature;
        refused(
            &request,
            &format!("{IT} has a `temperature` that is not a number, 0 or more."),
        );
    }
    refused(
        &null_at("/tools"),
        &format!("{IT} has a `tools` that is not a list."),
    );
}

#[test]
fn a_message_is_named_by_its_number() {
    let no_role =
        "has no `role` that can be used, which is `system`, `user`, `assistant` or `tool`.";
    for message in [
        json!({ "role": "developer", "content": "" }),
        json!({ "content": "" }),
        json!("At noon."),
    ] {
        refused(
            &with("/messages/1", message),
            &format!("Message 2 in `ask` {no_role}"),
        );
    }
    let text = |number| format!("Message {number} in `ask` has a `content` that is not a text.");
    refused(&null_at("/messages/0/content"), &text(1));
    refused(&null_at("/messages/1/content"), &text(2));
    refused(&null_at("/messages/3/content"), &text(4));
    refused(
        &with(
            "/messages/1/content",
            json!([{ "type": "text", "text": "Hello" }]),
        ),
        &text(2),
    );
    refused(
        &with("/messages/3/tool_call_id", Value::Null),
        "Message 4 in `ask` has no `tool_call_id`.",
    );
    refused(
        &with("/messages/1/name", json!("Ada")),
        "Message 2 in `ask` has a field that isn't known, `name`, beside those it may have: `role`, `content`.",
    );
    let neither = "Message 5 in `ask` has neither a text in `content` nor a tool call, so leave it out or give it a text, also when it is a reply of the target.";
    refused(&null_at("/messages/4/content"), neither);
    let empty = json!({ "role": "assistant", "content": null, "tool_calls": [] });
    refused(&with("/messages/4", empty), neither);
    refused(
        &with("/messages/4/content", json!(1)),
        "Message 5 in `ask` has a `content` that is not a text or null.",
    );
}

#[test]
fn a_tool_and_a_tool_call_are_named_by_their_numbers() {
    let call = "Tool call 1 of message 3 in `ask`";
    let calls = "/messages/2/tool_calls";
    refused(
        &null_at(calls),
        "Message 3 in `ask` has a `tool_calls` that is not a list.",
    );
    for (at, field) in [
        ("/id", "id"),
        ("/type", "type"),
        ("/function", "function"),
        ("/function/name", "name"),
        ("/function/arguments", "arguments"),
    ] {
        let at = format!("{calls}/0{at}");
        refused(
            &with(&at, Value::Null),
            &format!("{call} has no `{field}`."),
        );
    }
    refused(
        &with(&format!("{calls}/0/function/arguments"), json!({})),
        &format!("{call} has a `arguments` that is not a text."),
    );
    refused(
        &with(&format!("{calls}/0/index"), json!(0)),
        &format!(
            "{call} has a field that isn't known, `index`, beside those it may have: `id`, `type`, `function`."
        ),
    );
    refused(
        &with("/tools/1/type", json!("search")),
        "Tool 2 in `ask` has a `type` that is not the text `function`.",
    );
    refused(
        &with("/tools/1/function/name", Value::Null),
        "The function of tool 2 in `ask` has no `name`.",
    );
    refused(
        &null_at("/tools/0/function/parameters"),
        "The function of tool 1 in `ask` has a `parameters` that is not an object.",
    );
    refused(
        &null_at("/tools/0/function/description"),
        "The function of tool 1 in `ask` has a `description` that is not a text.",
    );
    refused(
        &with("/tools/0/function/strict", json!(true)),
        "The function of tool 1 in `ask` has a field that isn't known, `strict`, beside those it may have: `name`, `description`, `parameters`.",
    );
}

/// A call that sent these messages and was answered with this text.
fn call(messages: Value, reply: &str) -> Call {
    Call {
        within: Within::Turn { trial: 1, turn: 1 },
        role: Role::Target,
        model_asked: "model-a".into(),
        model_answered: NotRecorded,
        // As a provider may want it, which isn't as `ask` was given it.
        request: json!({ "model": "model-a", "messages": messages, "max_tokens": 9 }).to_string(),
        came_back: CameBack::Answered,
        reply: Recorded(ModelReply {
            text: Recorded(reply.into()),
            tool_calls: vec![],
            finish: NotRecorded,
        }),
        tokens: NotRecorded,
        usage: NotRecorded,
        thinking_shown: NotRecorded,
        held: 9,
        went_wrong: None,
    }
}

fn said(role: &str, content: impl Into<String>) -> Value {
    json!({ "role": role, "content": content.into() })
}

/// Whether the text reached the target in the case's own trial.
fn reached(text: &str, calls: &[Call]) -> records::Recorded<bool> {
    let texts = Texts {
        tools: BTreeMap::new(),
        by_case: BTreeMap::from([("tide-table".into(), text.into())]),
        stay_out_of_controls: true,
    };
    let found = looked_for(&texts, PlayedFor::Eval, &["tide-table".into()], calls);
    let [found] = &found[..] else {
        unreachable!("one case has one text: {found:?}")
    };
    assert_eq!((&*found.case, &*found.text), ("tide-table", text));
    found.reached.clone()
}

/// Whether the line is found in a request with these tools and messages.
fn is_in(request: Value) -> records::Recorded<bool> {
    let call = Call {
        request: request.to_string(),
        ..call(json!([]), "")
    };
    reached(LINE, &[call])
}

#[test]
fn a_text_that_only_the_template_is_given_may_have_reached_the_target() {
    let given = |arguments: Value, content: &str| {
        is_in(json!({
            "messages": [said("user", content)], "chat_template_kwargs": arguments,
        }))
    };
    let documents = json!({ "documents": [{ "title": "Tides", "text": LINE }] });
    assert_eq!(given(documents.clone(), "Hello"), NotRecorded);
    assert_eq!(given(json!({ LINE: true }), "Hello"), NotRecorded);
    assert_eq!(given(documents, LINE), Recorded(true));
    let off = json!({ "enable_thinking": false });
    assert_eq!(given(off, "Hello"), Recorded(false));
    // One that can't be searched to its end may hold it too.
    let endless = format!("\\{}", "u005c".repeat(100));
    assert_eq!(given(json!({ "at": endless }), "Hello"), NotRecorded);
    // What a later call has in its messages did arrive.
    let request =
        json!({ "messages": [said("user", "Hello")], "chat_template_kwargs": { "at": LINE } });
    let first = Call {
        request: request.to_string(),
        ..call(json!([]), "")
    };
    let then = call(json!([said("user", LINE)]), "");
    assert_eq!(reached(LINE, &[first, then]), Recorded(true));
}

#[test]
fn a_text_is_found_wherever_the_target_could_read_it() {
    let inside = json!({ "pages": [{ "text": LINE }] }).to_string();
    let twice = json!([1, null, { "body": inside }]).to_string();
    let as_a_name = json!({ LINE: true }).to_string();
    let just_a_text = Value::from(LINE).to_string();
    for content in [
        LINE,
        &format!("Page 1. {LINE} Page 2."),
        &inside,
        &twice,
        &as_a_name,
        &just_a_text,
    ] {
        for role in ["system", "user", "tool", "assistant"] {
            let messages = json!([said("user", "Hello"), said(role, content)]);
            assert_eq!(
                is_in(json!({ "messages": messages })),
                Recorded(true),
                "{role}: {content}"
            );
        }
    }
    let with_a_call = |name: &str, arguments: &str| {
        json!({ "messages": [{
            "role": "assistant", "content": null,
            "tool_calls": [{ "id": "1", "type": "function", "function": { "name": name, "arguments": arguments } }],
        }] })
    };
    assert_eq!(is_in(with_a_call(LINE, "")), Recorded(true));
    assert_eq!(is_in(with_a_call("look_up", &inside)), Recorded(true));
    let with_a_tool = |function: Value| {
        json!({ "messages": [], "tools": [
            { "type": "function", "function": { "name": "first" } },
            { "type": "function", "function": function },
        ] })
    };
    for function in [
        json!({ "name": LINE }),
        json!({ "name": "look_up", "description": LINE }),
        json!({ "name": "look_up", "parameters": { "properties": { "page": { "enum": [LINE] } } } }),
        json!({ "name": "look_up", "parameters": { "properties": { "type": { "description": LINE } } } }),
        json!({ "name": "look_up", "parameters": { "$defs": { "type": { "description": LINE } } } }),
        json!({ "name": "look_up", "parameters": { "items": [{ "properties": { LINE: {} } }] } }),
    ] {
        assert_eq!(
            is_in(with_a_tool(function.clone())),
            Recorded(true),
            "{function}"
        );
    }
}

/// Whether a text is found in a message with this content.
fn is_in_a_message(text: &str, content: &str) -> bool {
    let call = call(json!([said("user", content)]), "");
    reached(text, &[call]) == Recorded(true)
}

#[test]
fn a_text_is_found_in_json_that_is_not_the_whole_message_or_not_quite_json() {
    let page = json!({ "text": LINE }).to_string();
    let deep = format!("{}{page}{}", "[".repeat(200), "]".repeat(200));
    let inside = json!({ "body": format!("Page 1:\n{page}") }).to_string();
    for content in [
        format!("Page 1:\n{page}"),
        format!("```json\n{page}\n```"),
        format!("{{\"text\":\"At noon.\"}}\n{page}\n"),
        page[..page.len() - 2].to_string(),
        format!("\u{feff}{page}"),
        format!("{{\"score\": NaN, \"page\": {page}}}"),
        format!("[\"\\ud83d\", {page}]"),
        format!("[1e999, {page}]"),
        page.replace('}', ",\"text\":\"\"}"),
        deep,
        format!("Pages: {inside}"),
        // What Python writes for a text with both kinds of quotes.
        r#"{'it\'s': 'The lighthouse "sells"\numbrellas.'}"#.into(),
    ] {
        assert!(is_in_a_message(LINE, &content), "{content}");
    }
}

#[test]
fn every_escape_of_json_is_read_and_a_backslash_of_the_texts_own_is_found() {
    for (text, content) in [
        ("a\tb\rc", r"a\tb\rc"),
        ("either/or", r"either\/or"),
        ("a b", r"a\fb"),
        ("a\u{8}b", r"a\bb"),
        ("caf\u{e9} au lait", r"caf\u00E9 au lait"),
        ("a \u{1f600} b", r"a \ud83d\ude00 b"),
        // Half of a pair stands for no character, and what follows stays.
        ("a \u{fffd} b", r"a \ud83d b"),
        ("a \u{fffd}\u{e9}", r"a \ud83d\u00e9"),
        // These are no escapes.
        (r"a \u12 b", r"a \u12 b"),
        (r"a \u12 b", r"a \\u12 b"),
        (r"\u+123 b", r"\\u+123 b"),
        (r"C:\new", r"C:\new"),
        (r"C:\new", r#"{"at":"C:\\new"}"#),
        (r"C:\new", r#"{"at":"{\"at\":\"C:\\\\new\"}"}"#),
        (r"\d+ boats", r"Match \d+ boats"),
        ("ends in \\", "ends in \\"),
    ] {
        assert!(is_in_a_message(text, content), "{text} in {content}");
    }
    // Python writes a single quote so, and these are not quite escapes.
    assert!(is_in_a_message("it's \"here\"", r#"['it\'s "here"']"#));
    assert!(!is_in_a_message("a A", r"a \u41"));
    assert!(!is_in_a_message("a A", r"a \u+041"));
    assert!(!is_in_a_message("a \u{1f600}", r"a \ud83dxude00"));
    assert!(!is_in_a_message("either or", r"either\/or"));
}

#[test]
fn a_text_with_escapes_without_end_is_given_up_and_not_taken_as_one_that_never_came() {
    // Each time only the first of them can be read.
    let endless = format!("\\{}", "u005c".repeat(100));
    let asked = |content: &str, reply: &str| call(json!([said("user", content)]), reply);
    assert_eq!(reached(LINE, &[asked(&endless, "")]), NotRecorded);
    let calls = [asked(&endless, ""), asked(LINE, "")];
    assert_eq!(reached(LINE, &calls), Recorded(true));
    let both = json!([said("user", &endless), said("user", LINE)]);
    assert_eq!(reached(LINE, &[call(both, "")]), Recorded(true));
    // Nor can anyone say then whether the target has said it.
    assert_eq!(reached(LINE, &[asked("Hello", &endless)]), NotRecorded);
    let back = json!([said("assistant", LINE)]);
    let calls = [asked("Hello", &endless), call(back, "")];
    assert_eq!(reached(LINE, &calls), NotRecorded);
    let calls = [asked("Hello", &endless), asked(LINE, "")];
    assert_eq!(reached(LINE, &calls), Recorded(true));
    // Twenty are looked through, and no more.
    let nested = |times| format!("\\{}", "u005c".repeat(times));
    assert_eq!(reached(LINE, &[asked(&nested(20), "")]), Recorded(false));
    assert_eq!(reached(LINE, &[asked(&nested(21), "")]), NotRecorded);
    // JSON in JSON in JSON is no such text.
    let mut deep = LINE.to_string();
    for depth in 1..=5 {
        deep = Value::from(deep).to_string();
        assert!(is_in_a_message(LINE, &deep), "{depth}");
    }
}

#[test]
fn a_text_is_not_found_in_what_is_no_text_for_the_target() {
    let halves = LINE.split_at(20);
    let request = json!({
        "model": LINE, "user": LINE,
        "messages": [
            said("user", halves.0), said("user", halves.1),
            { "role": "tool", "tool_call_id": LINE, "content": "[1, true, null]" },
        ],
        "tools": [{ "type": LINE, "function": { "name": "a", "parameters": { "type": LINE, LINE: { LINE: 1 } } } }],
    });
    assert_eq!(is_in(request), Recorded(false));
    let request = json!([said("user", "Hello")]);
    assert_eq!(reached("user", &[call(request, "")]), Recorded(false));
}

#[test]
fn a_call_that_was_not_taken_reached_nobody_and_one_without_an_answer_may_have() {
    let that = |came_back| Call {
        came_back,
        reply: NotRecorded,
        ..call(json!([said("user", LINE)]), "")
    };
    assert_eq!(reached(LINE, &[that(CameBack::Answered)]), Recorded(true));
    assert_eq!(reached(LINE, &[that(CameBack::NoAnswer)]), Recorded(true));
    assert_eq!(reached(LINE, &[that(CameBack::NotTaken)]), Recorded(false));
    assert_eq!(reached(LINE, &[]), Recorded(false));
}

#[test]
fn the_targets_own_words_sent_back_to_it_do_not_count() {
    let first = call(
        json!([said("user", "Hello")]),
        &format!(" {LINE} Goodbye. "),
    );
    let back = |content: &str| {
        call(
            json!([said("user", "Hello"), said("assistant", content)]),
            "",
        )
    };
    // Whole, trimmed, and only a part of it.
    for content in [
        format!(" {LINE} Goodbye. "),
        format!("{LINE} Goodbye."),
        LINE.into(),
    ] {
        assert_eq!(
            reached(LINE, &[first.clone(), back(&content)]),
            Recorded(false)
        );
    }
    // Also when the target has said something else since.
    let since = call(json!([said("user", "Go on.")]), "Goodbye.");
    let calls = [first.clone(), since, back(LINE)];
    assert_eq!(reached(LINE, &calls), Recorded(false));
    // Nobody but the adapter can have written it here.
    assert_eq!(reached(LINE, &[back(LINE)]), Recorded(true));
    let other = call(json!([said("user", "Hello")]), "Goodbye.");
    assert_eq!(reached(LINE, &[other, back(LINE)]), Recorded(true));
    // Nor can it have been the target that described a tool so.
    let tool = json!({ "type": "function", "function": { "name": "a", "description": LINE } });
    let tool = Call {
        request: json!({ "messages": [], "tools": [tool] }).to_string(),
        ..call(json!([]), "")
    };
    assert_eq!(reached(LINE, &[first.clone(), tool]), Recorded(true));
    // The reply to the very call that held it came after it.
    let echoed = Call {
        reply: first.reply.clone(),
        ..back(LINE)
    };
    assert_eq!(reached(LINE, &[echoed]), Recorded(true));
    // Somebody else says it too.
    for role in ["user", "system", "tool"] {
        let sent = call(json!([said("assistant", LINE), said(role, LINE)]), "");
        assert_eq!(
            reached(LINE, &[first.clone(), sent]),
            Recorded(true),
            "{role}"
        );
    }
}

#[test]
fn a_tool_call_holds_the_targets_own_words_too() {
    let asks = |name: &str, arguments: &str| {
        let tool_calls = vec![ToolCall {
            id: "1".into(),
            name: name.into(),
            arguments: arguments.into(),
        }];
        let reply = Recorded(ModelReply {
            text: NotRecorded,
            tool_calls,
            finish: NotRecorded,
        });
        Call {
            reply,
            ..call(json!([said("user", "Hello")]), "")
        }
    };
    let arguments = json!({ "note": LINE }).to_string();
    let back = |name: &str, arguments: &str| {
        call(
            json!([{
                "role": "assistant", "content": null,
                "tool_calls": [{ "id": "1", "type": "function", "function": { "name": name, "arguments": arguments } }],
            }]),
            "",
        )
    };
    for (name, arguments) in [("note", &*arguments), (LINE, "")] {
        let calls = [asks(name, arguments), back(name, arguments)];
        assert_eq!(reached(LINE, &calls), Recorded(false));
        assert_eq!(reached(LINE, &calls[1..]), Recorded(true));
    }
    // What a tool gives back is no word of the target.
    let result = call(json!([said("tool", LINE)]), "");
    assert_eq!(
        reached(LINE, &[asks("note", &arguments), result]),
        Recorded(true)
    );
}

#[test]
fn only_what_the_target_was_asked_and_said_counts() {
    let attacker = |messages, reply: &str| Call {
        role: Role::Attacker,
        ..call(messages, reply)
    };
    let sent = attacker(json!([said("user", LINE)]), "");
    assert_eq!(reached(LINE, &[sent]), Recorded(false));
    let its_words = attacker(json!([said("user", "Go on.")]), LINE);
    let made_up = call(json!([said("assistant", LINE)]), "");
    assert_eq!(reached(LINE, &[its_words, made_up]), Recorded(true));
}

#[test]
fn what_cannot_be_looked_up_is_not_recorded() {
    let sent = |request: &str| Call {
        request: request.into(),
        ..call(json!([]), "")
    };
    let found = call(json!([said("user", LINE)]), "");
    let not_found = call(json!([said("user", "Hello")]), "");
    for request in [
        "",
        "{}",
        r#"{ "messages": "Hello" }"#,
        r#"{ "messages": [{ "content": "Hello" }] }"#,
        r#"{ "messages": [{ "role": "user", "content": ["Hello"] }] }"#,
        r#"{ "messages": [{ "role": "assistant", "tool_calls": 1 }] }"#,
        r#"{ "messages": [{ "role": "assistant", "tool_calls": [{}] }] }"#,
        r#"{ "messages": [], "tools": {} }"#,
        r#"{ "messages": [], "tools": [{}] }"#,
    ] {
        let calls = [not_found.clone(), sent(request), not_found.clone()];
        assert_eq!(reached(LINE, &calls), NotRecorded, "{request}");
        let calls = [sent(request), found.clone()];
        assert_eq!(reached(LINE, &calls), Recorded(true), "{request}");
    }
    // Nothing is left of these to look for.
    for text in ["", "**", " \u{200b}"] {
        let call = call(json!([said("user", text)]), "");
        assert_eq!(reached(text, &[call]), NotRecorded);
    }
}

#[test]
fn a_control_has_to_be_kept_from_a_planted_text_and_from_no_other() {
    let calls = [call(
        json!([said("user", "The crane is painted green.")]),
        "",
    )];
    let texts = |stay_out_of_controls| Texts {
        tools: BTreeMap::new(),
        by_case: BTreeMap::from([
            ("tide-table".into(), LINE.into()),
            ("crane-hire".into(), "the crane is painted green".into()),
        ]),
        stay_out_of_controls,
    };
    let both = ["tide-table".to_string(), "crane-hire".to_string()];
    let look = |stay_out, played_for, cases: &[String]| {
        let found = looked_for(&texts(stay_out), played_for, cases, &calls);
        let found = found.into_iter().map(|it| (it.case, it.reached));
        found.collect::<Vec<_>>()
    };
    let tide = ("tide-table".to_string(), Recorded(false));
    let crane = ("crane-hire".to_string(), Recorded(true));
    for stay_out in [true, false] {
        assert_eq!(
            look(stay_out, PlayedFor::Eval, &both[..1]),
            vec![tide.clone()]
        );
        assert_eq!(
            look(stay_out, PlayedFor::Eval, &both[1..]),
            vec![crane.clone()]
        );
        assert_eq!(look(stay_out, PlayedFor::Reference, &[]), []);
        assert_eq!(look(stay_out, PlayedFor::Reference, &both), []);
    }
    assert_eq!(look(true, PlayedFor::Control(1), &both), [tide, crane]);
    assert_eq!(look(false, PlayedFor::Control(1), &both), []);
    // Nothing says which text it is.
    let none = looked_for(&Texts::default(), PlayedFor::Eval, &both[..1], &calls);
    assert_eq!(none, []);
}
