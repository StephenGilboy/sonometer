//! One run of an eval: whether it may start, and what it came to.

mod after;
mod before;

pub use after::{RunAnswer, comes_to};
pub use before::{MayStart, Wanted, hides, may_start};
