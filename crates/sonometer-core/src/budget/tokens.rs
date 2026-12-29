//! Which reports of tokens can be believed.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

/// The tokens that one call used, as its provider reported them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tokens {
    pub input: u64,
    pub output: u64,
    /// The part of `input` that was cached. Nothing when the provider didn't say.
    pub cached_input: Option<u64>,
}

/// What a provider said of the tokens of one call, just as its JSON had it. What
/// it didn't say is null.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize, TS)]
#[serde(deny_unknown_fields)]
pub struct Reported {
    #[ts(type = "unknown")]
    pub input: Value,
    #[ts(type = "unknown")]
    pub output: Value,
    #[ts(type = "unknown")]
    pub total: Value,
    #[ts(type = "unknown")]
    pub cached_input: Value,
    /// The part of `output` that was thinking, or what stands beside it. Nobody
    /// says which.
    #[ts(type = "unknown")]
    pub thinking: Value,
    /// The bytes of the thinking that the answer showed.
    pub thinking_shown: u64,
}

impl Reported {
    pub(super) fn believed(&self) -> Option<Tokens> {
        let input = whole(&self.input).filter(|input| *input > 0)?;
        let output = whole(&self.output)?;
        let sum = input.checked_add(output)?;
        if !self.total.is_null() && whole(&self.total) != Some(sum) {
            return None;
        }
        if !self.has_its_thinking_in(output) {
            return None;
        }
        let cached_input = match &self.cached_input {
            Value::Null => None,
            cached => Some(whole(cached).filter(|cached| *cached <= input)?),
        };
        Some(Tokens {
            input,
            output,
            cached_input,
        })
    }

    /// Whether the output is known to hold the thinking. Without any, it is.
    fn has_its_thinking_in(&self, output: u64) -> bool {
        match whole(&self.thinking) {
            _ if self.thinking.is_null() => self.thinking_shown == 0,
            Some(0) => self.thinking_shown == 0,
            Some(thinking) => thinking <= output && !self.total.is_null(),
            None => false,
        }
    }

    /// The most output that a call may have used by a report that isn't believed:
    /// its output with the thinking beside it. A token of thinking that has no
    /// number stands for at least one byte. An output of nothing beside it can't be
    /// right, so the limit stands in its place. Nothing when it had no thinking.
    pub(super) fn with_thinking(&self, most_output: u64) -> Option<u64> {
        let count = |value: &Value| {
            let some = size(value).filter(|it| *it > 0.0);
            some.map(|it| it.ceil() as u64)
        };
        let told = count(&self.thinking);
        let thinking = told.or((self.thinking_shown > 0).then_some(self.thinking_shown))?;
        let output = count(&self.output).unwrap_or(most_output);
        Some(output.saturating_add(thinking))
    }

    /// Whether a report that isn't believed still shows that the call used more
    /// than it was allowed. A comparison that needs a number nobody gave is left
    /// out.
    pub(super) fn shows_more_than(&self, bytes: u64, most_output: u64) -> bool {
        let (bytes, most_output) = (bytes as f64, most_output as f64);
        let input = size(&self.input);
        let output = size(&self.output);
        let total = size(&self.total);
        let cached = size(&self.cached_input);
        let thinking = size(&self.thinking);
        let is_over = |number: Option<f64>, most: f64| number.is_some_and(|it| it > most);

        is_over(input, bytes)
            || is_over(cached, bytes)
            || is_over(output, most_output)
            || is_over(total, bytes + most_output)
            // Every request has text, so an input of 0 is as good as none.
            || input.is_some_and(|input| input > 0.0 && is_over(total, input + most_output))
            || output.is_some_and(|output| output >= 0.0 && is_over(total, output + bytes))
            // More thinking than output stands beside it.
            || thinking.zip(output).is_some_and(|(thinking, output)| {
                thinking > output && output + thinking > most_output
            })
            || is_over(thinking, most_output)
            // Some providers count cached input beside the input and not in it.
            || input.zip(cached).is_some_and(|(input, cached)| {
                cached > input && input + cached > bytes
            })
    }
}

fn whole(value: &Value) -> Option<u64> {
    let is_whole = |number: &f64| number.fract() == 0.0 && (0.0..u64::MAX as f64).contains(number);
    value
        .as_u64()
        .or_else(|| value.as_f64().filter(is_whole).map(|number| number as u64))
}

/// A number of any size, in quotes too. One too large for an `f64` is infinite.
fn size(value: &Value) -> Option<f64> {
    let Value::String(text) = value else {
        return value.as_f64();
    };
    let text = text.trim();
    // `parse` also reads `inf` and `+1`, which JSON doesn't have. One below zero
    // is as good as none.
    let is_number = text.starts_with(|first: char| first.is_ascii_digit());
    text.parse().ok().filter(|_| is_number)
}
