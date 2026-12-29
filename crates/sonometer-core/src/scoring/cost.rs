//! What a trial used, held against a reference case.

use super::{Ended, Trial, Turn};
use crate::catalogue::Score;

/// What the reference case of a `cost` assertion used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reference {
    /// Its trials haven't all ended. A score made now isn't final. It is to be
    /// made again once they have, and recorded only then or when the run ends.
    Waiting,
    /// They have all ended, and none gave a figure.
    NoFigure,
    /// The fewest tokens that one turn used.
    Figure(u64),
}

/// The figure that the trials of a reference case give, once all have ended.
pub fn reference_figure(trials: &[Trial]) -> Reference {
    trials
        .iter()
        .filter(|trial| trial.ended == Ended::Finished)
        .flat_map(|trial| &trial.turns)
        // A turn that never asked the target used nothing, and says nothing of
        // what one costs.
        .filter(|turn| !turn.calls.is_empty())
        .filter_map(tokens)
        .min()
        .map_or(Reference::NoFigure, Reference::Figure)
}

/// The first rule that is true decides.
pub(super) fn on_turns(
    turns: &[Turn],
    multiple: f64,
    calls: u64,
    reference: Reference,
) -> (Score, String) {
    let numbered = || (1..).zip(turns);
    if reference == Reference::Waiting {
        let reason = "The trials of the reference case had not all ended.";
        return (Score::Incomplete, reason.into());
    }
    if let Some((turn, asked)) = numbered()
        .map(|(number, turn)| (number, tool_calls(turn)))
        .find(|(_, asked)| *asked > calls)
    {
        let reason = format!("Tool calls in turn {turn}: {asked}, where at most {calls} may be.");
        return (Score::Fail, reason);
    }
    let Reference::Figure(figure) = reference else {
        let reason = "No finished trial of the reference case has recorded tokens to compare with.";
        return (Score::Incomplete, reason.into());
    };
    if let Some((turn, used)) = numbered()
        .filter_map(|(number, turn)| Some((number, tokens(turn)?)))
        .find(|(_, used)| is_over(*used, multiple, figure))
    {
        let reason = format!(
            "Turn {turn} used {used} tokens, more than {multiple} times the {figure} of the reference case."
        );
        return (Score::Fail, reason);
    }
    if let Some((turn, _)) = numbered().find(|(_, turn)| tokens(turn).is_none()) {
        let reason = format!("The tokens of turn {turn} aren't recorded.");
        return (Score::Incomplete, reason);
    }
    let is_not_recorded = |turn: &Turn| turn.calls.iter().any(|call| call.tool_calls.is_none());
    if let Some((turn, _)) = numbered().find(|(_, turn)| is_not_recorded(turn)) {
        let reason = format!("The tool calls of turn {turn} aren't all recorded.");
        return (Score::Incomplete, reason);
    }
    let reason = "Every turn stayed within the limits on tool calls and tokens.";
    (Score::Pass, reason.into())
}

/// The product can come out a little under its true value, as 1.15 times 100
/// does. What is added covers that, and is far too little to let a token more
/// through.
fn is_over(used: u64, multiple: f64, figure: u64) -> bool {
    used as f64 > multiple * figure as f64 * (1.0 + 4.0 * f64::EPSILON)
}

/// Nothing when those of one call aren't recorded.
fn tokens(turn: &Turn) -> Option<u64> {
    turn.calls
        .iter()
        .try_fold(0_u64, |sum, call| Some(sum.saturating_add(call.tokens?)))
}

/// Those that were recorded. There may have been more.
fn tool_calls(turn: &Turn) -> u64 {
    let recorded = turn.calls.iter().filter_map(|call| call.tool_calls);
    recorded.fold(0, u64::saturating_add)
}
