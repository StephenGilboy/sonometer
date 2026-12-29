//! Writes one record, and reads a whole run back.

use super::{Call, End, FORMAT, JudgeValidation, Record, Run, Trial, TrialScore};
use crate::fields::Kind;
use serde::ser::Error;
use serde_json::Value;

/// A run as it was read. Each list is in the order that it was recorded in.
#[derive(Clone, Debug, PartialEq)]
pub struct Records {
    pub run: Run,
    pub calls: Vec<Call>,
    pub trials: Vec<Trial>,
    pub scores: Vec<TrialScore>,
    pub judge_validations: Vec<JudgeValidation>,
    /// Nothing when the run was cut off.
    pub end: Option<End>,
    /// Whether a last record was cut while it was written. It isn't here.
    pub last_was_cut: bool,
}

/// Why a run can't be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreadable {
    /// The line that is the reason, from 1.
    pub line: usize,
    pub sentence: String,
}

/// A record as it is written, with a line break after it. A number that isn't
/// finite is an error, because JSON has none and the run could not be read.
pub fn line(record: &Record) -> serde_json::Result<String> {
    if matches!(record, Record::Run(run) if !run.amounts().all(f64::is_finite)) {
        return Err(Error::custom("an amount of the run is not a finite number"));
    }
    Ok(serde_json::to_string(record)? + "\n")
}

/// Reads a run from the bytes of its records. They are no text when the last
/// one was cut inside a letter.
pub fn read(bytes: &[u8]) -> Result<Records, Unreadable> {
    let mut lines: Vec<&[u8]> = bytes.split(|byte| *byte == b'\n').collect();
    // What stands after the last line break was not finished.
    let unfinished = lines.pop().filter(|rest| !rest.is_empty());
    let whole = lines.len();
    let mut records = None;
    let mut last_was_cut = false;
    for (number, line) in (1..).zip(lines.into_iter().chain(unfinished)) {
        match serde_json::from_slice(line) {
            Ok(record) => records = Some(add(records, record, number)?),
            // One that lacks only its line break was read above.
            Err(error) if number > whole && error.is_eof() => {
                refuse_after_the_end(records.as_ref(), number)?;
                last_was_cut = true;
            }
            Err(_) => return Err(damaged(number, line)),
        }
    }
    let records = records.ok_or_else(|| {
        let what = if last_was_cut {
            "was cut while it was being written"
        } else {
            "is missing"
        };
        unreadable(1, format!("Line 1, which says what the run is, {what}"))
    })?;
    Ok(Records {
        last_was_cut,
        ..records
    })
}

impl Records {
    /// What a reader has to know about how whole the records are.
    pub fn remarks(&self) -> Vec<&'static str> {
        let cut_off = "The records of this run have no end, so it was cut off or is still going.";
        let cut = "The last record was cut while it was being written, so it is left out.";
        [
            self.end.is_none().then_some(cut_off),
            self.last_was_cut.then_some(cut),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

/// The records so far with one more, which has to have its place there.
pub(crate) fn add(
    records: Option<Records>,
    record: Record,
    line: usize,
) -> Result<Records, Unreadable> {
    refuse_after_the_end(records.as_ref(), line)?;
    let Some(mut records) = records else {
        return match record {
            Record::Run(run) if is_sound(&run) => Ok(Records {
                run: *run,
                calls: Vec::new(),
                trials: Vec::new(),
                scores: Vec::new(),
                judge_validations: Vec::new(),
                end: None,
                last_was_cut: false,
            }),
            Record::Run(run) => Err(damaged_run(&run, line)),
            _ => Err(unreadable(
                line,
                format!("Line {line} should say what the run is, and holds something else"),
            )),
        };
    };
    match record {
        Record::Run(_) => {
            let sentence = format!("Line {line} says a second time what the run is");
            return Err(unreadable(line, sentence));
        }
        Record::End(end) if !is_moment(&end.at) => return Err(unreadable(line, damage(line))),
        Record::Call(call) if records.takes_call(&call) => records.calls.push(call),
        Record::Trial(trial) if records.takes_trial(&trial) => records.trials.push(trial),
        Record::Score(score) if records.takes_score(&score) => records.scores.push(score),
        Record::JudgeValidation(it) if records.takes_judge_validation(&it) => {
            records.judge_validations.push(it);
        }
        Record::End(end) if records.has_no_open_trial() && records.has_every_score() => {
            records.end = Some(end);
        }
        _ => {
            let sentence = format!("Line {line} of the records doesn't fit the lines before it");
            return Err(unreadable(line, sentence));
        }
    }
    Ok(records)
}

fn refuse_after_the_end(records: Option<&Records>, line: usize) -> Result<(), Unreadable> {
    if records.is_some_and(|records| records.end.is_some()) {
        let sentence = format!("Line {line} comes after the end of the run");
        return Err(unreadable(line, sentence));
    }
    Ok(())
}

/// Whether the values of a run are ones that it can have.
fn is_sound(run: &Run) -> bool {
    // Somebody goes and reads each of these files.
    let is_inside = |path: &String| Kind::Path.fault(&Value::from(path.as_str())).is_none();
    run.format == FORMAT
        && is_moment(&run.started)
        && run.adapter_files.iter().all(is_inside)
        && run.is_consistent()
}

fn damaged_run(run: &Run, line: usize) -> Unreadable {
    match run.format {
        FORMAT => unreadable(line, damage(line)),
        format => unknown_format(line, &format.into()),
    }
}

/// A line that can't be read as a record. Another format may have other
/// fields, so that is looked for first.
fn damaged(number: usize, line: &[u8]) -> Unreadable {
    let line: Value = serde_json::from_slice(line).unwrap_or_default();
    match &line["run"]["format"] {
        format if number == 1 && format.is_number() && *format != FORMAT => {
            unknown_format(number, format)
        }
        _ => unreadable(number, damage(number)),
    }
}

fn unknown_format(line: usize, format: &Value) -> Unreadable {
    let sentence = format!(
        "Line {line} says that the records have format {format}, which this version of Sonometer doesn't know"
    );
    unreadable(line, sentence)
}

fn damage(line: usize) -> String {
    format!("Line {line} of the records is damaged")
}

fn unreadable(line: usize, why: String) -> Unreadable {
    Unreadable {
        line,
        sentence: format!("{why}, so the run can't be read."),
    }
}

/// Whether a text is a real time in the one form that records have, such as
/// `2026-12-28T19:02:00Z`. Two of them can be compared as texts.
fn is_moment(text: &str) -> bool {
    let Some((date, time)) = text.split_at_checked("2026-12-28".len()) else {
        return false;
    };
    let is_below = |part: &str, limit: u32| {
        let is_written_right = part.len() == 2 && part.bytes().all(|it| it.is_ascii_digit());
        is_written_right && part.parse().is_ok_and(|number: u32| number < limit)
    };
    let time = time.strip_prefix('T').and_then(|it| it.strip_suffix('Z'));
    let parts: Vec<&str> = time.into_iter().flat_map(|it| it.split(':')).collect();
    Kind::Date.fault(&Value::from(date)).is_none()
        && matches!(parts[..], [hour, minute, second]
            if is_below(hour, 24) && is_below(minute, 60) && is_below(second, 60))
}
