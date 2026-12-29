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

/// The model may have made an answer that never came or was blocked. These have
/// the last word, whatever stands beside them.
const MAY_HAVE_RUN: [u64; 3] = [2005, 2017, 2030];

/// A gateway in the account blocked the prompt. An eval with a planted text can
/// well meet that, and it says nothing about the next case.
const BLOCKED: [u64; 2] = [2016, 2029];

pub(super) fn is_blocked(codes: &[u64]) -> bool {
    codes.iter().any(|code| BLOCKED.contains(code))
}

/// Nothing when nobody can know whether the call was charged.
pub(super) fn why(status: u16, codes: &[u64]) -> Option<Because> {
    let has = |code| codes.contains(&code);
    if MAY_HAVE_RUN.into_iter().any(has) || is_blocked(codes) {
        return None;
    }
    Some(match status {
        429 if has(3036) => Because::UsedUp,
        429 => Because::Busy,
        402 if has(2021) || has(2052) => Because::NoCredit,
        403 if has(5035) => Because::NeedsPlan,
        401 | 403 => Because::SignIn,
        404 if has(7000) => Because::Account,
        404 | 410 => Because::Model,
        405 | 413 => Because::Request,
        // A 400 is only known to be a refusal by its code.
        400 if has(5007) => Because::Model,
        400 if has(7000) => Because::Account,
        400 if has(2044) => Because::SignIn,
        400 if [3003, 3039, 5004, 7003].into_iter().any(has) => Because::Request,
        _ => return None,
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
