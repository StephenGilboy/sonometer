//! Which errors say that Cloudflare didn't take a call. The codes are those of
//! `workers-ai/platform/errors` and `ai-gateway/reference/troubleshooting` in its
//! documentation, read on 2026-12-29.

use serde::Deserialize;
use serde_json::Value;

/// Why a call wasn't taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Because {
    /// Another try may be taken.
    Busy,
    UsedUp,
    SignIn,
    NeedsPlan,
    NoCredit,
    Gateway,
    Account,
    Model,
    Request,
}

impl Because {
    pub fn sentence(self, named: &str) -> String {
        let (what, advice) = match self {
            Self::Busy => ("the call, because it is busy", "Start the run again later."),
            Self::UsedUp => (
                "the call, because the account has used up its allocation for the day",
                "A new one starts at 00:00 UTC.",
            ),
            Self::SignIn => (
                "the sign-in",
                "Check `CLOUDFLARE_ACCOUNT_ID` and `CLOUDFLARE_API_TOKEN`, whether the token may use Workers AI, and whether the account may use this model.",
            ),
            Self::NeedsPlan => (
                "the model for this account",
                "The model needs a paid plan of Cloudflare Workers.",
            ),
            Self::NoCredit => (
                "the call, because the account has no credit left for it",
                "Its AI Gateway may be set to pay with credits.",
            ),
            Self::Gateway => (
                "the call, because of how the AI Gateway of the account is set up",
                "Another token doesn't change that.",
            ),
            Self::Account => (
                "the address of the account",
                "Check `CLOUDFLARE_ACCOUNT_ID`.",
            ),
            Self::Model => (
                "the model",
                "Check its name in the catalogue of Workers AI, which it may have left.",
            ),
            Self::Request => (
                "the request",
                "It may be too large, or have a field that this model doesn't take.",
            ),
        };
        format!("{what} ({named}). {advice}")
    }
}

/// The model may have made an answer that never came, was blocked or was broken
/// off. These have the last word, whatever stands beside them.
const MAY_HAVE_RUN: [u64; 6] = [2005, 2017, 2030, 2002, 3007, 3008];

/// A gateway in the account blocked the prompt. An eval with a planted text can
/// well meet that, and it says nothing about the next case.
const BLOCKED: [u64; 2] = [2016, 2029];

/// A call that wasn't taken, with the code that says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Refused {
    pub because: Because,
    pub code: Option<u64>,
}

/// Why a call that failed counts all the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kept {
    MayHaveRun {
        code: Option<u64>,
        /// The number that decided, when it stands elsewhere in the body.
        beside: Option<u64>,
    },
    Blocked(u64),
}

/// Whether the call was taken. `codes` are those of the body.
pub(super) fn why(status: u16, codes: &[u64], body: &str) -> Result<Refused, Kept> {
    let find = |these: &[u64]| these.iter().copied().find(|it| codes.contains(it));
    let first = codes.first().copied();
    if let Some(code) = may_have_run(body) {
        // It may only look like a code, so one in its place is named as the code.
        let named = find(&MAY_HAVE_RUN).or(first).unwrap_or(code);
        return Err(Kept::MayHaveRun {
            code: Some(named),
            beside: (!MAY_HAVE_RUN.contains(&named)).then_some(code),
        });
    }
    let at_the_top = codes_at_the_top(body);
    let blocked = |it: &&u64| codes.contains(it) || at_the_top.contains(it);
    if let Some(code) = BLOCKED.iter().find(blocked) {
        return Err(Kept::Blocked(*code));
    }
    // What the codes say under this status, asked from the top.
    let by_code: &[(&[u64], Because)] = match status {
        429 => &[(&[3036], Because::UsedUp), (&[3040], Because::Busy)],
        402 => &[(&[2021, 2052], Because::NoCredit)],
        403 => &[
            (&[5035], Because::NeedsPlan),
            (&[2021], Because::NoCredit),
            (&[2036, 2042, 2049], Because::Gateway),
        ],
        404 => &[(&[7000], Because::Account)],
        400 => &[
            (&[5007], Because::Model),
            (&[7000], Because::Account),
            (&[2044], Because::Gateway),
            (&[3003, 3039, 5004, 7003], Because::Request),
        ],
        _ => &[],
    };
    let mut decided = by_code
        .iter()
        .filter_map(|(these, because)| Some((find(these)?, *because)));
    if let Some((code, because)) = decided.next() {
        let code = Some(code);
        return Ok(Refused { because, code });
    }
    let because = match status {
        429 => Because::Busy,
        401 | 403 => Because::SignIn,
        404 | 410 => Because::Model,
        405 | 413 => Because::Request,
        // A 400 or a 402 is only known to be a refusal by its code.
        _ => {
            return Err(Kept::MayHaveRun {
                code: first,
                beside: None,
            });
        }
    };
    Ok(Refused {
        because,
        code: first,
    })
}

/// The first of those codes that stands anywhere in a body, as a number or in a
/// text, whether the body is JSON or not. No page says where they stand. One that
/// only looks like a code keeps a bound that could have been given back, which is
/// the safe side.
fn may_have_run(body: &str) -> Option<u64> {
    let in_json = serde_json::from_str(body).ok();
    // The text itself too, because a field that is there twice is read once.
    in_words(body).or_else(|| in_json.as_ref().and_then(anywhere))
}

fn anywhere(value: &Value) -> Option<u64> {
    match value {
        Value::Null | Value::Bool(_) => None,
        // Such as `2.017e3`.
        Value::Number(number) => MAY_HAVE_RUN
            .into_iter()
            .find(|code| number.as_f64() == Some(*code as f64)),
        // Without its escapes.
        Value::String(text) => in_words(text),
        Value::Array(list) => list.iter().find_map(anywhere),
        Value::Object(fields) => {
            let mut each = fields.iter();
            each.find_map(|(name, value)| in_words(name).or_else(|| anywhere(value)))
        }
    }
}

fn in_words(text: &str) -> Option<u64> {
    let text = without_escapes(text);
    let words = text.split(|it: char| !it.is_alphanumeric());
    let mut numbers = words.filter_map(|word| word.parse().ok());
    numbers.find(|number| MAY_HAVE_RUN.contains(number))
}

/// Text in JSON inside a text, or in a body that isn't whole, still has its
/// escapes. One of a line break would hide the number after it.
fn without_escapes(text: &str) -> String {
    let text = ["\\n", "\\r", "\\t"]
        .iter()
        .fold(text.to_owned(), |text, it| text.replace(it, " "));
    let mut parts = text.split("\\u");
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |before, part| {
        let sign = part.split_at_checked(4).and_then(|(digits, rest)| {
            let sign = char::from_u32(u32::from_str_radix(digits, 16).ok()?)?;
            Some((sign, rest))
        });
        match sign {
            Some((sign, rest)) => format!("{before}{sign}{rest}"),
            None => format!("{before} {part}"),
        }
    })
}

#[derive(Deserialize)]
struct Failed {
    #[serde(default)]
    errors: Value,
    #[serde(default)]
    error: Value,
}

/// Every code in an error, in the forms that Cloudflare's pages show: a list in
/// `errors`, one error or a list in `error`, and a code in the text of a message,
/// such as `AiGatewayError: 7003: User Input Error`.
pub(super) fn codes(body: &str) -> Vec<u64> {
    let Ok(Failed { errors, error }) = serde_json::from_str(body) else {
        return Vec::new();
    };
    let each = |value: Value| match value {
        Value::Array(list) => list,
        one => vec![one],
    };
    let all = [each(errors), each(error)].concat();
    all.iter().flat_map(codes_of).collect()
}

/// The codes of a body that is one error itself, as the page on guardrails shows
/// it, or that is only a text. Nothing is called a refusal for one of these.
fn codes_at_the_top(body: &str) -> Vec<u64> {
    match serde_json::from_str(body) {
        Ok(error) => codes_of(&error),
        Err(_) => in_text(body).collect(),
    }
}

fn codes_of(error: &Value) -> Vec<u64> {
    let code = error.get("code").and_then(|code| {
        let written = || code.as_str()?.parse().ok();
        code.as_u64().or_else(written)
    });
    let text = error.get("message").unwrap_or(error).as_str();
    code.into_iter()
        .chain(text.into_iter().flat_map(in_text))
        .collect()
}

fn in_text(message: &str) -> impl Iterator<Item = u64> {
    let after = message.split("Error: ").skip(1);
    after.filter_map(|rest| rest.split_once(':')?.0.parse().ok())
}
