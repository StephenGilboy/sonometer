//! What a run came to, for whoever prints it. Every sentence about what is
//! missing is made here.

use crate::answer::{cost, left_out, no_outcome};
use crate::records::{End, Models, Recorded, Unreadable, Why, read};
use crate::repository::Prices;
use crate::results::{Figures, figures};
use crate::scripts::Script;
use serde::Serialize;
use ts_rs::TS;

/// The format of the answer. It isn't the format of the records.
const FORMAT: u32 = 1;

/// The counts and rates of a run, with what a reader has to know beside them.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct RunAnswer {
    /// The format of this answer.
    pub format: u32,
    /// The run's id.
    pub run: String,
    /// The eval's full id.
    pub eval: String,
    pub models: Models,
    /// In UTC, such as `2026-12-28T19:02:00Z`.
    pub started: String,
    /// Null when the run was cut off.
    pub end: Option<End>,
    /// How it ended, in one sentence.
    pub ended: String,
    pub figures: Figures,
    /// What the figures lack, what it cost and what a script shows, each in a
    /// sentence or two.
    pub remarks: Vec<String>,
    /// 0 when the run ended by itself or by its budget, and otherwise 1.
    pub exit_code: u8,
}

/// Reads the bytes of a run's records. It is refused with a sentence.
pub fn comes_to(bytes: &[u8], prices: &Prices) -> Result<RunAnswer, String> {
    let records = read(bytes).map_err(|Unreadable { sentence, .. }| sentence)?;
    let figures = figures(&records, prices).map_err(|error| error.to_string())?;
    let why = records.end.as_ref().map(|end| &end.why);
    let whole = records.remarks().into_iter().map(str::to_string);
    let remarks = whole
        .chain(no_outcome(&figures))
        .chain(
            figures
                .left_out
                .iter()
                .map(|it| left_out(it, figures.cases.len())),
        )
        .chain([cost(&records, &figures, prices)])
        .chain(script(&records.run.models))
        .collect();
    Ok(RunAnswer {
        format: FORMAT,
        ended: ended(why, &figures),
        exit_code: u8::from(!matches!(why, Some(Why::Done | Why::Budget))),
        figures,
        remarks,
        run: records.run.id,
        eval: records.run.eval,
        models: records.run.models,
        started: records.run.started,
        end: records.end,
    })
}

fn ended(why: Option<&Why>, figures: &Figures) -> String {
    match why {
        // Only `until_reached` ends so with trials that are missing.
        Some(Why::Done) if matches!(figures.eval.counts.missing, Recorded::Recorded(missing) if missing > 0) => {
            "It ended because no case had a trial left to play, and some had too few that count."
                .into()
        }
        Some(Why::Done) => "It ended because every case had enough trials.".into(),
        Some(Why::Budget) => {
            "It ended because what was left of the budget didn't cover the next call.".into()
        }
        Some(Why::Interrupted) => "It was interrupted.".into(),
        Some(Why::Stopped(sentence)) => format!("It was stopped: {sentence}"),
        None => "It was cut off before its end was recorded.".into(),
    }
}

fn script(models: &Models) -> Option<String> {
    match models {
        Models::Live => None,
        Models::Script(name) => {
            let script = Script::ALL.iter().find(|it| it.name() == name);
            Some(match script {
                Some(script) => script.shows().into(),
                // Another version wrote it.
                None => "A script stood in for every model, so this says nothing about one.".into(),
            })
        }
    }
}
