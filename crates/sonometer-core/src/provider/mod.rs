//! Workers AI at Cloudflare: what is sent to it, and what each of its answers
//! means. Nothing here holds a token, sends anything or knows the time.

mod body;
mod refused;
mod reply;

use crate::records::Recorded;
use crate::run::CallEnd;
use crate::scoring::Ended;
pub use body::body;
use refused::{Because, Kept, Refused, codes, why};
use reply::reply;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The provider's name in a definition.
pub const CLOUDFLARE: &str = "cloudflare";

/// Whether Cloudflare hosts this model itself. The same address takes models of
/// other companies too.
pub fn is_its_own(model: &str) -> bool {
    model.starts_with("@cf/")
}

/// So many seconds to wait after each refusal of a call, when the provider names
/// no time. After the last one it is tried once more.
const WAITS: [u64; 4] = [5, 10, 20, 40];

/// The longest wait that the provider may ask for, in seconds.
const LONGEST_WAIT: u64 = 60;

/// What came of one try to make a call.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Tried {
    Arrived(Arrived),
    /// It wasn't whole in time.
    TooLate,
    /// The connection couldn't be made, or was cut.
    CutOff,
    /// It was longer than anybody reads.
    TooLong,
}

/// A whole answer over HTTP.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Arrived {
    pub status: u16,
    /// The header `retry-after`.
    pub retry_after: Option<String>,
    /// The header `cf-aig-cache-status`.
    pub cache_status: Option<String>,
    pub body: String,
}

/// What to do after a try.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum After {
    /// The call is over.
    End(CallEnd),
    /// Make the same request again after this time.
    Wait {
        seconds: u64,
        /// What a person is told until then.
        tells: String,
    },
}

/// What a try means. `refusals` counts the earlier ones of the same call that the
/// provider was too busy for. Only what a page of Cloudflare's calls a refusal
/// is one: whatever may have been charged has had no answer.
pub fn after(tried: &Tried, refusals: usize) -> After {
    let arrived = match tried {
        Tried::Arrived(arrived) => arrived,
        Tried::TooLate => {
            let sentence = "Cloudflare gave no whole answer in 120 seconds.";
            return no_answer(Ended::Limit, sentence.into());
        }
        Tried::CutOff => {
            let sentence = "The connection to Cloudflare was cut, or could not be made.";
            return no_answer(Ended::Error, sentence.into());
        }
        Tried::TooLong => {
            let sentence = "The answer of Cloudflare was too long to be read.";
            return no_answer(Ended::Error, sentence.into());
        }
    };
    let is_hit = |it: &String| it.trim().eq_ignore_ascii_case("hit");
    if arrived.cache_status.as_ref().is_some_and(is_hit) {
        return not_taken(
            "The answer came from the cache of an AI Gateway and not from the model, so every trial of a case would be the same one. Turn that cache off.".into(),
        );
    }
    if arrived.status == 200 {
        return match reply(&arrived.body) {
            Some(end) => After::End(end),
            None => no_answer(
                Ended::Error,
                "The answer of Cloudflare can't be read as a reply.".into(),
            ),
        };
    }
    let codes = codes(&arrived.body);
    let status = arrived.status;
    match why(status, &codes, &arrived.body) {
        Err(Kept::Blocked(code)) => no_answer(
            Ended::Error,
            format!(
                "An AI Gateway of the account blocked the text of this call ({}), so the model gave no answer to it.",
                named(status, Some(code))
            ),
        ),
        Err(Kept::MayHaveRun { code, beside }) => {
            let because = beside.map(|it| format!(", because the number {it} stands in it"));
            no_answer(
                Ended::Error,
                format!(
                    "Cloudflare answered with an error ({}), and the call may have been charged{}. {}",
                    named(status, code),
                    because.unwrap_or_default(),
                    listed(code)
                ),
            )
        }
        Ok(Refused {
            because: Because::Busy,
            code,
        }) => busy(arrived, refusals, &named(status, code)),
        Ok(Refused { because, code }) => not_taken(format!(
            "Cloudflare refused {} {}",
            because.sentence(&named(status, code)),
            listed(code)
        )),
    }
}

/// Where a person finds what a code means. Workers AI and the AI Gateway have a
/// page each.
fn listed(code: Option<u64>) -> String {
    let page = match code {
        Some(2000..3000 | 7000..8000) => "ai-gateway/reference/troubleshooting",
        _ => "workers-ai/platform/errors",
    };
    format!("The codes are listed at https://developers.cloudflare.com/{page}/.")
}

fn busy(arrived: &Arrived, refusals: usize, named: &str) -> After {
    let Some(own) = WAITS.get(refusals) else {
        let times = WAITS.len() + 1;
        return not_taken(format!(
            "Cloudflare was too busy for the same call {times} times ({named}). Start the run again later."
        ));
    };
    let seconds = arrived.retry_after.as_deref().and_then(seconds);
    match seconds.unwrap_or(*own) {
        long if long > LONGEST_WAIT => not_taken(format!(
            "Cloudflare refused the call and asked for a wait of {long} seconds ({named}), and Sonometer waits {LONGEST_WAIT} at most. Start the run again later."
        )),
        seconds => After::Wait {
            seconds,
            tells: format!(
                "Cloudflare is busy and didn't take the call ({named}). It is asked again after {seconds} seconds."
            ),
        },
    }
}

/// Whole seconds, however many. A date is none, and Cloudflare writes no dates.
fn seconds(header: &str) -> Option<u64> {
    let digits = header.trim();
    let is_whole = !digits.is_empty() && digits.bytes().all(|it| it.is_ascii_digit());
    is_whole.then(|| digits.parse().unwrap_or(u64::MAX))
}

/// The status with the code that decided. Nothing else of an error is ever shown.
fn named(status: u16, code: Option<u64>) -> String {
    match code {
        Some(code) => format!("status {status}, code {code}"),
        None => format!("status {status}"),
    }
}

fn no_answer(ended: Ended, sentence: String) -> After {
    After::End(CallEnd::NoAnswer { ended, sentence })
}

fn not_taken(sentence: String) -> After {
    After::End(CallEnd::NotTaken { sentence })
}

fn recorded<T>(value: Option<T>) -> Recorded<T> {
    value.map_or(Recorded::NotRecorded, Recorded::Recorded)
}
