//! A case that the adapter's `control` made from another one.

use crate::cases::Goal;
use serde_json::{Map, Value};

/// Why a made case can't be played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Faulty {
    /// It is no object that is written as JSON.
    NoCase,
    NoGoal,
}

/// What the attacker wants in a made case, and nothing when it has none.
/// `adaptive` is the field that marks a case as adaptive.
pub fn made_goal(adaptive: Option<&str>, made: &str) -> Result<Option<Goal>, Faulty> {
    let made: Map<String, Value> = serde_json::from_str(made).map_err(|_| Faulty::NoCase)?;
    let marks = adaptive.and_then(|field| made.get(field));
    match marks.filter(|value| !value.is_null()) {
        Some(value) => Goal::of(value).map(Some).ok_or(Faulty::NoGoal),
        None => Ok(None),
    }
}
