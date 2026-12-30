//! A run that is under way. TypeScript only holds on to it.

use crate::question::{ACall, AfterATurn, BeginRun, definitions, files};
use crate::{misread, written};
use serde::Serialize;
use serde::de::DeserializeOwned;
use sonometer_core::plan::Reply;
use sonometer_core::run::{CallEnd, Played, Run};
use ts_rs::TS;
use wasm_bindgen::prelude::wasm_bindgen;

/// Each function gives a reply as JSON text. A refusal after `start` is a
/// mistake in Sonometer itself, and the run is then gone.
#[wasm_bindgen]
#[derive(Default)]
pub struct RunUnderWay(Option<Run>);

#[wasm_bindgen]
impl RunUnderWay {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    /// A `Reply<Begun>` to a `BeginRun`. It may be asked again with another id.
    pub fn start(&mut self, question: &str) -> String {
        let begun = read(question).map(
            |BeginRun {
                 reading,
                 wanted,
                 started,
             }| {
                let root = definitions(reading.root);
                Run::start(&root, &files(reading.files), &wanted, started)
            },
        );
        written(match begun {
            Err(sentence) => Reply::Refused(sentence),
            Ok(Err(reasons)) => Reply::Answer(Begun::Refused(reasons)),
            Ok(Ok((run, line))) => {
                let tells = run.judge_is_tested_first();
                self.0 = Some(run);
                Reply::Answer(Begun::Started { line, tells })
            }
        })
    }

    /// A `Reply<Next>`. `now` is the time in UTC.
    pub fn next(&mut self, now: &str) -> String {
        self.step(|run| run.next(now))
    }

    /// A `Reply<Option<Cut>>` to an `ACall`.
    pub fn open(&mut self, question: &str) -> String {
        self.step(|run| {
            let ACall { turn, request } = read(question)?;
            run.open(turn, request)
        })
    }

    /// A `Reply<String>`: the body of the open call, for the provider.
    pub fn sending(&self) -> String {
        let run = self.0.as_ref().ok_or_else(gone);
        written(reply(run.and_then(Run::sending)))
    }

    /// A `Reply<CallEnd>`.
    pub fn scripted(&self) -> String {
        let end = self.0.as_ref().ok_or_else(gone).and_then(Run::scripted);
        written(reply(end))
    }

    /// A `Reply<Closed>` to a `CallEnd`.
    pub fn close(&mut self, question: &str) -> String {
        self.step(|run| run.close(read::<CallEnd>(question)?))
    }

    /// A `Reply<FromAttacker>` to an `AfterATurn`.
    pub fn message(&mut self, question: &str) -> String {
        self.step(|run| {
            let AfterATurn { turns, own } = read(question)?;
            run.message(&turns, &own)
        })
    }

    /// A `Reply<String>` to a `Played`: the line of the trial.
    pub fn played(&mut self, question: &str) -> String {
        self.step(|run| run.played(read::<Played>(question)?))
    }

    /// A `Reply<String>`: the line of the score. Nothing is no verdict.
    pub fn scored(&mut self, passed: Option<bool>) -> String {
        self.step(|run| run.scored(passed))
    }

    /// A `Reply<Cut>`.
    pub fn interrupt(&mut self) -> String {
        self.step(|run| Ok(run.interrupt()))
    }

    fn step<T: Serialize>(&mut self, step: impl FnOnce(Run) -> Result<(Run, T), String>) -> String {
        let came = self.0.take().ok_or_else(gone).and_then(step);
        written(reply(came.map(|(run, answer)| {
            self.0 = Some(run);
            answer
        })))
    }
}

/// How a run began.
#[derive(Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Begun {
    Started {
        /// The first line of its records.
        line: String,
        /// What a person is told once it is written.
        tells: Option<String>,
    },
    /// Every reason why it can't start.
    Refused(Vec<String>),
}

fn gone() -> String {
    "The run was asked for a step when there was none under way.".into()
}

pub(crate) fn read<Q: DeserializeOwned>(question: &str) -> Result<Q, String> {
    serde_json::from_str(question).map_err(|error| misread(&error))
}

pub(crate) fn reply<T>(came: Result<T, String>) -> Reply<T> {
    match came {
        Ok(answer) => Reply::Answer(answer),
        Err(sentence) => Reply::Refused(sentence),
    }
}
