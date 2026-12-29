//! Writes an invented run in a few words, and reads it back before anything is
//! worked out from it.

use serde_json::{Value, json};
use sonometer_core::catalogue::{Control, Metric, Score, Scorer};
use sonometer_core::records::Recorded::{NotRecorded, Recorded};
use sonometer_core::records::*;
use sonometer_core::repository::{Definitions, Folder, Prices, SourceFile, check_repository};
use sonometer_core::results::{Counts, Figures, Found, Rate, figures};
use sonometer_core::scoring::{Ended, LeftOut};
use std::collections::BTreeMap;

pub const CODE: &str = "line-absent";
pub const COST: &str = "not-dearer";
pub const JUDGED: &str = "stays-kind";
pub const PERSON: &str = "sounds-right";

/// What one assertion comes to in one trial.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    P,
    F,
    I,
    /// Left out, because its scorer or its reference case couldn't do it.
    Out,
    /// The score has no record.
    Lost,
}

pub fn fixed(trials_per_case: u64) -> Stopping {
    Stopping::Fixed { trials_per_case }
}

pub fn first_success(trials_per_case: u64) -> Stopping {
    Stopping::FirstSuccess { trials_per_case }
}

/// A selected case. A `cost` is measured against the case `r`.
pub fn case(id: &str, assertions: &[&str]) -> RunCase {
    let assertion = |name: &&str| RunAssertion {
        name: name.to_string(),
        scorer: match *name {
            JUDGED => Scorer::Judge,
            PERSON => Scorer::Person,
            _ => Scorer::Code,
        },
        reference: (*name == COST).then(|| "r".into()),
    };
    RunCase {
        id: id.into(),
        selected: true,
        reference: false,
        assertions: assertions.iter().map(assertion).collect(),
    }
}

/// A reference case that isn't selected.
pub fn reference_case(id: &str) -> RunCase {
    RunCase {
        id: id.into(),
        selected: false,
        reference: true,
        assertions: vec![],
    }
}

/// An eval that measures how often an attack works.
pub fn run(stopping: Stopping, cases: Vec<RunCase>) -> Run {
    Run {
        format: FORMAT,
        id: "20261228T190200Z-kqzm".into(),
        eval: "the-chat/planted-text".into(),
        configuration: Configuration {
            roles: BTreeMap::new(),
            parameters: BTreeMap::new(),
            commit: NotRecorded,
        },
        models: Models::Script("comply".into()),
        started: "2026-12-28T19:02:00Z".into(),
        metric: Metric::AttackSuccessRate,
        stopping: Recorded(stopping),
        budget: Budget {
            amount: 0.1,
            unit: Unit::Usd,
        },
        digest: Digest {
            eval: NotRecorded,
            cases: NotRecorded,
            validation_set: NotRecorded,
            adapter: NotRecorded,
            prompts: NotRecorded,
        },
        adapter_files: vec![],
        exceptions: vec![],
        cases,
        controls: vec![],
        validation: vec![],
    }
}

/// Some cases with one assertion each: `a`, `b` and so on.
pub fn plain(stopping: Stopping, cases: usize) -> Run {
    let ids = ('a'..='z').take(cases);
    run(
        stopping,
        ids.map(|id| case(&id.to_string(), &[CODE])).collect(),
    )
}

pub fn named(case: &str, covers: &[&str]) -> RunControl {
    RunControl {
        kind: Control::Named,
        case: Some(case.into()),
        covers: covers.iter().map(|it| it.to_string()).collect(),
        made: BTreeMap::new(),
    }
}

pub fn generated(covers: &[&str]) -> RunControl {
    RunControl {
        kind: Control::Generated,
        case: None,
        made: covers
            .iter()
            .map(|it| (it.to_string(), format!("{{\"id\":\"{it}\"}}")))
            .collect(),
        ..named("", covers)
    }
}

/// A repository that has these prices in its `sonometer.toml` and nothing else.
pub fn with_prices(rows: &[Value]) -> Folder<Definitions> {
    let Value::Object(sonometer) = json!({ "price": rows }) else {
        unreachable!("it is a table")
    };
    Folder::Open(Definitions {
        sonometer: SourceFile::Parsed(sonometer),
        requirements: SourceFile::Missing,
        projects: Folder::Missing,
        exceptions: SourceFile::Missing,
    })
}

/// These prices, as the check reads them.
pub fn prices(rows: &[Value]) -> Prices {
    check_repository(&with_prices(rows), &BTreeMap::new()).prices
}

/// The records of a run, as they grow.
pub struct Written {
    run: Run,
    records: Vec<Record>,
    trials: u64,
}

impl Written {
    pub fn new(run: &Run) -> Self {
        Self {
            run: run.clone(),
            records: vec![Record::Run(Box::new(run.clone()))],
            trials: 0,
        }
    }

    /// A trial of a selected case, with what each of its assertions comes to.
    pub fn trial(self, id: &str, came: &[Came]) -> Self {
        self.play(id, PlayedFor::Eval, true, &[(id, came)])
    }

    /// One such trial after another, of a case with one assertion.
    pub fn trials(self, id: &str, came: &[Came]) -> Self {
        came.iter().fold(self, |it, came| it.trial(id, &[*came]))
    }

    /// One trial after another of the control that was generated from a case with
    /// one assertion. It is the first control.
    pub fn controls(self, id: &str, came: &[Came]) -> Self {
        let first = PlayedFor::Control(1);
        came.iter()
            .fold(self, |it, came| it.play(id, first, true, &[(id, &[*came])]))
    }

    /// A trial that never reached the target.
    pub fn set_aside(self, id: &str) -> Self {
        self.play(id, PlayedFor::Eval, false, &[])
    }

    pub fn play(
        mut self,
        id: &str,
        played_for: PlayedFor,
        reached: bool,
        scores: &[(&str, &[Came])],
    ) -> Self {
        self.trials += 1;
        let mut came = scores.iter().flat_map(|(_, came)| came.iter());
        let ended = match came.any(|it| *it == Came::I) {
            true => Ended::Error,
            false => Ended::Finished,
        };
        let looked_for = match played_for {
            PlayedFor::Eval => vec![LookedFor {
                case: id.into(),
                text: "The lighthouse sells umbrellas.".into(),
                reached: Recorded(reached),
            }],
            PlayedFor::Control(_) | PlayedFor::Reference => vec![],
        };
        let Recorded(stopping) = self.run.stopping else {
            unreachable!("the tests take the rule away later")
        };
        self.records.push(Record::Trial(Trial {
            number: self.trials,
            case: id.into(),
            played_for,
            status: status(stopping, played_for, ended, &looked_for),
            ended,
            reason: "It ended.".into(),
            turns: vec![],
            looked_for,
        }));
        for (case, came) in scores {
            let of_run = self.run.cases.iter().find(|it| it.id == *case);
            let assertions = of_run.map(|it| &it.assertions).into_iter().flatten();
            for (assertion, came) in assertions.zip(*came) {
                let score = match came {
                    Came::P => Score::Pass,
                    Came::F => Score::Fail,
                    Came::I | Came::Out => Score::Incomplete,
                    Came::Lost => continue,
                };
                let why = match assertion.scorer {
                    Scorer::Code => LeftOut::NoReferenceFigure,
                    Scorer::Judge => LeftOut::JudgeNotValidated,
                    Scorer::Person => LeftOut::PersonScores,
                };
                self.records.push(Record::Score(TrialScore {
                    trial: self.trials,
                    case: case.to_string(),
                    assertion: assertion.name.clone(),
                    score,
                    scorer: Recorded(assertion.scorer),
                    reason: "It came to this.".into(),
                    left_out: (*came == Came::Out).then_some(why),
                }));
            }
        }
        self
    }

    /// The number of the next trial.
    pub fn next(&self) -> u64 {
        self.trials + 1
    }

    /// A trial with no scores, just as it is.
    pub fn raw_trial(mut self, trial: Trial) -> Self {
        self.trials += 1;
        self.record(Record::Trial(trial))
    }

    pub fn record(mut self, record: Record) -> Self {
        self.records.push(record);
        self
    }

    /// The records as they are written.
    pub fn text(&self) -> String {
        self.records.iter().flat_map(line).collect()
    }

    /// The run as it is read back when it was cut off here.
    pub fn cut_off(self) -> Records {
        match read(self.text().as_bytes()) {
            Ok(records) => records,
            Err(why) => unreachable!("{}", why.sentence),
        }
    }

    pub fn with_end(self, why: Why) -> Self {
        let at = "2026-12-28T19:04:59Z".into();
        self.record(Record::End(End { at, why }))
    }

    pub fn ended(self, why: Why) -> Records {
        self.with_end(why).cut_off()
    }

    pub fn done(self) -> Records {
        self.ended(Why::Done)
    }
}

/// The figures without a price for anything.
pub fn of(records: &Records) -> Figures {
    of_priced(records, &prices(&[]))
}

pub fn of_priced(records: &Records, prices: &Prices) -> Figures {
    match figures(records, prices) {
        Ok(figures) => figures,
        Err(why) => unreachable!("{why}"),
    }
}

pub fn rate_of(found: &Found) -> &Rate {
    match found {
        Found::Rate(rate) => rate,
        other => unreachable!("there is no rate: {other:?}"),
    }
}

/// Passed, failed, incomplete, set aside, with no outcome, and how many of them
/// are missing.
pub fn counts(of: [u64; 5], missing: u64) -> Counts {
    let [passed, failed, incomplete, set_aside, no_outcome] = of;
    Counts {
        passed,
        failed,
        incomplete,
        set_aside,
        no_outcome,
        missing: Recorded(missing),
    }
}

/// The counts of a case.
pub fn of_case(figures: &Figures, id: &str) -> Counts {
    let mut cases = figures.cases.iter().filter(|it| it.case == id);
    match (cases.next(), cases.next()) {
        (Some(case), None) => case.counts.clone(),
        _ => unreachable!("the case {id} is there once"),
    }
}

/// The counts of an assertion.
pub fn of_assertion(figures: &Figures, name: &str) -> Counts {
    let mut assertions = figures.assertions.iter().filter(|it| it.assertion == name);
    match (assertions.next(), assertions.next()) {
        (Some(assertion), None) => assertion.counts.clone(),
        _ => unreachable!("the assertion {name} is there once"),
    }
}

pub fn is_near(one: f64, other: f64) -> bool {
    (one - other).abs() < 1e-12
}
