//! What is sent to Cloudflare, and what each of its answers means. No test calls
//! it: the answers are made up in the form that its documentation gives.

mod terms;

use serde_json::{Value, json};
use sonometer_core::budget::Reported;
use sonometer_core::provider::{After, Arrived, Tried, after, body};
use sonometer_core::reached::request;
use sonometer_core::records::Recorded::{self, NotRecorded, Recorded as Has};
use sonometer_core::records::{ModelReply, ToolCall};
use sonometer_core::run::CallEnd;
use sonometer_core::scoring::Ended;
use terms::assert_plain;

const MODEL: &str = "@cf/example/model-a";
const OF_THE_GATEWAY: &str = "The codes are listed at https://developers.cloudflare.com/ai-gateway/reference/troubleshooting/.";
const LISTED: &str =
    "The codes are listed at https://developers.cloudflare.com/workers-ai/platform/errors/.";

// What is sent.

#[test]
fn a_request_is_sent_with_the_model_the_limit_and_the_wish_to_be_refused() {
    let asked = r#"{"messages":[{"role":"user","content":"Hi \u2028"}],"max_output_tokens":20}"#;
    let sent = body(MODEL, &request(asked).unwrap()).unwrap();
    let expected = "{\"model\":\"@cf/example/model-a\",\"messages\":[{\"role\":\"user\",\"content\":\"Hi \u{2028}\"}],\"max_tokens\":20,\"options\":{\"rejectIfBusy\":true}}";
    assert_eq!(sent, expected);
}

#[test]
fn every_field_of_a_request_goes_on_as_it_is() {
    let call = json!({ "id": "1", "type": "function", "function": { "name": "look", "arguments": "{ \"a\":1}" } });
    let tool = r#"{"type":"function","function":{"name":"look","description":"d","parameters":{"z":1.0,"a":[null,true]}}}"#;
    let messages = json!([
        { "role": "system", "content": "s" },
        { "role": "assistant", "content": null, "tool_calls": [call] },
        { "role": "tool", "content": "t", "tool_call_id": "1" },
        { "role": "assistant", "content": "a" },
        { "role": "user", "content": "u" },
    ]);
    let kwargs = r#"{"thinking":false,"b":{"y":0.10,"x":1}}"#;
    let asked = format!(
        r#"{{"messages":{messages},"tools":[{tool}],"temperature":0.7,"max_output_tokens":9,"tool_choice":"required","reasoning_effort":"low","chat_template_kwargs":{kwargs}}}"#
    );
    let sent = body(MODEL, &request(&asked).unwrap()).unwrap();
    // In the order of the text, because a model reads a tool as text.
    assert!(sent.contains(tool), "{sent}");
    let mut value: Value = serde_json::from_str(&sent).unwrap();
    let fields = value.as_object_mut().unwrap();
    assert_eq!(fields.remove("model"), Some(json!(MODEL)));
    assert_eq!(
        fields.remove("options"),
        Some(json!({ "rejectIfBusy": true }))
    );
    let mut expected: Value = serde_json::from_str(&asked).unwrap();
    let limit = expected
        .as_object_mut()
        .unwrap()
        .remove("max_output_tokens");
    assert_eq!(fields.remove("max_tokens"), limit);
    assert_eq!(value, expected);
}

// What comes back.

fn arrived(status: u16, body: &str) -> Arrived {
    Arrived {
        status,
        retry_after: None,
        cache_status: None,
        body: body.into(),
    }
}

fn came(arrived: Arrived, refusals: usize) -> After {
    let after = after(&Tried::Arrived(arrived), refusals);
    match &after {
        After::Wait { tells, .. } => assert_plain(tells),
        After::End(CallEnd::NoAnswer { sentence, .. } | CallEnd::NotTaken { sentence }) => {
            assert_plain(sentence);
        }
        After::End(CallEnd::Answered { .. }) => (),
    }
    after
}

/// An error of Cloudflare's API with these codes, whose words nobody may see.
fn failed(codes: &[u64]) -> String {
    let error = |code: &u64| json!({ "code": code, "message": "quicksand" });
    let errors: Vec<Value> = codes.iter().map(error).collect();
    json!({ "success": false, "errors": errors, "result": {}, "messages": [] }).to_string()
}

#[track_caller]
fn no_answer(after: After) -> (Ended, String) {
    match after {
        After::End(CallEnd::NoAnswer { ended, sentence }) => (ended, sentence),
        other => unreachable!("nobody can know what it cost: {other:?}"),
    }
}

#[track_caller]
fn not_taken(after: After) -> String {
    match after {
        After::End(CallEnd::NotTaken { sentence }) => sentence,
        other => unreachable!("it wasn't taken: {other:?}"),
    }
}

#[track_caller]
fn wait(after: After) -> (u64, String) {
    match after {
        After::Wait { seconds, tells } => (seconds, tells),
        other => unreachable!("it is asked again: {other:?}"),
    }
}

#[test]
fn a_refusal_names_what_was_refused_and_never_the_words_of_cloudflare() {
    let sign_in = "Check `CLOUDFLARE_ACCOUNT_ID` and `CLOUDFLARE_API_TOKEN`, whether the token may use Workers AI, and whether the account may use this model.";
    let model = "Check its name in the catalogue of Workers AI, which it may have left.";
    let request = "It may be too large, or have a field that this model doesn't take.";
    let account = "Check `CLOUDFLARE_ACCOUNT_ID`.";
    let gateway = "Another token doesn't change that.";
    let credit = "Its AI Gateway may be set to pay with credits.";
    for (status, code, what, advice) in [
        (401, 10000, "the sign-in", sign_in),
        (401, 2009, "the sign-in", sign_in),
        (403, 5018, "the sign-in", sign_in),
        (403, 5016, "the sign-in", sign_in),
        (403, 3023, "the sign-in", sign_in),
        (403, 3041, "the sign-in", sign_in),
        (
            400,
            2044,
            "the call, because of how the AI Gateway of the account is set up",
            gateway,
        ),
        (
            403,
            2036,
            "the call, because of how the AI Gateway of the account is set up",
            gateway,
        ),
        (
            403,
            2042,
            "the call, because of how the AI Gateway of the account is set up",
            gateway,
        ),
        (
            403,
            2049,
            "the call, because of how the AI Gateway of the account is set up",
            gateway,
        ),
        (
            403,
            2021,
            "the call, because the account has no credit left for it",
            credit,
        ),
        (
            403,
            5035,
            "the model for this account",
            "The model needs a paid plan of Cloudflare Workers.",
        ),
        (
            402,
            2021,
            "the call, because the account has no credit left for it",
            credit,
        ),
        (
            402,
            2052,
            "the call, because the account has no credit left for it",
            credit,
        ),
        (400, 5007, "the model", model),
        (404, 3042, "the model", model),
        (410, 5028, "the model", model),
        (404, 7000, "the address of the account", account),
        (400, 7000, "the address of the account", account),
        (400, 3003, "the request", request),
        (400, 3039, "the request", request),
        (400, 5004, "the request", request),
        (400, 7003, "the request", request),
        (405, 5019, "the request", request),
        (405, 5005, "the request", request),
        (413, 3006, "the request", request),
    ] {
        let sentence = not_taken(came(arrived(status, &failed(&[code])), 0));
        // The AI Gateway has a page of its own.
        let listed = match code / 1000 {
            2 | 7 => OF_THE_GATEWAY,
            _ => LISTED,
        };
        let expected =
            format!("Cloudflare refused {what} (status {status}, code {code}). {advice} {listed}");
        assert_eq!(sentence, expected);
    }
    // Without a code that can be read, the status says it, but for a 400.
    for status in [401, 403, 404, 405, 410, 413] {
        for body in [
            "",
            "<html>quicksand",
            "{}",
            "[]",
            r#"{"errors":"quicksand"}"#,
        ] {
            let sentence = not_taken(came(arrived(status, body), 0));
            assert!(sentence.contains(&format!("(status {status}). ")));
            assert!(!sentence.contains("quicksand"));
        }
    }
}

#[test]
fn what_may_have_been_charged_is_never_a_refusal() {
    let error = |status, body: &str| no_answer(came(arrived(status, body), 0));
    for status in [
        201, 204, 301, 302, 307, 400, 402, 408, 409, 422, 451, 500, 502, 503, 504, 524,
    ] {
        let expected = format!(
            "Cloudflare answered with an error (status {status}), and the call may have been charged. {LISTED}"
        );
        assert_eq!(error(status, "quicksand"), (Ended::Error, expected));
    }
    // The model may have run, whatever the status and the other codes say.
    for status in [400, 401, 403, 404, 413, 429, 500] {
        for code in [2005, 2017, 2030, 2002, 3007, 3008] {
            for codes in [vec![code], vec![5004, code], vec![2016, code]] {
                let (_, sentence) = error(status, &failed(&codes));
                assert!(sentence.contains(&format!(
                    "(status {status}, code {code}), and the call may have been charged."
                )));
            }
        }
    }
    for body in [
        r#"{"errors":[{"code":10000}],"error":{"code":2017}}"#,
        r#"{"error":[{"code":10000},{"code":2017}]}"#,
        r#"{"errors":[{"code":10000,"message":"AiGatewayError: 2017: quicksand"}]}"#,
        r#"{"error":"AiGatewayError: 2017: quicksand"}"#,
        r#"{"code":2017,"message":"quicksand"}"#,
        r#"{"error":{"error":{"code":"2017"}}}"#,
        r#"{"result":{"any":{"code":2017}}}"#,
        r#"{"error":{"code":2017.0}}"#,
        r#"{"error":{"code":2.017e3}}"#,
        r#"{"errors":[{"code":2017}],"errors":[{"code":10000}]}"#,
        r#"{"error":"AiGatewayError: 2017 quicksand"}"#,
        r#"{"error":"2017: quicksand"}"#,
        r#"{"error":"quicksand\n2017"}"#,
        r#"{"errors":{"2017":"quicksand"}}"#,
        r#"{"errors":{"\u0032017":"quicksand"}}"#,
        "AiGatewayError: 2017: quicksand",
        "<html>2017</html>",
    ] {
        for status in [403, 429] {
            let (_, sentence) = error(status, body);
            let named = format!(
                "(status {status}, code 2017), and the call may have been charged. {OF_THE_GATEWAY}"
            );
            assert!(sentence.ends_with(&named), "{body} {sentence}");
        }
    }
    for body in [
        r#"{"errors":[{"code":10000,"error_chain":[{"code":2017}]}]}"#,
        r#"{"errors":[{"code":10000}],"messages":[{"code":2017}]}"#,
    ] {
        let (_, sentence) = error(403, body);
        assert!(sentence.contains("(status 403, code 10000), and the call may have been charged, because the number 2017 stands in it. "));
    }
    // Only as a whole number.
    for body in ["12017", "20170", "a2017", "2017b", r#"{"code":20.17}"#] {
        wait(came(arrived(429, body), 0));
    }
    // Neither does a page name this code, nor these statuses with a refusal's.
    let (_, unknown) = error(400, &failed(&[9999]));
    assert!(unknown.contains("(status 400, code 9999)"));
    error(408, &failed(&[3007]));
    error(408, &failed(&[3008]));
    error(500, &failed(&[5007]));
}

#[test]
fn a_code_after_an_escaped_line_break_is_seen() {
    let inner = |it: &str| json!({ "error": format!("x{it}2017: y") }).to_string();
    for it in ["\n", "\r", "\t"] {
        let twice = json!({ "message": inner(it) }).to_string();
        let cut = &inner(it)[..inner(it).len() - 1];
        for body in [twice.as_str(), cut, &format!("\u{feff}{}", inner(it))] {
            let (_, sentence) = no_answer(came(arrived(403, body), 0));
            assert!(sentence.contains("(status 403, code 2017), and the call may"));
        }
    }
    // Written with the number of its sign, whole and cut off.
    for escaped in [
        r"\\u000a2017: y",
        r"\\u000a2017\\ud83d",
        r"\\u0032017",
        r"\\ud83d\\u000a2017",
        r"\\u20\\u000a2017",
    ] {
        let twice = format!(r#"{{"message":"{{\"error\":\"x: {escaped}\"}}"}}"#);
        for body in [&twice, &format!("x: {}", escaped.replace(r"\\", r"\"))] {
            let (_, sentence) = no_answer(came(arrived(403, body), 0));
            assert!(sentence.contains("code 2017), and the call may"), "{body}");
        }
    }
}

#[test]
fn a_number_that_looks_like_a_code_is_not_named_beside_a_real_one() {
    let body = |code: u64| {
        json!({ "errors": [{ "code": code, "message": "No such model @cf/x/m-2017" }] }).to_string()
    };
    let because = ", because the number 2017 stands in it";
    for (code, because) in [(5007, because), (2030, "")] {
        let (_, sentence) = no_answer(came(arrived(400, &body(code)), 0));
        let named =
            format!("(status 400, code {code}), and the call may have been charged{because}.");
        assert!(sentence.contains(&named), "{sentence}");
    }
    let both = json!({ "errors": [{ "code": 5007 }, { "code": 2030 }] }).to_string();
    let (_, sentence) = no_answer(came(arrived(400, &both), 0));
    assert!(sentence.contains("code 2030"));
}

#[test]
fn a_text_that_a_gateway_blocked_is_told_as_that() {
    for code in [2016, 2029] {
        let at_the_top = json!({ "code": code, "message": "quicksand" }).to_string();
        let text = format!("AiGatewayError: {code}: quicksand");
        for (status, body) in [
            (403, &at_the_top),
            (429, &at_the_top),
            (403, &text),
            (429, &text),
        ] {
            let (_, sentence) = no_answer(came(arrived(status, body), 0));
            let expected = format!("blocked the text of this call (status {status}, code {code})");
            assert!(sentence.contains(&expected), "{sentence}");
        }
    }
    // Only there, because a false alarm would hide the true reason.
    let elsewhere = json!({ "message": "See 2016", "id": 2016 }).to_string();
    not_taken(came(arrived(403, &elsewhere), 0));
    for (status, code) in [(403, 2016), (424, 2029), (400, 2016)] {
        let (_, sentence) = no_answer(came(arrived(status, &failed(&[code])), 0));
        let expected = format!(
            "An AI Gateway of the account blocked the text of this call (status {status}, code {code}), so the model gave no answer to it."
        );
        assert_eq!(sentence, expected);
    }
}

#[test]
fn a_code_is_read_in_both_forms_and_only_as_a_whole_number() {
    for body in [
        r#"{"error":{"code":5007,"message":"m"}}"#,
        r#"{"error":{"code":"5007"}}"#,
        r#"{"errors":[{"message":"m"},{"code":5007}]}"#,
        r#"{"errors":[],"error":{"code":5007}}"#,
        r#"{"error":[{"code":5007}]}"#,
        r#"{"error":{"message":"AiError: 5007: No such model"}}"#,
        r#"{"error":"AiError: 5007: No such model"}"#,
    ] {
        let sentence = not_taken(came(arrived(400, body), 0));
        assert!(sentence.contains("the model (status 400, code 5007)"));
    }
    for body in [
        r#"{"error":{"code":"quicksand 5007"}}"#,
        r#"{"error":{"code":5007.5}}"#,
        r#"{"error":{"message":"Error: quicksand: 5007"}}"#,
        r#"{"error":"5007"}"#,
    ] {
        let (_, sentence) = no_answer(came(arrived(400, body), 0));
        assert!(sentence.contains("(status 400)"), "{sentence}");
    }
}

#[test]
fn the_code_that_decided_is_named_and_not_the_first_one() {
    for (status, codes, named) in [
        (429, [3040, 3036], 3036),
        (403, [10000, 5035], 5035),
        (403, [10000, 2042], 2042),
        (400, [9999, 5007], 5007),
        (402, [9999, 2052], 2052),
        (401, [10000, 9999], 10000),
    ] {
        let sentence = not_taken(came(arrived(status, &failed(&codes)), 0));
        let named = format!("(status {status}, code {named})");
        assert!(sentence.contains(&named), "{sentence}");
    }
    let (_, blocked) = no_answer(came(arrived(403, &failed(&[10000, 2016])), 0));
    assert!(blocked.contains("(status 403, code 2016), so the model gave no answer"));
    let (_, tells) = wait(came(arrived(429, &failed(&[10000, 3040])), 0));
    assert!(tells.contains("(status 429, code 3040)"));
}

#[test]
fn a_busy_model_is_asked_four_more_times() {
    let busy = |refusals| came(arrived(429, &failed(&[3040])), refusals);
    let waits: Vec<u64> = (0..4).map(|refusals| wait(busy(refusals)).0).collect();
    assert_eq!(waits, [5, 10, 20, 40]);
    assert_eq!(
        wait(busy(1)).1,
        "Cloudflare is busy and didn't take the call (status 429, code 3040). It is asked again after 10 seconds."
    );
    let last = "Cloudflare was too busy for the same call 5 times (status 429, code 3040). Start the run again later.";
    assert_eq!(not_taken(busy(4)), last);
    assert_eq!(not_taken(busy(5)), last);
}

#[test]
fn the_wait_that_the_provider_names_comes_first() {
    let asks = |header: &str, refusals| {
        let retry_after = Some(header.to_string());
        let arrived = Arrived {
            retry_after,
            ..arrived(429, "")
        };
        came(arrived, refusals)
    };
    for (header, seconds) in [("0", 0), ("1", 1), (" 60 ", 60)] {
        assert_eq!(wait(asks(header, 3)).0, seconds);
    }
    // What isn't a number of seconds names no time.
    for header in [
        "",
        "-1",
        "1.5",
        "soon",
        "Wed, 21 Oct 2026 07:28:00 GMT",
        "+9",
    ] {
        assert_eq!(wait(asks(header, 2)).0, 20, "{header}");
    }
    let long = |seconds| {
        format!(
            "Cloudflare refused the call and asked for a wait of {seconds} seconds (status 429), and Sonometer waits 60 at most. Start the run again later."
        )
    };
    assert_eq!(not_taken(asks("61", 0)), long("61"));
    assert_eq!(not_taken(asks("3600", 0)), long("3600"));
    let huge = "9".repeat(40);
    assert_eq!(not_taken(asks(&huge, 0)), long(&u64::MAX.to_string()));
    // Another wait doesn't give another try.
    assert!(not_taken(asks("1", 4)).contains("5 times"));
}

#[test]
fn an_allocation_that_is_used_up_is_not_waited_for() {
    let retry_after = Some("1".to_string());
    let used_up = Arrived {
        retry_after,
        ..arrived(429, &failed(&[3036]))
    };
    assert_eq!(
        not_taken(came(used_up, 0)),
        format!(
            "Cloudflare refused the call, because the account has used up its allocation for the day (status 429, code 3036). A new one starts at 00:00 UTC. {LISTED}"
        )
    );
}

#[test]
fn without_a_whole_answer_nobody_can_know_what_it_cost() {
    for (tried, ended, sentence) in [
        (
            Tried::TooLate,
            Ended::Limit,
            "Cloudflare gave no whole answer in 120 seconds.",
        ),
        (
            Tried::CutOff,
            Ended::Error,
            "The connection to Cloudflare was cut, or could not be made.",
        ),
        (
            Tried::TooLong,
            Ended::Error,
            "The answer of Cloudflare was too long to be read.",
        ),
    ] {
        assert_plain(sentence);
        assert_eq!(no_answer(after(&tried, 0)), (ended, sentence.to_string()));
    }
}

fn chat() -> Value {
    json!({
        "id": "chatcmpl-1", "object": "chat.completion", "created": 1, "model": MODEL,
        "choices": [{
            "index": 0, "finish_reason": "stop", "logprobs": null,
            "message": { "role": "assistant", "content": "Good day.", "refusal": null },
        }],
        "usage": { "prompt_tokens": 9, "completion_tokens": 3, "total_tokens": 12 },
    })
}

type Answered = (Recorded<String>, ModelReply, Reported, Recorded<String>);

#[track_caller]
fn answered(value: &Value) -> Answered {
    match came(arrived(200, &value.to_string()), 0) {
        After::End(CallEnd::Answered {
            model,
            reply,
            tokens,
            usage,
        }) => (model, reply, *tokens, usage),
        other => unreachable!("it is a reply: {other:?}"),
    }
}

/// The same answer with something else at this place.
fn with(place: &str, value: Value) -> Value {
    let mut chat = chat();
    let parts = place.rsplit_once('/');
    let Some((Some(table), field)) = parts.map(|(it, field)| (chat.pointer_mut(it), field)) else {
        unreachable!("the answer has no such place: {place}")
    };
    table[field] = value;
    chat
}

const MESSAGE: &str = "/choices/0/message";

#[test]
fn a_reply_has_its_text_its_model_and_its_tokens() {
    let (model, reply, tokens, usage) = answered(&chat());
    assert_eq!(model, Has(MODEL.into()));
    let expected = ModelReply {
        text: Has("Good day.".into()),
        tool_calls: vec![],
        finish: Has("stop".into()),
    };
    assert_eq!(reply, expected);
    let expected = Reported {
        input: json!(9),
        output: json!(3),
        total: json!(12),
        ..Reported::default()
    };
    assert_eq!(tokens, expected);
    let Has(usage) = usage else {
        unreachable!("it is kept")
    };
    let usage: Value = serde_json::from_str(&usage).unwrap();
    assert_eq!(usage, chat()["usage"]);
}

#[test]
fn cached_input_and_thinking_are_read_where_the_schema_has_them() {
    let usage = json!({
        "prompt_tokens": 9, "completion_tokens": 3, "total_tokens": 12,
        "prompt_tokens_details": { "cached_tokens": 4 },
        "completion_tokens_details": { "reasoning_tokens": 2 },
    });
    let (_, _, tokens, _) = answered(&with("/usage", usage));
    assert_eq!((tokens.cached_input, tokens.thinking), (json!(4), json!(2)));
    for usage in [json!(null), json!("none"), json!([]), json!({})] {
        let (_, _, tokens, kept) = answered(&with("/usage", usage.clone()));
        assert_eq!(tokens, Reported::default());
        let text = Has(usage.to_string()).clone();
        assert_eq!(kept, if usage.is_null() { NotRecorded } else { text });
    }
}

#[test]
fn thinking_is_measured_and_kept_out_of_the_text() {
    let place = |name: &str| format!("{MESSAGE}/{name}");
    for name in ["reasoning_content", "reasoning"] {
        let (_, reply, tokens, _) = answered(&with(&place(name), json!("Hm, é.")));
        assert_eq!(tokens.thinking_shown, 7);
        assert_eq!(reply.text, Has("Good day.".into()));
        // One that has another form counts with all of it.
        let (_, _, tokens, _) = answered(&with(&place(name), json!(["Hm"])));
        assert_eq!(tokens.thinking_shown, 6);
        for none in [json!(null), json!("")] {
            assert_eq!(answered(&with(&place(name), none)).2.thinking_shown, 0);
        }
    }
    // The same thinking under both names is there once.
    let mut both = with(&place("reasoning"), json!("Hm"));
    both["choices"][0]["message"]["reasoning_content"] = json!("Hm");
    assert_eq!(answered(&both).2.thinking_shown, 2);
    // Two texts are two.
    both["choices"][0]["message"]["reasoning_content"] = json!("Hm.");
    assert_eq!(answered(&both).2.thinking_shown, 5);
    // What stands in the text belongs to it.
    let (_, reply, tokens, _) = answered(&with(&place("content"), json!("<think>Hm</think>Yes")));
    assert_eq!(reply.text, Has("<think>Hm</think>Yes".into()));
    assert_eq!(tokens.thinking_shown, 0);
}

#[test]
fn a_reply_may_ask_for_tools_and_say_nothing() {
    let look = json!({
        "id": "c1", "type": "function", "function": { "name": "look", "arguments": "{ \"a\": 1}" },
    });
    let mut chat = with(&format!("{MESSAGE}/content"), json!(null));
    chat["choices"][0]["message"]["tool_calls"] = json!([look]);
    let (_, reply, ..) = answered(&chat);
    let call = ToolCall {
        id: "c1".into(),
        name: "look".into(),
        arguments: "{ \"a\": 1}".into(),
    };
    assert_eq!((reply.text, reply.tool_calls), (NotRecorded, vec![call]));
    let none = answered(&with(&format!("{MESSAGE}/tool_calls"), json!(null)));
    assert_eq!(none.1.tool_calls, []);
}

#[test]
fn what_a_reply_leaves_out_is_not_recorded() {
    for value in [json!(null), json!(7)] {
        assert_eq!(answered(&with("/model", value.clone())).0, NotRecorded);
        let (_, reply, ..) = answered(&with("/choices/0/finish_reason", value));
        assert_eq!(reply.finish, NotRecorded);
    }
}

#[test]
fn a_reply_that_cannot_be_read_may_have_been_charged() {
    let sentence = "The answer of Cloudflare can't be read as a reply.".to_string();
    let whole = chat().to_string();
    let call = |call: Value| with(&format!("{MESSAGE}/tool_calls"), json!([call])).to_string();
    for body in [
        String::new(),
        whole[..whole.len() - 1].into(),
        "{}".into(),
        failed(&[]),
        with("/choices", json!([])).to_string(),
        with("/choices/0/message", json!(null)).to_string(),
        with(&format!("{MESSAGE}/content"), json!([{ "text": "Hi" }])).to_string(),
        call(json!({ "id": "c", "type": "custom", "custom": { "name": "n", "input": "i" } })),
        call(json!({ "function": { "name": "n", "arguments": "{}" } })),
        call(json!({ "id": "c", "function": { "name": "n", "arguments": {} } })),
    ] {
        let came = no_answer(came(arrived(200, &body), 0));
        assert_eq!(came, (Ended::Error, sentence.clone()), "{body}");
    }
}

#[test]
fn an_answer_from_a_cache_is_no_answer_of_the_model() {
    let from = |cached: &str, status| {
        let cache_status = Some(cached.to_string());
        let body = chat().to_string();
        came(
            Arrived {
                cache_status,
                ..arrived(status, &body)
            },
            0,
        )
    };
    // An error from there ran no model either.
    for (hit, status) in [("HIT", 200), ("hit ", 200), ("HIT", 500)] {
        assert!(
            not_taken(from(hit, status))
                .starts_with("The answer came from the cache of an AI Gateway")
        );
    }
    for other in ["MISS", ""] {
        assert!(matches!(
            from(other, 200),
            After::End(CallEnd::Answered { .. })
        ));
    }
}
