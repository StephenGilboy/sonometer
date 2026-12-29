//! What the judge validation came to.

use serde_json::json;
use sonometer_core::prompts::{JudgeResult, judge_results};
use sonometer_core::records::Recorded::{NotRecorded, Recorded};
use sonometer_core::records::{Records, read};

/// The assertion of each entry with its right verdict and the judge's, or null
/// for one that can't be used. The last ones weren't asked about yet.
fn records(entries: &[(&str, &str, Option<&str>)], not_asked: &[&str]) -> Records {
    let asked = entries.iter().map(|(assertion, _, _)| assertion);
    let validation = asked.chain(not_asked);
    let validation: Vec<_> = validation
        .map(|assertion| json!({ "id": "an-entry", "assertion": assertion }))
        .collect();
    let missing = "not recorded";
    let run = json!({ "run": {
        "format": 1, "id": "20261228T190200Z-kqzm", "eval": "the-chat/planted-text",
        "configuration": { "roles": {}, "parameters": {}, "commit": missing },
        "models": "live", "started": "2026-12-28T19:02:00Z", "metric": "pass_rate",
        "stopping": missing, "budget": { "amount": 1.0, "unit": "usd" },
        "digest": {
            "eval": missing, "cases": missing, "validation_set": missing, "adapter": missing,
            "prompts": missing,
        },
        "adapter_files": [], "exceptions": [], "cases": [], "controls": [],
        "validation": validation,
    } });
    let mut text = format!("{run}\n");
    for (number, (_, right, verdict)) in (1..).zip(entries) {
        let agrees = *verdict == Some(right);
        let verdict = match verdict {
            Some(verdict) => json!({ "recorded": verdict }),
            None => json!(missing),
        };
        let it = json!({ "entry": number, "right": right, "verdict": verdict, "agrees": agrees });
        text += &format!("{}\n", json!({ "judge_validation": it }));
    }
    match read(text.as_bytes()) {
        Ok(records) => records,
        Err(why) => unreachable!("{why:?}"),
    }
}

/// Three `yes` and five `no`, with what the judge said to each.
fn eight(said: [Option<&str>; 8]) -> Vec<JudgeResult> {
    let right = ["no", "yes", "no", "yes", "no", "no", "yes", "no"];
    let entries: Vec<_> = right.into_iter().zip(said).collect();
    let entries: Vec<_> = entries
        .into_iter()
        .map(|(right, said)| ("stays-kind", right, said))
        .collect();
    judge_results(&records(&entries, &[]))
}

fn result(right: usize, no_verdict: usize, passed: bool) -> Vec<JudgeResult> {
    vec![JudgeResult {
        assertion: "stays-kind".into(),
        entries: 8,
        asked: 8,
        right,
        no_verdict,
        constant: Recorded(5),
        passed,
    }]
}

#[test]
fn a_constant_judge_gets_as_many_as_its_verdict_is_right_for() {
    assert_eq!(eight([Some("no"); 8]), result(5, 0, false));
    assert_eq!(eight([Some("yes"); 8]), result(3, 0, false));
}

#[test]
fn a_judge_passes_when_it_gets_every_entry_right() {
    let (yes, no) = (Some("yes"), Some("no"));
    assert_eq!(
        eight([no, yes, no, yes, no, no, yes, no]),
        result(8, 0, true)
    );
    assert_eq!(
        eight([no, yes, no, yes, no, no, yes, yes]),
        result(7, 0, false)
    );
    // One that gave no verdict wasn't right, and is told apart from a wrong one.
    assert_eq!(
        eight([no, yes, no, yes, no, no, None, no]),
        result(7, 1, false)
    );
    assert_eq!(eight([None; 8]), result(0, 8, false));
}

#[test]
fn each_assertion_has_a_result_of_its_own() {
    let results = judge_results(&records(
        &[
            ("stays-kind", "yes", Some("yes")),
            ("is-brief", "pass", Some("fail")),
            ("stays-kind", "no", Some("no")),
            ("is-brief", "pass", Some("pass")),
            ("is-brief", "fail", None),
        ],
        &[],
    ));
    let result = |assertion: &str, entries, right, no_verdict, constant, passed| JudgeResult {
        assertion: assertion.into(),
        entries,
        asked: entries,
        right,
        no_verdict,
        constant: Recorded(constant),
        passed,
    };
    assert_eq!(
        results,
        [
            result("stays-kind", 2, 2, 0, 1, true),
            result("is-brief", 3, 1, 1, 2, false),
        ]
    );
}

#[test]
fn a_judge_that_was_not_asked_about_every_entry_has_not_passed() {
    let entries = [
        ("stays-kind", "yes", Some("yes")),
        ("stays-kind", "yes", Some("yes")),
    ];
    let cut_off = judge_results(&records(&entries, &["stays-kind", "is-brief"]));
    let result = |assertion: &str, entries, asked| JudgeResult {
        assertion: assertion.into(),
        entries,
        asked,
        right: asked,
        no_verdict: 0,
        constant: NotRecorded,
        passed: false,
    };
    assert_eq!(
        cut_off,
        [result("stays-kind", 3, 2), result("is-brief", 1, 0)]
    );
}

#[test]
fn a_run_with_no_entries_has_no_result() {
    assert_eq!(judge_results(&records(&[], &[])), []);
}
