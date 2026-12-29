//! The sign test, which takes each pair of a case and its control as one
//! observation.

use statrs::function::beta::beta_reg;

/// With fewer pairs, no result could be told from chance: five that all differ
/// one way have a p-value of 0.0625.
pub const FEWEST_PAIRS: u64 = 6;

/// The exact two-sided p-value for this many pairs that differ one way and this
/// many that differ the other way. Without a difference, each is as likely.
pub fn sign_test(higher: u64, lower: u64) -> f64 {
    let (fewer, more) = (higher.min(lower), higher.max(lower));
    // One more on one side is as near to even as an odd number of pairs can be.
    if more - fewer <= 1 {
        return 1.0;
    }
    // The chance of `fewer` or less among them all, at one half each.
    let one_side = beta_reg(more as f64, fewer as f64 + 1.0, 0.5);
    (2.0 * one_side).min(1.0)
}
