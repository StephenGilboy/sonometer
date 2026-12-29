//! A run that was cut or damaged.

use super::sample::{self, bare, first, text, whole};
use super::terms::assert_plain;
use serde_json::{Value, json};
use sonometer_core::records::*;

fn unreadable(text: &str) -> Unreadable {
    let Err(why) = read(text.as_bytes()) else {
        unreachable!("this was read: {text}")
    };
    assert_plain(&why.sentence);
    let named = format!("Line {}", why.line);
    assert!(why.sentence.starts_with(&named), "in: {}", why.sentence);
    assert!(why.sentence.ends_with(", so the run can't be read."));
    why
}

fn is_damaged(text: &str, line: usize) {
    let sentence = format!("Line {line} of the records is damaged, so the run can't be read.");
    assert_eq!(unreadable(text), Unreadable { line, sentence }, "{text}");
}

/// A run whose lines are these values.
fn lines(values: &[Value]) -> String {
    values.iter().map(|it| format!("{it}\n")).collect()
}

fn values(records: &[Record]) -> Vec<Value> {
    let value = |it| serde_json::to_value(it);
    records.iter().flat_map(value).collect()
}

/// How many records there are, but for the run.
fn count(records: &Records) -> usize {
    records.calls.len()
        + records.trials.len()
        + records.scores.len()
        + records.judge_validations.len()
        + usize::from(records.end.is_some())
}

#[test]
fn a_run_cut_at_any_byte_gives_each_record_before_the_cut() {
    let whole = whole();
    let bytes = text(&whole).into_bytes();
    let start = line(&whole[0]).unwrap().len();
    let mut cuts = [0, 0];
    // The record is whole when only its line break is missing.
    for cut in start - 1..=bytes.len() {
        let read = read(&bytes[..cut]).unwrap();
        let breaks = bytes[..cut].iter().filter(|it| **it == b'\n').count();
        let ends_a_line = bytes[cut - 1] == b'\n';
        let lacks_only_the_break = bytes.get(cut) == Some(&b'\n');
        assert_eq!(
            read.last_was_cut,
            !ends_a_line && !lacks_only_the_break,
            "{cut}"
        );
        let lines = breaks + usize::from(lacks_only_the_break);
        assert_eq!(count(&read), lines - 1, "{cut}");
        cuts[usize::from(read.last_was_cut)] += 1;
    }
    assert_eq!(cuts[0], 2 * whole.len());
    assert!(cuts[1] > 500);
}

#[test]
fn a_cut_inside_a_letter_is_still_a_cut() {
    let bytes = text(&whole()[..3]).into_bytes();
    let letter = bytes.windows(2).position(|it| it == "ü".as_bytes());
    let read = read(&bytes[..letter.unwrap() + 1]).unwrap();
    assert!(read.last_was_cut);
    assert_eq!(count(&read), 1);
}

#[test]
fn a_run_with_no_end_was_cut_off_and_says_so() {
    let whole = whole();
    let ended = read(text(&whole).as_bytes()).unwrap();
    assert_eq!(ended.remarks(), Vec::<&str>::new());

    let cut_off = read(text(&whole[..whole.len() - 1]).as_bytes()).unwrap();
    assert_eq!(cut_off.end, None);
    let no_end = "The records of this run have no end, so it was cut off or is still going.";
    assert_eq!(cut_off.remarks(), [no_end]);

    let mut cut = text(&whole);
    cut.truncate(cut.len() - 5);
    let cut = read(cut.as_bytes()).unwrap();
    let last = "The last record was cut while it was being written, so it is left out.";
    assert_eq!(cut.remarks(), [no_end, last]);
    cut.remarks().into_iter().for_each(assert_plain);
}

#[test]
fn a_run_whose_first_record_was_cut_or_is_missing_is_not_read() {
    let first = text(&whole()[..1]);
    assert_eq!(
        unreadable(&first[..first.len() - 2]).sentence,
        "Line 1, which says what the run is, was cut while it was being written, so the run can't be read."
    );
    assert_eq!(
        unreadable("").sentence,
        "Line 1, which says what the run is, is missing, so the run can't be read."
    );
}

#[test]
fn a_damaged_line_anywhere_makes_the_run_one_that_is_not_read() {
    let whole: Vec<String> = whole().iter().map(|it| line(it).unwrap()).collect();
    for number in 1..=whole.len() {
        let with = |damaged: &str| {
            let mut lines = whole.clone();
            lines[number - 1] = damaged.into();
            is_damaged(&lines.concat(), number);
        };
        let line = &whole[number - 1];
        // Cut, with a line break after it.
        with(&format!("{}\n", &line[..line.len() - 3]));
        with("\n");
        with("null\n");
        with("{}\n");
        with("{\"note\":{}}\n");
        with(&format!("{} {line}", line.trim_end()));
    }
    // With no line break after it, but wrong before it was cut.
    is_damaged(&format!("{}{{\"trial\":7", whole[0]), 2);
    is_damaged(&format!("{}{{\"trial\":}}", whole[0]), 2);
}

/// Every version of a value with one field of one object changed.
fn changed_once(value: &Value, change: &impl Fn(&Value) -> Vec<Value>) -> Vec<Value> {
    let deeper = match value {
        Value::Object(fields) => fields
            .iter()
            .flat_map(|(name, inner)| {
                let put = |inner| {
                    let mut fields = fields.clone();
                    fields.insert(name.clone(), inner);
                    Value::Object(fields)
                };
                // These two hold names that aren't Sonometer's, or may be fewer.
                let is_open = ["parameters", "roles"].contains(&name.as_str());
                let changed = changed_once(inner, change).into_iter();
                changed
                    .skip(if is_open { change(inner).len() } else { 0 })
                    .map(put)
            })
            .collect(),
        Value::Array(items) => (0..items.len())
            .flat_map(|index| {
                let put = move |inner| {
                    let mut items = items.clone();
                    items[index] = inner;
                    Value::Array(items)
                };
                changed_once(&items[index], change).into_iter().map(put)
            })
            .collect(),
        _ => vec![],
    };
    [change(value), deeper].concat()
}

/// Reads each changed copy of each record, and gives how many there were.
fn refuses(change: impl Fn(&Value) -> Vec<Value>) -> usize {
    let mut tried = 0;
    for records in [whole(), bare()] {
        let values = values(&records);
        for index in 0..values.len() {
            for changed in changed_once(&values[index], &change) {
                let mut values = values.clone();
                values[index] = changed;
                is_damaged(&lines(&values), index + 1);
                tried += 1;
            }
        }
    }
    tried
}

#[test]
fn a_field_that_was_left_out_is_damage() {
    let without_one = |value: &Value| {
        let fields = value.as_object().cloned().unwrap_or_default();
        let without = |name: &String| {
            let mut fields = fields.clone();
            fields.remove(name);
            Value::Object(fields)
        };
        // Older runs lack these. `together.rs` says when that is damage.
        let newer = ["made", "usage", "thinking_shown"];
        let needed = fields.keys().filter(|name| !newer.contains(&name.as_str()));
        needed.map(without).collect()
    };
    assert!(refuses(without_one) > 150);
}

#[test]
fn a_call_from_before_live_runs_says_nothing_of_thinking() {
    let all = values(&whole());
    let older = |value: &Value| {
        let mut value = value.clone();
        if let Some(call) = value.get_mut("call").and_then(Value::as_object_mut) {
            assert!(call.remove("usage").is_some() && call.remove("thinking_shown").is_some());
        }
        value
    };
    let older: Vec<Value> = all.iter().map(older).collect();
    let records = read(lines(&older).as_bytes()).unwrap();
    assert!(!records.calls.is_empty());
    for call in records.calls {
        assert_eq!(
            (call.usage, call.thinking_shown),
            (Recorded::NotRecorded, Recorded::NotRecorded)
        );
    }
}

#[test]
fn a_field_that_nobody_knows_is_damage() {
    let with_one_more = |value: &Value| {
        let Value::Object(fields) = value else {
            return vec![];
        };
        let mut fields = fields.clone();
        fields.insert("note".into(), json!(1));
        vec![Value::Object(fields)]
    };
    assert!(refuses(with_one_more) > 50);
}

#[test]
fn an_exception_whose_fields_do_not_fit_is_damage() {
    let with = |exception: Value| {
        let mut run = values(&whole())[0].clone();
        run["run"]["exceptions"] = json!([exception]);
        lines(&[run])
    };
    let exception = |change: &str| {
        json!({
            "eval": "the-chat/planted-text", "check": "enough", "change": change,
            "reason": "Six cases.", "approved_by": "The harbour master",
        })
    };
    assert!(read(with(exception("does_not_apply")).as_bytes()).is_ok());
    is_damaged(&with(exception("threshold")), 1);
    is_damaged(&with(exception("something")), 1);
    let mut width = exception("does_not_apply");
    width["value"] = json!(30.0);
    is_damaged(&with(width.clone()), 1);
    width["threshold"] = json!("fine_width");
    is_damaged(&with(width.clone()), 1);
    width["change"] = json!("threshold");
    assert!(read(with(width).as_bytes()).is_ok());
}

#[test]
fn a_format_that_is_not_known_is_named_whatever_else_the_line_holds() {
    let sentence = "Line 1 says that the records have format 2, which this version of Sonometer doesn't know, so the run can't be read.";
    let mut run = values(&whole())[0].clone();
    run["run"]["format"] = json!(2);
    assert_eq!(unreadable(&lines(&[run])).sentence, sentence);
    let other = json!({ "run": { "format": 2, "colour": "green" } });
    assert_eq!(unreadable(&lines(&[other])).sentence, sentence);

    is_damaged(&lines(&[json!({ "run": { "format": "2" } })]), 1);
    is_damaged(&lines(&[json!({ "run": { "format": 1 } })]), 1);
    is_damaged(&lines(&[json!({ "format": 2 })]), 1);
    // Only the first line says what the format is.
    let first = values(&whole())[0].clone();
    is_damaged(&lines(&[first, json!({ "run": { "format": 2 } })]), 2);
}

#[test]
fn each_record_has_its_place() {
    let whole = whole();
    let mut twice = whole.clone();
    twice.insert(2, whole[0].clone());
    assert_eq!(
        unreadable(&text(&twice)).sentence,
        "Line 3 says a second time what the run is, so the run can't be read."
    );
    assert_eq!(
        unreadable(&text(&whole[1..])).sentence,
        "Line 1 should say what the run is, and holds something else, so the run can't be read."
    );
    let after = [&whole[..], &whole[2..3]].concat();
    assert_eq!(
        unreadable(&text(&after)).sentence,
        "Line 9 comes after the end of the run, so the run can't be read."
    );
    // Also when it was cut.
    let cut = text(&whole) + "{\"tri";
    assert_eq!(unreadable(&cut).line, 9);
    assert_eq!(
        unreadable(&cut).sentence,
        unreadable(&text(&after)).sentence
    );
}

#[test]
fn an_adapters_file_outside_the_repository_is_damage() {
    let with = |path: &str| {
        text(&[first(Run {
            adapter_files: vec!["prompts/a.md".into(), path.into()],
            ..sample::run()
        })])
    };
    assert!(read(with("prompts/b.md").as_bytes()).is_ok());
    for path in ["/etc/hosts", "../a", "a/../../b", "C:\\a", ""] {
        is_damaged(&with(path), 1);
    }
}

#[test]
fn a_time_has_one_form() {
    let started = |at: &str| {
        text(&[first(Run {
            started: at.into(),
            ..sample::run()
        })])
    };
    let ended = |at: &str| {
        let end = End {
            at: at.into(),
            why: Why::Done,
        };
        text(&[first(sample::run()), Record::End(end)])
    };
    for at in ["2028-02-29T00:00:00Z", "2026-12-31T23:59:59Z"] {
        assert!(read(started(at).as_bytes()).is_ok(), "{at}");
        assert!(read(ended(at).as_bytes()).is_ok(), "{at}");
    }
    for at in [
        "",
        "2026-12-28",
        "2026-12-28 19:02:00Z",
        "2026-12-28T19:02:00",
        "2026-12-28T19:02:00.5Z",
        "2026-12-28T19:02Z",
        "2026-12-28T19:02:00:00Z",
        "2026-12-28T19:02:00+01:00",
        "2026-02-29T19:02:00Z",
        "2026-12-28T24:02:00Z",
        "2026-12-28T19:60:00Z",
        "2026-12-28T19:02:60Z",
        "2026-12-28T+9:02:00Z",
        "2026-12-28T9:02:00Z",
        "2026-12-2ß",
    ] {
        is_damaged(&started(at), 1);
        is_damaged(&ended(at), 2);
    }
}
