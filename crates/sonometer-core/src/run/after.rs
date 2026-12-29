//! What a run came to, for whoever prints it. Every sentence about what is
//! missing is made here.

use crate::budget::Rates;
use crate::fields::listed;
use crate::records::{Call, CameBack, End, Models, Recorded, Records, Unreadable, Why, read};
use crate::repository::Prices;
use crate::results::{Figures, NotScored, figures};
use crate::scoring::LeftOut;
use crate::scripts::Script;
use serde::Serialize;
use ts_rs::TS;

const PRICES: &str = "`.sonometer/sonometer.toml`";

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
        .chain(figures.left_out.iter().map(left_out))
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

fn no_outcome(figures: &Figures) -> Option<String> {
    let cases: Vec<&str> = figures
        .eval
        .no_outcome_in
        .iter()
        .map(String::as_str)
        .collect();
    (!cases.is_empty()).then(|| {
        format!(
            "Some trials have no outcome, because nothing could be scored in them. They are of these cases: {}.",
            listed(&cases)
        )
    })
}

fn left_out(it: &NotScored) -> String {
    let why = match it.why {
        LeftOut::PersonScores => "a person has to score it",
        LeftOut::JudgeNotValidated => "the judge didn't pass its validation for it",
        LeftOut::NoReferenceFigure => "its reference case gave no figure to compare with",
    };
    let cases: Vec<&str> = it.cases.iter().map(String::as_str).collect();
    format!(
        "The assertion `{}` counts in no outcome of these cases, because {why}: {}.",
        it.assertion,
        listed(&cases)
    )
}

/// What the run cost, or would have, and what that lacks.
fn cost(records: &Records, figures: &Figures, prices: &Prices) -> String {
    let is_dry = matches!(records.run.models, Models::Script(_));
    let cost = &figures.cost;
    let spent = is_dry.then(|| "Nothing was spent.".to_string());
    let what = match &cost.dollars {
        Recorded::Recorded(_) if records.calls.is_empty() => "No model was called.".to_string(),
        Recorded::Recorded(amount) => {
            let amount = dollars(*amount);
            match is_dry {
                true => format!("These tokens would cost {amount} at the prices in {PRICES}."),
                false => format!("The calls cost {amount} at the prices in {PRICES}."),
            }
        }
        Recorded::NotRecorded => {
            let lacks = lacks(records, figures, prices).join(", and ");
            let what = match is_dry {
                true => "What the calls would have cost isn't known",
                false => "What the calls cost isn't known",
            };
            // Input that was cached may have cost less than what is counted here.
            let known = match cost.cached_input_not_reported {
                0 => "It is at least",
                _ => "What is known comes to",
            };
            // With nothing known, 0 dollars would say nothing.
            let at_least =
                (cost.at_least > 0.0).then(|| format!(" {known} {}.", dollars(cost.at_least)));
            format!("{what}, because {lacks}.{}", at_least.unwrap_or_default())
        }
    };
    let cached = (cost.cached_input_not_reported > 0).then(|| {
        format!(
            "{} said nothing of cached input, so the cost could be less, or more where cached input is the dearer one.",
            calls(cost.cached_input_not_reported)
        )
    });
    let parts: Vec<String> = spent.into_iter().chain([what]).chain(cached).collect();
    parts.join(" ")
}

/// Why a cost isn't recorded. There is always a reason.
fn lacks(records: &Records, figures: &Figures, prices: &Prices) -> Vec<String> {
    let roles = &records.run.configuration.roles;
    let tokens = figures.tokens.values();
    let without: u64 = tokens.map(|it| it.calls_without_tokens).sum();
    let mut not_named = Vec::new();
    let mut not_priced = Vec::new();
    // One that wasn't taken cost nothing.
    let is_taken = |call: &&Call| call.came_back != CameBack::NotTaken;
    for call in records.calls.iter().filter(is_taken) {
        let model = match &call.model_answered {
            Recorded::Recorded(answered) => answered,
            Recorded::NotRecorded => &call.model_asked,
        };
        match roles.get(&call.role) {
            None => not_named.push(call.role.name()),
            Some(asked) if !has_rates(prices, &asked.provider, model) => {
                not_priced.push(model.as_str());
            }
            Some(_) => {}
        }
    }
    let reasons = [
        (without > 0).then(|| format!("{} no tokens on record", have(without))),
        figures
            .a_call_may_be_missing
            .then(|| "a call may have been open when the run was cut off".to_string()),
        (!not_priced.is_empty()).then(|| {
            format!(
                "{PRICES} has no price that can be used for: {}",
                listed(&not_priced)
            )
        }),
        (!not_named.is_empty()).then(|| {
            format!(
                "the run doesn't say which model has the role: {}",
                listed(&not_named)
            )
        }),
    ];
    let reasons: Vec<String> = reasons.into_iter().flatten().collect();
    match reasons.is_empty() {
        true => vec!["it is too large to work out".into()],
        false => reasons,
    }
}

/// Also when a part of the price has a fault or can't be counted.
fn has_rates(prices: &Prices, provider: &str, model: &str) -> bool {
    let price = prices.price_for(provider, model);
    price.and_then(|price| Rates::of(&price)).is_some()
}

fn have(count: u64) -> String {
    let have = if count == 1 { "has" } else { "have" };
    format!("{} {have}", calls(count))
}

fn calls(count: u64) -> String {
    match count {
        1 => "1 call".into(),
        count => format!("{} calls", grouped(&count.to_string())),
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

/// US dollars with every digit there is, so that no small cost looks like none.
fn dollars(amount: f64) -> String {
    let written = amount.to_string();
    let (whole, cents) = written.split_once('.').unwrap_or((&written, ""));
    format!("${}.{cents:0<2}", grouped(whole))
}

/// A whole number with a comma for every thousand.
fn grouped(digits: &str) -> String {
    let count = digits.len();
    let with_comma = |(at, digit): (usize, char)| {
        let is_start = at > 0 && (count - at).is_multiple_of(3);
        is_start.then_some(',').into_iter().chain([digit])
    };
    digits.chars().enumerate().flat_map(with_comma).collect()
}
