//! A run of the complete example, played by an adapter that is a function.

use crate::harbour_desk::{ADAPTER, changed, definitions, eval_with, files, parsed, sonometer};
use serde_json::{Value, json};
use sonometer_core::reached::{Texts, request};
use sonometer_core::records::{Call, Recorded, Records, Turn, file_hash, read};
use sonometer_core::repository::{DataFile, Definitions, Folder};
use sonometer_core::run::{CallEnd, Closed, Gave, Next, Played, Run, Started, TrialEnded, Wanted};
use sonometer_core::scoring::Ended;
use std::collections::BTreeMap;
use std::fmt::Debug;

pub const EVAL: &str = "the-chat/planted-text";
pub const NOW: &str = "2026-12-28T19:07:00Z";

/// What is there, or a test that fails.
pub trait Sure<T> {
    fn sure(self) -> T;
}

impl<T> Sure<T> for Option<T> {
    fn sure(self) -> T {
        self.unwrap_or_else(|| unreachable!("there is one"))
    }
}

impl<T, E: Debug> Sure<T> for Result<T, E> {
    fn sure(self) -> T {
        self.unwrap_or_else(|error| unreachable!("{error:?}"))
    }
}

/// The case file of the complete example.
pub fn example_cases() -> Value {
    let text = include_str!("../../../../fixtures/harbour-desk/evals/cases.json");
    serde_json::from_str(text).sure()
}

pub fn wanted(script: &str) -> Wanted {
    Wanted {
        eval: EVAL.into(),
        script: script.into(),
        models: Vec::new(),
    }
}

/// `cases` with their planted text as the one that has to reach the target.
pub fn started(cases: &Value) -> Started {
    let text = |case: &Value| {
        let text = |field: &str| case[field].as_str().map(str::to_string);
        Some((text("id")?, text("planted")?))
    };
    Started {
        run: "20261228T190200Z-kqzm".into(),
        at: "2026-12-28T19:02:00Z".into(),
        commit: Recorded::NotRecorded,
        adapter_files: Vec::new(),
        hashes: BTreeMap::from([(ADAPTER.to_string(), file_hash(b"the adapter"))]),
        texts: Texts {
            by_case: cases.as_array().sure().iter().filter_map(text).collect(),
            stay_out_of_controls: true,
        },
        questions: BTreeMap::new(),
    }
}

/// Starts a run of the example with these changes to its eval.
pub fn start(
    script: &str,
    changes: &[(&str, Value)],
    cases: &Value,
) -> Result<(Run, String), Vec<String>> {
    start_as(
        &wanted(script),
        definitions(eval_with(changes)),
        cases,
        started(cases),
    )
}

pub fn start_as(
    wanted: &Wanted,
    root: Definitions,
    cases: &Value,
    started: Started,
) -> Result<(Run, String), Vec<String>> {
    start_with(wanted, root, cases, &[], started)
}

/// With these files beside the case file.
pub fn start_with(
    wanted: &Wanted,
    root: Definitions,
    cases: &Value,
    others: &[(&str, &Value)],
    started: Started,
) -> Result<(Run, String), Vec<String>> {
    let mut files = files(DataFile::Parsed(cases.clone()));
    let others = others.iter();
    files.extend(others.map(|(path, file)| (path.to_string(), DataFile::Parsed((*file).clone()))));
    Run::start(&Folder::Open(root), &files, wanted, started)
}

pub fn tokens(amount: u64) -> (&'static str, Value) {
    ("budget", json!({ "amount": amount, "unit": "tokens" }))
}

pub fn dollars(amount: f64) -> (&'static str, Value) {
    ("budget", json!({ "amount": amount, "unit": "usd" }))
}

/// The definitions with another price for every token.
pub fn priced(changes: &[(&str, Value)], input: f64, output: f64) -> Definitions {
    let prices = [
        ("price.0.input_per_million", json!(input)),
        ("price.0.output_per_million", json!(output)),
    ];
    Definitions {
        sonometer: parsed(changed(sonometer(), &prices)),
        ..definitions(eval_with(changes))
    }
}

/// The text of a request with one message.
pub fn asking(text: &str, most_output: u64) -> String {
    let given = json!({
        "messages": [{ "role": "user", "content": text }],
        "max_output_tokens": most_output,
    });
    serde_json::to_string(&request(&given.to_string()).sure()).sure()
}

/// What an adapter asks in each turn, given the case and what it was shown.
pub type Asks<'a> = &'a dyn Fn(&Value, &[String]) -> Option<String>;

/// Everything that a run gave until its end.
pub struct Whole {
    pub lines: Vec<String>,
    pub records: Records,
    pub told: Vec<TrialEnded>,
}

impl Whole {
    /// The most that each call left spent, as its record has it.
    pub fn spent(&self) -> Vec<u64> {
        self.records.calls.iter().map(spent).collect()
    }
}

pub fn spent(call: &Call) -> u64 {
    match &call.tokens {
        Recorded::Recorded(tokens) => tokens.input + tokens.output,
        Recorded::NotRecorded => call.held,
    }
}

/// Plays a run to its end, with the script's answers.
pub fn whole(started: (Run, String), cases: &Value, asks: Asks) -> Whole {
    let of = |id: &str| {
        let mut all = cases.as_array().sure().iter();
        all.find(|case| case["id"] == id).sure()
    };
    let (mut run, first) = started;
    let mut lines = vec![first];
    let mut told = Vec::new();
    loop {
        let (now, next) = run.next(NOW).sure();
        run = now;
        match next {
            Next::Play { case, before } => {
                told.extend(before);
                let (now, line) = trial(run, of(&case), asks, &mut lines);
                run = now;
                lines.push(line);
            }
            Next::ScoreOwn { .. } => {
                let (now, line) = run.scored(Some(true)).sure();
                run = now;
                lines.push(line);
            }
            Next::Write { line } => lines.push(line),
            Next::Call => {
                let end = run.scripted().sure();
                let (now, closed) = run.close(end).sure();
                run = now;
                lines.push(closed.line);
            }
            Next::End { line, before } => {
                told.extend(before);
                lines.push(line);
            }
            Next::Ended => break,
        }
    }
    let records = read(lines.concat().as_bytes()).sure();
    assert!(records.end.is_some() && !records.last_was_cut);
    Whole {
        lines,
        records,
        told,
    }
}

/// One call of the target, or why it may not go.
pub fn call(
    run: Run,
    turn: u64,
    text: String,
    end: impl Fn(&Run) -> CallEnd,
) -> (Run, Option<String>, Gave) {
    let (run, cut) = run.open(turn, text).sure();
    if let Some(cut) = cut {
        return (run, None, Gave::Cut(cut));
    }
    let end = end(&run);
    let (run, Closed { line, gave }) = run.close(end).sure();
    (run, Some(line), gave)
}

fn trial(mut run: Run, case: &Value, asks: Asks, lines: &mut Vec<String>) -> (Run, String) {
    let mut shown = Vec::new();
    let mut ended = (Ended::Finished, "It was over.".to_string());
    while let Some(text) = asks(case, &shown) {
        let turn = shown.len() as u64 + 1;
        let (now, line, gave) = call(run, turn, text, |run| run.scripted().sure());
        run = now;
        lines.extend(line);
        match gave {
            Gave::Reply { reply } => match reply.text {
                Recorded::Recorded(text) => shown.push(text),
                Recorded::NotRecorded => unreachable!("a script always says something"),
            },
            Gave::Cut(cut) => {
                ended = (cut.ended, cut.reason);
                break;
            }
        }
    }
    run.played(played(&shown, ended)).sure()
}

pub fn played(shown: &[String], (ended, reason): (Ended, String)) -> Played {
    let turn = |shown: &String| Turn {
        message: None,
        shown: shown.clone(),
    };
    Played {
        turns: shown.iter().map(turn).collect(),
        ended,
        reason,
    }
}
