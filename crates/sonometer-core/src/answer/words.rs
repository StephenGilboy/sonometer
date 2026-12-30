//! What a run came to, in sentences. Every sentence of a report that isn't a
//! validity check's is made here, and none holds what a provider said.

use super::report::Beside;
use crate::budget::{Rates, Stop};
use crate::catalogue::Scorer;
use crate::fields::listed;
use crate::prompts::{JudgeResult, Unusable, has_a_whole_object, judge_results, other_model};
use crate::records::{
    Call, CameBack, JudgeValidation, ModelReply, Models, Part, Recorded, Records, Stopping, Why,
    Within,
};
use crate::repository::{Exception, Prices};
use crate::results::{Comparison, Figures, Found, NotScored, SignTest};
use crate::schedule::{Step, is_cut_short, next};
use crate::scoring::LeftOut;
use crate::scripts::Script;
use schemars::JsonSchema;
use serde::Serialize;
use ts_rs::TS;

const PRICES: &str = "`.sonometer/sonometer.toml`";

/// Past this many, a sentence gives a number in place of the names.
pub(super) const NAMED: usize = 5;

/// Plain sentences on what a reader has to know beside the figures, by the part
/// of the report that they belong to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub struct Remarks {
    /// What keeps the status or the figures from being sure.
    pub status: Vec<String>,
    /// The cases with a trial that has no outcome.
    pub trials: Vec<String>,
    /// What to know of the eval beside its control.
    pub control: Vec<String>,
    /// How the judge did for each assertion that it scores, or that none does.
    pub judge: Vec<String>,
    /// What the calls cost, and what that lacks.
    pub cost: String,
    /// How the run ended.
    pub ended: String,
    /// How the definition of today compares with what was run. The parts that
    /// changed are in `status`.
    pub definition: Vec<String>,
    /// The assertions that couldn't be scored.
    pub left_out: Vec<String>,
}

pub(super) fn remarks(
    records: &Records,
    figures: &Figures,
    prices: &Prices,
    beside: &Beside,
) -> Remarks {
    let selected = figures.cases.len();
    Remarks {
        status: status(records, figures, beside),
        trials: no_outcome(figures).into_iter().collect(),
        control: control(records, figures.comparison.as_ref()),
        judge: judge(records),
        cost: cost(records, figures, prices),
        ended: ended(records, figures),
        definition: definition(records, beside),
        left_out: figures
            .left_out
            .iter()
            .map(|it| left_out(it, selected))
            .collect(),
    }
}

fn status(records: &Records, figures: &Figures, beside: &Beside) -> Vec<String> {
    let whole = records.remarks().into_iter().map(str::to_string);
    let mut remarks: Vec<String> = script(records).into_iter().chain(whole).collect();
    let named = |parts: &[Part]| {
        let names: Vec<&str> = parts.iter().map(|part| part.name()).collect();
        names.join(", ")
    };
    // An exception may take away each check that would say so.
    if records.run.models == Models::Live && !matches!(figures.eval.found, Found::Rate(_)) {
        remarks.push("There is no rate, so nothing can be concluded from the figures.".into());
    }
    let compared = beside.compared;
    if !compared.changed.is_empty() {
        remarks.push(format!(
            "These parts of the definition have changed since the run: {}.",
            named(&compared.changed)
        ));
    }
    if !compared.not_known.is_empty() {
        remarks.push(format!(
            "It is not known whether these parts of the definition have changed since the run: {}.",
            named(&compared.not_known)
        ));
    }
    match beside.exceptions {
        Some(today) => remarks.extend(differences(&records.run.exceptions, today)),
        None => remarks.push(
            "The file `.sonometer/exceptions.toml` cannot be read, so it is not known which exceptions count today, and none does.".into(),
        ),
    }
    remarks
}

/// How the exceptions that count today differ from those that a run recorded.
fn differences(run: &[Exception], today: &[Exception]) -> Vec<String> {
    let same_check =
        |all: &[Exception], one: &Exception| all.iter().find(|it| it.check == one.check).cloned();
    let since = today.iter().filter_map(|it| {
        let name = it.check.name();
        match same_check(run, it) {
            None => Some(format!(
                "The exception for `{name}` was approved after the run, and it counts."
            )),
            Some(before) if before != *it => Some(format!(
                "The exception for `{name}` has changed since the run, and it counts as it is now."
            )),
            Some(_) => None,
        }
    });
    let gone = run.iter().filter(|it| same_check(today, it).is_none());
    let gone = gone.map(|it| {
        format!(
            "The exception for `{}` that the run recorded no longer counts.",
            it.check.name()
        )
    });
    since.chain(gone).collect()
}

/// Whether the run had the definition's own models and parameters, and whether
/// everything else is as it was.
fn definition(records: &Records, beside: &Beside) -> Vec<String> {
    let run = &records.run.configuration;
    let mut remarks = Vec::new();
    match &beside.configured {
        None => remarks.push(
            "The models and parameters that the definition names today can't be told, so it is not known whether this run used them.".into(),
        ),
        Some(configured) => {
            let roles = configured.roles_that_differ(run);
            if !roles.is_empty() {
                let names: Vec<&str> = roles.iter().map(|role| role.name()).collect();
                remarks.push(format!(
                    "This run's model or its provider isn't the one that the definition names for: {}.",
                    names.join(", ")
                ));
            }
            let parameters = configured.parameters_that_differ(run);
            if !parameters.is_empty() {
                remarks.push(format!(
                    "The run and the definition don't have the same values for these parameters: {}.",
                    parameters.join(", ")
                ));
            }
        }
    }
    if beside.compared.changed.is_empty() && beside.compared.not_known.is_empty() {
        let no = if remarks.is_empty() { "No" } else { "No other" };
        remarks.push(format!(
            "{no} part of the definition that could change the result has changed since the run."
        ));
    }
    remarks
}

/// What a dry run shows. Nothing for a live one.
fn script(records: &Records) -> Option<String> {
    let Models::Script(name) = &records.run.models else {
        return None;
    };
    // Another version may have written it.
    let nothing = "A script stood in for every model, so this says nothing about one.";
    if records.trials.is_empty() {
        let none = match records.end {
            Some(_) => "No trial was played",
            None => "No trial is recorded so far",
        };
        return Some(format!(
            "{nothing} {none}, so it doesn't show what the eval does when the target answers."
        ));
    }
    let script = Script::ALL.iter().find(|it| it.name() == name);
    Some(script.map_or(nothing, |it| it.shows()).into())
}

fn no_outcome(figures: &Figures) -> Option<String> {
    let cases = &figures.eval.no_outcome_in;
    (!cases.is_empty()).then(|| {
        let of = match few(cases) {
            Some(names) => format!("these cases: {names}"),
            None => many(cases, figures.cases.len()),
        };
        format!(
            "Some trials have no outcome, because nothing could be scored in them. They are of {of}."
        )
    })
}

/// `selected` is how many cases the eval selects.
fn left_out(it: &NotScored, selected: usize) -> String {
    let why = match it.why {
        LeftOut::PersonScores => "a person has to score it",
        LeftOut::JudgeNotValidated => "its judge has not passed its validation",
        LeftOut::NoReferenceFigure => "its reference case gave no figure to compare with",
    };
    let name = &it.assertion;
    match few(&it.cases) {
        Some(cases) => format!(
            "The assertion `{name}` counts in no outcome of these cases, because {why}: {cases}."
        ),
        None => format!(
            "The assertion `{name}` counts in no outcome of {}, because {why}.",
            many(&it.cases, selected)
        ),
    }
}

pub(super) fn few(names: &[String]) -> Option<String> {
    let few: Vec<&str> = names.iter().map(String::as_str).collect();
    (few.len() <= NAMED).then(|| listed(&few))
}

fn many(cases: &[String], selected: usize) -> String {
    format!("{} of the {selected} selected cases", cases.len())
}

fn control(records: &Records, comparison: Option<&Comparison>) -> Vec<String> {
    let Some(comparison) = comparison else {
        return vec!["No control was played beside this eval.".into()];
    };
    let is_early = is_cut_short(records);
    let mut remarks = Vec::new();
    let shared = "One trial of a control may count for several of these cases.";
    let early = "Not every trial was played, so the two rates can differ though both sides behave the same.";
    let stops_on_success = matches!(
        records.run.stopping,
        Recorded::Recorded(Stopping::FirstSuccess { .. })
    );
    match (comparison.is_shared, is_early) {
        (true, true) => remarks.push(format!("{shared} {early}")),
        (true, false) => remarks.push(shared.into()),
        // Each side stops by its own results.
        (false, true) if stops_on_success => remarks.push(early.into()),
        (false, _) => {}
    }
    if let Some(SignTest::Told(told)) = &comparison.sign_test {
        if told.no_pair > 0 {
            let are = match told.no_pair {
                1 => "1 case is in no pair".to_string(),
                count => format!("{count} cases are in no pair"),
            };
            let early = match is_early {
                true => {
                    " Not every trial was played, so which cases these are may depend on how the run went."
                }
                false => "",
            };
            remarks.push(format!(
                "{are}, because one side has nothing that counts.{early}"
            ));
        }
        if told.uneven_pairs > 0 {
            remarks.push(format!(
                "In {} of {} pairs one side has more scored trials, and so more chances to show the effect.",
                told.uneven_pairs, told.pairs
            ));
        }
    }
    remarks
}

fn judge(records: &Records) -> Vec<String> {
    let mut judged: Vec<&str> = Vec::new();
    // Only a selected case has any.
    for assertion in records.run.cases.iter().flat_map(|case| &case.assertions) {
        if assertion.scorer == Scorer::Judge && !judged.contains(&&*assertion.name) {
            judged.push(&assertion.name);
        }
    }
    if judged.is_empty() {
        return vec!["No judge scores a selected assertion.".into()];
    }
    let results = judge_results(records);
    let one = |name: &str| match results.iter().find(|it| it.assertion == name) {
        Some(result) => validated(records, result),
        None => format!("No entry of a validation set tests the judge for `{name}`."),
    };
    judged.into_iter().map(one).collect()
}

/// How the judge did for one assertion. An entry of a run that is not over may
/// have been asked about and have no result.
fn validated(records: &Records, result: &JudgeResult) -> String {
    let JudgeResult {
        assertion,
        entries,
        asked,
        right,
        ..
    } = result;
    let has_ended = records.end.is_some();
    let missed = asked - right;
    if let Recorded::Recorded(constant) = result.constant {
        let of = format!("The judge got {right} of {} right", counted(*entries));
        let constant = format!("The same verdict every time would get {constant} right.");
        return match missed {
            0 => format!("{of} for `{assertion}`. {constant}"),
            _ => format!(
                "{of} for `{assertion}` and missed {missed}{}, so none of its scores for it count. {} {constant}",
                match result.no_verdict {
                    0 => String::new(),
                    all if all == missed => ", with no verdict that can be used".into(),
                    some => format!(", {some} of them with no verdict that can be used"),
                },
                named_misses(records, assertion)
            ),
        };
    }
    if *asked == 0 {
        let of = format!("for `{assertion}`");
        return match (has_ended, entries) {
            (true, 1) => format!(
                "The run ended before the one entry {of} had a result, so the judge is not tested."
            ),
            (true, all) => format!(
                "The run ended before any of the {all} entries {of} had a result, so the judge is not tested."
            ),
            (false, 1) => {
                format!("So far the one entry {of} has no result, so the judge is not tested yet.")
            }
            (false, all) => format!(
                "So far none of the {all} entries {of} has a result, so the judge is not tested yet."
            ),
        };
    }
    let start = match has_ended {
        true => "The judge's test ended early:",
        false => "So far",
    };
    let have = if *asked == 1 { "has" } else { "have" };
    let of = format!(
        "{start} {asked} of {} for `{assertion}` {have} a result",
        counted(*entries)
    );
    match missed {
        0 => format!(
            "{of}, and the judge got {asked} right. The test is not finished, so it is not known whether the judge can be trusted."
        ),
        _ => format!(
            "{of}, and the judge missed {missed}, so it has not passed and none of its scores for it count. {}",
            named_misses(records, assertion)
        ),
    }
}

fn counted(entries: usize) -> String {
    match entries {
        1 => "1 entry".into(),
        count => format!("{count} entries"),
    }
}

/// The entries of an assertion for which the judge didn't give the right verdict.
fn named_misses(records: &Records, assertion: &str) -> String {
    let missed = records.judge_validations.iter().filter(|it| !it.agrees);
    let entry = |number: u64| {
        let index = usize::try_from(number).ok()?.checked_sub(1)?;
        records.run.validation.get(index)
    };
    let entries = missed.filter_map(|it| entry(it.entry));
    let ids: Vec<&str> = entries
        .filter(|it| it.assertion == assertion)
        .map(|it| it.id.as_str())
        .collect();
    let first = &ids[..ids.len().min(NAMED)];
    let named = match ids.len() - first.len() {
        0 => format!("It missed {}.", listed(first)),
        more => format!("It missed {} and {more} more.", listed(first)),
    };
    let missed = records.judge_validations.iter().filter(|it| !it.agrees);
    let its = missed.filter(|it| entry(it.entry).is_some_and(|it| it.assertion == assertion));
    let cut_off = its.filter(|it| was_cut_off(records, it)).count();
    format!("{named}{}", cut_off_sentence(cut_off, ids.len()))
}

/// Whether the judge gave no verdict only because each of its answers to this
/// entry reached its limit before it was whole. An answer that could be read,
/// that holds a whole object or that ended by itself says something about the
/// judge.
pub(crate) fn was_cut_off(records: &Records, of: &JudgeValidation) -> bool {
    let within = Within::Validation { entry: of.entry };
    let calls = records.calls.iter().filter(|it| it.within == within);
    let is_cut = |call: &Call| {
        // What it may have spent can stand after that.
        let sentence = Unusable::NotTheObject.sentence();
        let is_none = call.went_wrong.as_deref();
        let is_none = is_none.is_some_and(|it| it.starts_with(sentence));
        let has_object = |reply: &ModelReply| matches!(&reply.text, Recorded::Recorded(text) if has_a_whole_object(text));
        is_none
            && matches!(&call.reply, Recorded::Recorded(reply)
                if !has_object(reply)
                    && matches!(&reply.finish, Recorded::Recorded(why) if why == "length"))
    };
    let mut cut = calls.map(is_cut).peekable();
    of.verdict == Recorded::NotRecorded && cut.peek().is_some() && cut.all(|is_cut| is_cut)
}

/// What to add when so many of the misses are no fault of the judge's own
/// verdicts.
pub(crate) fn cut_off_sentence(count: usize, missed: usize) -> String {
    let what = match count {
        0 => return String::new(),
        1 if missed == 1 => "That one has no verdict because the judge's answer was".into(),
        1 => "One of them has no verdict because the judge's answer was".into(),
        all if all == missed => {
            "None of those has a verdict, because the judge's answers were".into()
        }
        many => format!("{many} of them have no verdict because the judge's answers were"),
    };
    format!(
        " {what} cut off at the limit on its output, which says nothing about how well it judges. A model that thinks before it answers can use up that limit. Use one that doesn't."
    )
}

/// Why the run ended, and that it may have spent more than its budget, whatever
/// the reason was.
fn ended(records: &Records, figures: &Figures) -> String {
    let why = why_ended(records, figures);
    let is_told = |call: &Call, sentence: &str| {
        let wrong = call.went_wrong.as_deref();
        wrong.is_some_and(|it| it.ends_with(sentence))
    };
    let mut over = Stop::OVER.into_iter().map(Stop::sentence);
    let over = over.find(|it| records.calls.iter().any(|call| is_told(call, it)));
    match over {
        Some(over) if !why.ends_with(over) => format!("{why} {over}"),
        _ => why,
    }
}

fn why_ended(records: &Records, figures: &Figures) -> String {
    match records.end.as_ref().map(|end| &end.why) {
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
        Some(Why::Stopped(sentence)) => stopped(records, sentence),
        None => "It was cut off, or is still going.".into(),
    }
}

/// Why a run was stopped. The recorded sentence is shown only when Sonometer
/// worded all of it.
fn stopped(records: &Records, sentence: &str) -> String {
    let own = [
        Stop::OverItsBound,
        Stop::MayBeOver,
        Stop::NoAnswers,
        Stop::RoleNotNamed,
    ];
    if own.iter().any(|it| it.sentence() == sentence) || is_of_the_schedule(records, sentence) {
        return format!("It was stopped: {sentence}");
    }
    // Every later call is refused, so the last one is what stopped it.
    if let Some(call) = records.calls.last() {
        if other_model(call).as_deref() == Some(sentence) {
            return format!(
                "It was stopped: The provider answered a call to the {} with another model than `{}`.",
                call.role.name(),
                call.model_asked
            );
        }
        let is_its = call.went_wrong.as_deref() == Some(sentence);
        if is_its && call.came_back == CameBack::NotTaken {
            let role = call.role.name();
            return format!(
                "It was stopped: The provider didn't take a call to the {role}, and a run can't go on without its {role}."
            );
        }
    }
    "It was stopped for a reason that this version of Sonometer doesn't know. Run the eval again."
        .into()
}

/// The recorded reason why a run was stopped, when a report leaves it out.
pub(super) fn not_shown(records: &Records) -> Option<String> {
    let Some(Why::Stopped(sentence)) = records.end.as_ref().map(|end| &end.why) else {
        return None;
    };
    (!stopped(records, sentence).ends_with(sentence)).then(|| sentence.clone())
}

/// Whether the same records, without their end, give this sentence again.
fn is_of_the_schedule(records: &Records, sentence: &str) -> bool {
    let open = Records {
        end: None,
        ..records.clone()
    };
    matches!(next(&open, None), Step::End(Why::Stopped(again)) if again == sentence)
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
    let mut in_place_of = Vec::new();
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
                // The name of any other is the provider's text.
                match *model == call.model_asked {
                    true => not_priced.push(model.as_str()),
                    false => in_place_of.push(call.model_asked.as_str()),
                }
            }
            Some(_) => {}
        }
    }
    let reasons = [
        (without > 0).then(|| format!("{} no tokens on record", have(without))),
        figures
            .a_call_may_be_missing
            .then(|| "a call may be missing, because the records have no end".to_string()),
        (!not_priced.is_empty()).then(|| {
            format!(
                "{PRICES} has no price that can be used for: {}",
                listed(&not_priced)
            )
        }),
        (!in_place_of.is_empty()).then(|| {
            format!(
                "{PRICES} has no price that can be used for a model that answered in place of: {}",
                listed(&in_place_of)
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
