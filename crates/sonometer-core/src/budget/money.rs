//! Amounts as whole numbers, so that a sum never drifts and is the same in any
//! order.

use super::tokens::Tokens;
use crate::repository::{CachedInput, Price};

/// The smallest part of a dollar that is counted.
pub const DOLLAR_DECIMALS: usize = 18;
/// Prices are for a million tokens. In this many decimals fewer, the price of a
/// million is the price of one token in the smallest part of a dollar.
const PRICE_DECIMALS: usize = DOLLAR_DECIMALS - 6;

#[derive(Clone, Copy)]
pub enum Rounded {
    Up,
    Down,
}

/// An amount as a whole number of its last decimal place. It starts from the
/// shortest decimal that reads back as the same number, which is the one that
/// somebody wrote. `None` below zero, when it is no number and when it is too
/// large to count.
pub fn counted(amount: f64, decimals: usize, rounded: Rounded) -> Option<u128> {
    if amount < 0.0 {
        return None;
    }
    let text = amount.abs().to_string();
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let kept: String = fraction.chars().take(decimals).collect();
    let count: u128 = format!("{whole}{kept:0<decimals$}").parse().ok()?;
    match rounded {
        Rounded::Up if fraction.len() > decimals => count.checked_add(1),
        Rounded::Up | Rounded::Down => Some(count),
    }
}

/// A count of the smallest parts as dollars. It reads the exact decimal, so it is
/// the number that somebody would write for it.
pub fn dollars(count: u128) -> Option<f64> {
    let digits = format!("{count:0>width$}", width = DOLLAR_DECIMALS + 1);
    let (whole, fraction) = digits.split_at_checked(digits.len() - DOLLAR_DECIMALS)?;
    format!("{whole}.{fraction}").parse().ok()
}

/// What one token of each kind takes from a budget.
#[derive(Clone, Copy, Debug)]
pub struct Rates {
    input: u128,
    cached_input: u128,
    output: u128,
}

impl Rates {
    /// For a budget in tokens.
    pub const TOKENS: Rates = Rates {
        input: 1,
        cached_input: 1,
        output: 1,
    };

    /// `None` when a part of the price has a fault or can't be counted.
    pub fn of(price: &Price) -> Option<Rates> {
        let rate = |dollars| counted(dollars, PRICE_DECIMALS, Rounded::Up);
        let cached_input = match price.cached_input {
            CachedInput::OrdinaryPrice => price.input_per_million,
            CachedInput::PerMillion(dollars) => dollars,
            CachedInput::Unknown => return None,
        };
        Some(Rates {
            input: rate(price.input_per_million)?,
            cached_input: rate(cached_input)?,
            output: rate(price.output_per_million)?,
        })
    }

    pub fn has_own_cached_price(&self) -> bool {
        self.cached_input != self.input
    }

    /// The most that these tokens can take. When nobody said how much of the
    /// input was cached, all of it is taken at the dearer price.
    pub fn most(&self, tokens: &Tokens) -> u128 {
        let input = match tokens.cached_input {
            None => amount(tokens.input, self.input.max(self.cached_input)),
            Some(cached) => amount(tokens.input.saturating_sub(cached), self.input)
                .saturating_add(amount(cached, self.cached_input)),
        };
        input.saturating_add(amount(tokens.output, self.output))
    }
}

/// Stops at the largest number there is, which fits in no budget.
fn amount(tokens: u64, rate: u128) -> u128 {
    u128::from(tokens).saturating_mul(rate)
}
