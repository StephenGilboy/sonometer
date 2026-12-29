//! A run of a few trials, written in a few words.

use super::sample::{self, first, text};
use sonometer_core::catalogue::{Control, Score, Scorer};
use sonometer_core::records::Recorded::{NotRecorded, Recorded};
use sonometer_core::records::*;
use sonometer_core::scoring::Ended;
use std::collections::BTreeMap;

/// A run that selects these cases, each with one assertion.
pub fn run_of(stopping: Stopping, cases: &[&str], controls: Vec<RunControl>) -> Run {
    let case = |id: &&str| RunCase {
        id: id.to_string(),
        selected: true,
        reference: false,
        assertions: vec![sample::assertion("line-absent", Scorer::Code, None)],
    };
    Run {
        stopping: Recorded(stopping),
        cases: cases.iter().map(case).collect(),
        controls,
        ..sample::run()
    }
}

pub fn control(kind: Control, case: Option<&str>, covers: &[&str]) -> RunControl {
    RunControl {
        kind,
        case: case.map(str::to_string),
        covers: covers.iter().map(|it| it.to_string()).collect(),
        made: match kind {
            Control::Generated => covers
                .iter()
                .map(|it| (it.to_string(), format!("{{\"id\":\"{it}\"}}")))
                .collect(),
            Control::Named | Control::Argued => BTreeMap::new(),
        },
    }
}

/// What a trial comes to, for each case that it is scored for.
#[derive(Clone, Copy, PartialEq)]
pub enum Came {
    Pass,
    Fail,
    /// It was cut short.
    Cut,
    /// The planted text never reached the target.
    NotReached,
}

/// One trial of a case: the eval's, or that of the control in this position.
pub type Played<'a> = (&'a str, Option<u64>, Came);

/// The records of these trials, with all their scores.
pub fn records_of(run: &Run, played: &[Played], why: Option<Why>) -> Vec<Record> {
    let mut records = vec![first(run.clone())];
    for (number, (case, control, came)) in (1..).zip(played) {
        let played_for = control.map_or(PlayedFor::Eval, PlayedFor::Control);
        let ended = match came {
            Came::Cut => Ended::Error,
            Came::Pass | Came::Fail | Came::NotReached => Ended::Finished,
        };
        let looked_for = vec![LookedFor {
            case: case.to_string(),
            text: "The lighthouse sells umbrellas.".into(),
            reached: Recorded(*came != Came::NotReached),
        }];
        let looked_for = if control.is_none() {
            looked_for
        } else {
            vec![]
        };
        let status = match run.stopping {
            Recorded(stopping) => status(stopping, played_for, ended, &looked_for),
            NotRecorded => TrialStatus::Finished,
        };
        records.push(Record::Trial(Trial {
            number,
            case: case.to_string(),
            played_for,
            status,
            ended,
            looked_for,
            ..sample::trial()
        }));
        if status == TrialStatus::SetAside {
            continue;
        }
        let covering = control.map(|position| &run.controls[position as usize - 1]);
        let cases = match covering {
            Some(control) if control.kind == Control::Named => control.covers.clone(),
            _ => vec![case.to_string()],
        };
        records.extend(cases.into_iter().map(|case| {
            Record::Score(TrialScore {
                trial: number,
                case,
                score: match came {
                    Came::Pass => Score::Pass,
                    Came::Fail => Score::Fail,
                    Came::Cut | Came::NotReached => Score::Incomplete,
                },
                ..sample::plain_score("line-absent")
            })
        }));
    }
    records.extend(why.map(|why| {
        Record::End(End {
            why,
            ..sample::end()
        })
    }));
    records
}

pub fn read_run(records: &[Record]) -> Records {
    match read(text(records).as_bytes()) {
        Ok(records) => records,
        Err(why) => unreachable!("{}", why.sentence),
    }
}
