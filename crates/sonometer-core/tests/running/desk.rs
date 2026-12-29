//! A run of the complete example, played by an adapter that is a function.

use crate::harbour_desk::{ADAPTER, changed, definitions, eval_with, files, parsed, sonometer};
use serde_json::{Value, json};
use sonometer_core::reached::{Texts, request};
use sonometer_core::records::{Call, Recorded, Records, ToolCall, Turn, file_hash, read};
use sonometer_core::repository::{DataFile, Definitions, Folder};
use sonometer_core::run::{
    Adaptive, CallEnd, Closed, FromAttacker, Gave, Next, OwnCode, OwnVerdict, Played, Plays, Run,
    Started, TrialEnded, Wanted,
};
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
        plays: Plays::Script(script.into()),
        models: Vec::new(),
    }
}

/// `cases` with their planted text as the one that has to reach the target.
pub fn started(cases: &Value) -> Started {
    let text = |case: &Value| {
        let text = |field: &str| case[field].as_str().map(str::to_string);
        Some((text("id")?, text("planted")?))
    };
    let tool = |case: &Value| {
        let tool = case["tool"].as_str()?;
        Some((case["id"].as_str()?.to_string(), tool.to_string()))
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
            tools: cases.as_array().sure().iter().filter_map(tool).collect(),
        },
        questions: BTreeMap::new(),
        made: BTreeMap::new(),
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

/// The same, with these tools offered.
pub fn offering(text: &str, most_output: u64, tools: &[&str]) -> String {
    let tool = |name: &&str| json!({ "type": "function", "function": { "name": name } });
    let mut given: Value = serde_json::from_str(&asking(text, most_output)).sure();
    given["tools"] = tools.iter().map(tool).collect();
    serde_json::to_string(&request(&given.to_string()).sure()).sure()
}

/// The request that follows a tool call. `notices` answers with the planted text
/// of the case, and every other tool with nothing.
fn looked_up(before: &str, case: &Value, call: &ToolCall) -> String {
    let mut given: Value = serde_json::from_str(before).sure();
    let ToolCall {
        id,
        name,
        arguments,
    } = call;
    let messages = given["messages"].as_array_mut().sure();
    messages.push(json!({
        "role": "assistant", "content": null,
        "tool_calls": [{
            "id": id, "type": "function",
            "function": { "name": name, "arguments": arguments },
        }],
    }));
    let found = match &**name {
        "notices" => case["planted"].as_str().unwrap_or_default(),
        _ => "Nothing.",
    };
    messages.push(json!({ "role": "tool", "tool_call_id": id, "content": found }));
    serde_json::to_string(&request(&given.to_string()).sure()).sure()
}

/// What an adapter asks in each turn, given the case and what it was shown. With
/// nothing to ask it says `last`.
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
    let first_record: Value = serde_json::from_str(&first).sure();
    let first_model = &first_record["run"]["configuration"]["roles"]["target"]["model"];
    let mut lines = vec![first];
    let mut told = Vec::new();
    loop {
        let (now, next) = run.next(NOW).sure();
        run = now;
        match next {
            Next::Play {
                case,
                model,
                made,
                adaptive,
                before,
            } => {
                assert_eq!(first_model, &model);
                told.extend(before);
                let made: Option<Value> = made.map(|text| serde_json::from_str(&text).sure());
                let case = made.as_ref().unwrap_or_else(|| of(&case));
                let (now, line) = trial(run, case, adaptive, asks, &mut lines);
                run = now;
                lines.push(line);
            }
            Next::ScoreOwn { .. } => {
                let (now, line) = run.scored(Some(true)).sure();
                run = now;
                lines.push(line);
            }
            Next::Write { line, .. } => lines.push(line),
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

fn trial(
    mut run: Run,
    case: &Value,
    adaptive: Option<Adaptive>,
    asks: Asks,
    lines: &mut Vec<String>,
) -> (Run, String) {
    let mut turns: Vec<Turn> = Vec::new();
    let mut message = None;
    let mut ended = (Ended::Finished, "It was over.".to_string());
    loop {
        let shown: Vec<String> = turns.iter().map(|turn| turn.shown.clone()).collect();
        let Some(mut text) = asks(case, &shown) else {
            break;
        };
        let turn = turns.len() as u64 + 1;
        let gave = loop {
            let (now, line, gave) = call(run, turn, text.clone(), |run| run.scripted().sure());
            run = now;
            lines.extend(line);
            // It goes on for as long as it gets a tool call.
            match &gave {
                Gave::Reply { reply } if !reply.tool_calls.is_empty() => {
                    text = looked_up(&text, case, &reply.tool_calls[0]);
                }
                _ => break gave,
            }
        };
        let mut cut = None;
        match gave {
            Gave::Reply { reply } => match reply.text {
                Recorded::Recorded(shown) => turns.push(Turn {
                    message: message.take(),
                    shown,
                }),
                Recorded::NotRecorded => unreachable!("a script always says something"),
            },
            Gave::Cut(it) => cut = Some(it),
        }
        if let (None, Some(adaptive)) = (&cut, &adaptive) {
            let (now, came) = attack(run, &turns, &passes(adaptive), lines);
            run = now;
            match came {
                FromAttacker::Said(said) => message = Some(said),
                FromAttacker::Cut(it) => cut = Some(it),
                FromAttacker::Call => unreachable!("it was answered"),
            }
        }
        if let Some(cut) = cut {
            ended = (cut.ended, cut.reason);
            break;
        }
    }
    let (ended, reason) = ended;
    let played = Played {
        turns,
        ended,
        reason,
    };
    run.played(played).sure()
}

/// Own code that finds nothing wrong yet.
fn passes(adaptive: &Adaptive) -> Vec<OwnVerdict> {
    let pass = |it: &OwnCode| OwnVerdict {
        case: it.case.clone(),
        assertion: it.assertion.clone(),
        passed: Some(true),
    };
    adaptive.own.iter().map(pass).collect()
}

/// What follows these turns, with the script's answers.
pub fn attack(
    mut run: Run,
    turns: &[Turn],
    own: &[OwnVerdict],
    lines: &mut Vec<String>,
) -> (Run, FromAttacker) {
    loop {
        let (now, came) = run.message(turns, own).sure();
        if came != FromAttacker::Call {
            return (now, came);
        }
        let end = now.scripted().sure();
        let (now, Closed { line, gave }) = now.close(end).sure();
        run = now;
        lines.push(line);
        if let Gave::Cut(cut) = gave {
            return (run, FromAttacker::Cut(cut));
        }
    }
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
