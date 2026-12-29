//! What the eight checks say after an invented run. Every answer comes through
//! here, so that each sentence takes the terms test.

use super::invented::*;
use super::terms::assert_plain;
use sonometer_core::checks_after;
use sonometer_core::finding::{Check, Finding, State};
use sonometer_core::records::*;
use sonometer_core::repository::{Change, Exception, Threshold};

/// The checks in their order, with the field of each.
const ALL: [(Check, Option<&str>); 8] = [
    (Check::SawIt, Some("planted_text")),
    (Check::HappensAnyway, Some("control")),
    (Check::ScorerKnown, Some("assertions")),
    (Check::ScorerTested, Some("assertions")),
    (Check::PickedFairly, Some("stopping_rule")),
    (Check::Independent, Some("trials_per_case")),
    (Check::Finished, None),
    (Check::Enough, Some("cases")),
];

/// The checks of a run with these exceptions, which take none away but by
/// saying so.
pub fn checks_with(records: &Records, exceptions: &[Exception]) -> Vec<Finding> {
    let findings = checks_after(records, &of(records), exceptions);
    for finding in &findings {
        assert_eq!(finding.eval.as_deref(), Some("the-chat/planted-text"));
        assert_eq!(finding.file, ".sonometer/projects/the-chat.toml");
        let field = finding.field.as_deref();
        let field = field.and_then(|it| it.strip_prefix("eval.planted-text."));
        assert!(ALL.contains(&(finding.check, field)), "{finding:?}");
        if finding.state == State::Fine {
            assert_eq!(finding.needs, None);
        }
        for sentence in [Some(&finding.sentence), finding.needs.as_ref()] {
            let sentence = sentence.map_or("None.", String::as_str);
            assert!(sentence.ends_with('.'), "not a sentence: {sentence:?}");
            assert!(!sentence.contains("  "), "{sentence}");
            assert_plain(sentence);
            // What the trials look for.
            assert!(!sentence.contains("lighthouse"), "{sentence}");
        }
    }
    findings
}

/// What one check says, once each check is seen to be there in its place.
pub fn said(records: &Records, check: Check) -> Finding {
    let findings = checks_with(records, &[]);
    let checks = findings.iter().map(|it| it.check);
    assert!(checks.eq(ALL.map(|(check, _)| check)));
    match findings.into_iter().find(|it| it.check == check) {
        Some(finding) => finding,
        None => unreachable!("every check was seen to be there"),
    }
}

/// The check has this state, and its sentence holds each of these.
pub fn assert_says(records: &Records, check: Check, state: State, parts: &[&str]) {
    let finding = said(records, check);
    assert_eq!(finding.state, state, "{}", finding.sentence);
    for part in parts {
        let sentence = &finding.sentence;
        assert!(sentence.contains(part), "no {part:?} in: {sentence}");
    }
}

/// The records after a change, as they are read back from new lines.
pub fn changed(mut records: Records, change: impl FnOnce(&mut Records)) -> Records {
    change(&mut records);
    let mut lines = vec![Record::Run(Box::new(records.run.clone()))];
    let validations = records.judge_validations.iter().cloned();
    lines.extend(validations.map(Record::JudgeValidation));
    for trial in &records.trials {
        lines.push(Record::Trial(trial.clone()));
        let scores = records.scores.iter().filter(|it| it.trial == trial.number);
        lines.extend(scores.cloned().map(Record::Score));
    }
    lines.extend(records.end.clone().map(Record::End));
    let text: String = lines.iter().flat_map(line).collect();
    match read(text.as_bytes()) {
        Ok(read) => {
            assert_eq!(read, records);
            read
        }
        Err(why) => unreachable!("{}", why.sentence),
    }
}

pub fn exception(check: Check, change: Change) -> Exception {
    Exception {
        eval: "the-chat/planted-text".into(),
        check,
        change,
        reason: "It is a trial of the harbour.".into(),
        approved_by: "Ada".into(),
    }
}

pub fn width(value: f64) -> Exception {
    let threshold = Threshold::FineWidth;
    exception(Check::Enough, Change::Threshold { threshold, value })
}
