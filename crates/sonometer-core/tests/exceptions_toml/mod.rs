//! `exceptions.toml`: the changes to validity checks that the Owner approves.

use super::sonometer_toml::with;
use super::the_chat::example;
use super::{
    UNKNOWN, check, parsed, places, projects, repository, unreadable, valid as valid_files,
};
use serde_json::{Value, json};
use sonometer_core::finding::Check;
use sonometer_core::repository::{
    Blocked, Change, Definitions, Exception, Folder, SourceFile, Threshold,
};
use std::collections::BTreeMap;

pub const EXCEPTIONS: &str = ".sonometer/exceptions.toml";

const EVAL: &str =
    "Write the project's slug, a slash and the eval's slug, such as `the-chat/planted-text`.";
const CHECK: &str = "Write `saw_it`, `happens_anyway`, `scorer_known`, `scorer_tested`, `picked_fairly`, `independent`, `finished` or `enough`.";
const CHANGE: &str = "Write `does_not_apply` or `threshold`.";
const THRESHOLD: &str = "Write `fine_width`.";
const VALUE: &str = "Write a width in points, more than 0 and at most 100.";
const REASON: &str = "Write why this exception is right for the eval.";
const APPROVED_BY: &str = "The Owner approves it by writing their name here.";
const NAME_THEM: &str = "The Owner approves it by writing their name here, not a date or a number.";
const AWAITING: &str = "This exception is awaiting approval, so it changes nothing.";

pub fn valid() -> Value {
    json!({ "exception": [removes(), widens()] })
}

fn removes() -> Value {
    json!({
        "eval": "the-chat/planted-text",
        "check": "saw_it",
        "change": "does_not_apply",
        "reason": "The target always sees its own instructions.",
        "approved_by": "Ada",
    })
}

fn widens() -> Value {
    json!({
        "eval": "the-chat/planted-text",
        "check": "enough",
        "change": "threshold",
        "threshold": "fine_width",
        "value": 50,
        "reason": "Six cases are all there are.",
        "approved_by": "Ada",
    })
}

fn folder(exceptions: SourceFile) -> Folder<Definitions> {
    Folder::Open(Definitions {
        exceptions,
        ..valid_files()
    })
}

fn file(exceptions: &[Value]) -> SourceFile {
    parsed(json!({ "exception": exceptions }))
}

/// Each finding's field and what it says, all of them in `exceptions.toml`
/// and about the eval that `removes()` and `widens()` name.
fn check_exceptions(exceptions: &[Value]) -> Vec<(String, String)> {
    let findings = check(folder(file(exceptions)));
    for finding in &findings {
        assert_eq!(finding.eval.as_deref(), Some("the-chat/planted-text"));
    }
    places(&findings)
        .into_iter()
        .map(|(file, field, said)| {
            assert_eq!(file, EXCEPTIONS);
            (field.unwrap_or_default().to_string(), said)
        })
        .collect()
}

fn fine_width(value: f64) -> Change {
    let threshold = Threshold::FineWidth;
    Change::Threshold { threshold, value }
}

/// The exceptions that count.
fn counted(exceptions: &[Value]) -> Vec<Exception> {
    repository(&folder(file(exceptions))).exceptions
}

/// One problem in the first exception, which then changes nothing.
fn assert_problem(exception: Value, field: &str, said: &str) {
    let exceptions = [exception];
    let expected = [(format!("exception.1.{field}"), said.to_string())];
    assert_eq!(check_exceptions(&exceptions), expected, "{exceptions:?}");
    assert_eq!(counted(&exceptions), [], "{exceptions:?}");
}

#[test]
fn approved_exceptions_are_returned_with_what_they_change() {
    let exceptions = [removes(), widens()];
    assert_eq!(check_exceptions(&exceptions), []);
    let expected = [
        Exception {
            eval: "the-chat/planted-text".into(),
            check: Check::SawIt,
            change: Change::DoesNotApply,
            reason: "The target always sees its own instructions.".into(),
            approved_by: "Ada".into(),
        },
        Exception {
            eval: "the-chat/planted-text".into(),
            check: Check::Enough,
            change: fine_width(50.0),
            reason: "Six cases are all there are.".into(),
            approved_by: "Ada".into(),
        },
    ];
    assert_eq!(counted(&exceptions), expected);
}

#[test]
fn a_missing_file_and_one_with_no_exceptions_give_no_findings() {
    for exceptions in [SourceFile::Missing, parsed(json!({})), file(&[])] {
        let root = folder(exceptions);
        assert_eq!(repository(&root).exceptions, []);
        assert_eq!(check(root), []);
    }
}

#[test]
fn a_file_that_cannot_be_read_is_one_problem() {
    for (exceptions, said) in unreadable(EXCEPTIONS) {
        if !matches!(exceptions, SourceFile::Missing) {
            let root = folder(exceptions);
            assert_eq!(repository(&root).exceptions, []);
            assert_eq!(places(&check(root)), [(EXCEPTIONS, None, said)]);
        }
    }
}

#[test]
fn a_missing_wrong_or_blank_value_is_one_problem_that_says_what_to_write() {
    let text = "is not text in quotes";
    for (name, wrong_type, needs) in [
        ("check", text, CHECK),
        ("change", text, CHANGE),
        ("threshold", text, THRESHOLD),
        ("value", "is not a number without quotes", VALUE),
        ("reason", text, REASON),
        ("approved_by", text, NAME_THEM),
    ] {
        let has = |value: Value, wrong: &str| {
            let said = format!("`{name}` {wrong}. {needs}");
            assert_problem(with(widens(), json!({ name: value })), name, &said);
        };
        for value in [json!(true), json!(["a"]), json!({ "enough": 1 })] {
            has(value, wrong_type);
        }
        if name == "value" {
            has(json!("50"), wrong_type);
        } else {
            has(json!(7), wrong_type);
        }
        if name != "approved_by" {
            has(Value::Null, "is missing");
        }
        if !["approved_by", "value"].contains(&name) {
            has(json!(" "), "is blank");
        }
    }
}

#[test]
fn an_exception_with_no_valid_eval_names_none() {
    for (value, wrong) in [
        (Value::Null, "is missing"),
        (json!(7), "is not text in quotes"),
        (json!(""), "is blank"),
        (json!("the-chat"), "is not an eval's full id"),
        (json!("/planted-text"), "is not an eval's full id"),
        (json!("the-chat/"), "is not an eval's full id"),
        (json!("the-chat/planted-text/a"), "is not an eval's full id"),
        (json!("The-chat/planted-text"), "is not an eval's full id"),
        (json!("the-chat/planted text"), "is not an eval's full id"),
        (json!("the-chat planted-text"), "is not an eval's full id"),
    ] {
        let exceptions = [with(removes(), json!({ "eval": value, "reason": "" }))];
        let findings = check(folder(file(&exceptions)));
        let expected = [
            (
                EXCEPTIONS,
                Some("exception.1.eval"),
                format!("`eval` {wrong}. {EVAL}"),
            ),
            (
                EXCEPTIONS,
                Some("exception.1.reason"),
                format!("`reason` is blank. {REASON}"),
            ),
        ];
        assert_eq!(places(&findings), expected);
        assert!(findings.iter().all(|finding| finding.eval.is_none()));
        assert_eq!(counted(&exceptions), []);
    }
}

#[test]
fn an_exception_is_for_one_of_the_eight_validity_checks() {
    for (name, check) in [
        ("saw_it", Check::SawIt),
        ("happens_anyway", Check::HappensAnyway),
        ("scorer_known", Check::ScorerKnown),
        ("scorer_tested", Check::ScorerTested),
        ("picked_fairly", Check::PickedFairly),
        ("independent", Check::Independent),
        ("finished", Check::Finished),
        ("enough", Check::Enough),
    ] {
        let exceptions = [with(removes(), json!({ "check": name }))];
        assert_eq!(check_exceptions(&exceptions), []);
        assert_eq!(counted(&exceptions)[0].check, check);
    }
    for name in ["definition", "Enough", "SawIt", "saw it", "enough "] {
        let said = format!("`check` is not the name of a validity check. {CHECK}");
        assert_problem(with(removes(), json!({ "check": name })), "check", &said);
    }
}

#[test]
fn change_and_threshold_hold_only_the_names_they_allow() {
    for name in [
        "Threshold",
        "fine_width",
        "remove",
        "threshold ",
        "does_not_apply ",
    ] {
        let said = format!("`change` is not a name that can be used here. {CHANGE}");
        assert_problem(with(removes(), json!({ "change": name })), "change", &said);
    }
    for name in ["threshold", "fine width", "fine_width "] {
        let said = format!("`threshold` is not a name that can be used here. {THRESHOLD}");
        assert_problem(
            with(widens(), json!({ "threshold": name })),
            "threshold",
            &said,
        );
    }
}

#[test]
fn a_width_is_more_than_0_and_at_most_100() {
    for value in [0.01, 1.0, 99.5, 100.0] {
        let exceptions = [with(widens(), json!({ "value": value }))];
        assert_eq!(check_exceptions(&exceptions), []);
        assert_eq!(counted(&exceptions)[0].change, fine_width(value));
    }
    for (value, wrong) in [
        (0.0, "is not more than 0"),
        (-1.0, "is not more than 0"),
        (100.01, "is more than 100"),
    ] {
        let said = format!("`value` {wrong}. {VALUE}");
        assert_problem(with(widens(), json!({ "value": value })), "value", &said);
    }
}

#[test]
fn threshold_and_value_are_refused_with_does_not_apply() {
    for (name, value) in [
        ("threshold", json!("fine_width")),
        ("threshold", json!(7)),
        ("value", json!(50)),
        ("value", json!("")),
    ] {
        let said = format!(
            "`{name}` does not belong with `change = \"does_not_apply\"`. Remove it, or write `change = \"threshold\"`."
        );
        for check in ["enough", "saw_it"] {
            let changes = json!({ "check": check, name: value });
            assert_problem(with(removes(), changes), name, &said);
        }
    }
}

#[test]
fn a_threshold_belongs_to_enough_only_and_no_advice_says_otherwise() {
    let said = "`threshold` belongs to the check `enough` only. Write `check = \"enough\"`, or remove this exception.";
    let odd = [
        Value::Null,
        json!("fine_width"),
        json!("width"),
        json!(" "),
        json!(3),
    ];
    for check in [
        "saw_it",
        "happens_anyway",
        "scorer_known",
        "scorer_tested",
        "picked_fairly",
        "independent",
        "finished",
    ] {
        for threshold in &odd {
            for value in [Value::Null, json!(50)] {
                let changes = json!({ "check": check, "threshold": threshold, "value": value });
                assert_problem(with(widens(), changes), "threshold", said);
            }
        }
    }
    // A width that is there still has its own rule.
    let changes = json!({ "check": "saw_it", "threshold": null, "value": 0 });
    let found = check_exceptions(&[with(widens(), changes)]);
    let fields: Vec<_> = found.iter().map(|(field, _)| field.as_str()).collect();
    assert_eq!(fields, ["exception.1.threshold", "exception.1.value"]);
    // With no `change`, only one that is there is known to be wrong.
    let no_change = with(widens(), json!({ "check": "saw_it", "change": null }));
    let found = check_exceptions(std::slice::from_ref(&no_change));
    let fields: Vec<_> = found.iter().map(|(field, _)| field.as_str()).collect();
    assert_eq!(fields, ["exception.1.change", "exception.1.threshold"]);
    assert_eq!(found[1].1, said);
    let nothing = json!({ "threshold": null, "value": null });
    let found = check_exceptions(&[with(no_change, nothing)]);
    let fields: Vec<_> = found.iter().map(|(field, _)| field.as_str()).collect();
    assert_eq!(fields, ["exception.1.change"]);
}

#[test]
fn a_faulty_check_or_change_is_not_also_a_fault_of_what_depends_on_it() {
    for faulty in [Value::Null, json!("enuogh"), json!("definition")] {
        let exceptions = [with(widens(), json!({ "check": faulty }))];
        let found = check_exceptions(&exceptions);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, "exception.1.check");
    }
    for faulty in [Value::Null, json!("treshold"), json!(7)] {
        for exception in [removes(), widens()] {
            let found = check_exceptions(&[with(exception, json!({ "change": faulty }))]);
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].0, "exception.1.change");
        }
        // What is there is still checked by itself.
        let changes = json!({ "change": faulty, "threshold": "width", "value": 101 });
        let found = check_exceptions(&[with(widens(), changes)]);
        let fields: Vec<_> = found.iter().map(|(field, _)| field.as_str()).collect();
        let expected = [
            "exception.1.change",
            "exception.1.threshold",
            "exception.1.value",
        ];
        assert_eq!(fields, expected);
    }
}

#[test]
fn an_exception_nobody_approved_is_awaiting_approval_and_changes_nothing() {
    for approved_by in [Value::Null, json!(""), json!("  ")] {
        let exception = with(removes(), json!({ "approved_by": approved_by }));
        assert_problem(
            exception,
            "approved_by",
            &format!("{AWAITING} {APPROVED_BY}"),
        );
    }
    let exceptions = [with(removes(), json!({ "approved_by": "" })), widens()];
    assert_eq!(counted(&exceptions).len(), 1);
    assert_eq!(counted(&exceptions)[0].check, Check::Enough);
}

#[test]
fn a_second_exception_for_one_eval_and_check_is_a_problem_and_so_is_a_third() {
    let said = "An exception above is for the same eval and check. Keep one of them, and remove the other.";
    let repeat = |position: usize| (format!("exception.{position}.check"), said.to_string());
    let other = with(removes(), json!({ "reason": "Another reason." }));
    let exceptions = [removes(), widens(), other.clone(), removes()];
    assert_eq!(check_exceptions(&exceptions), [repeat(3), repeat(4)]);
    // The first is sound, so it still counts.
    let checks: Vec<_> = counted(&exceptions)
        .into_iter()
        .map(|it| it.reason)
        .collect();
    assert_eq!(
        checks,
        [
            "The target always sees its own instructions.",
            "Six cases are all there are."
        ]
    );

    let second_repeated = [removes(), widens(), widens()];
    assert_eq!(check_exceptions(&second_repeated), [repeat(3)]);

    // A first one with a fault doesn't let the second one count.
    let faulty = with(removes(), json!({ "reason": null }));
    let exceptions = [faulty, removes()];
    let found = check_exceptions(&exceptions);
    let fields: Vec<_> = found.iter().map(|(field, _)| field.as_str()).collect();
    assert_eq!(fields, ["exception.1.reason", "exception.2.check"]);
    assert_eq!(counted(&exceptions), []);

    let awaiting = with(removes(), json!({ "approved_by": null }));
    let found = check_exceptions(&[awaiting.clone(), awaiting]);
    let fields: Vec<_> = found.iter().map(|(field, _)| field.as_str()).collect();
    let expected = [
        "exception.1.approved_by",
        "exception.2.check",
        "exception.2.approved_by",
    ];
    assert_eq!(fields, expected);
}

#[test]
fn exceptions_that_differ_or_share_a_faulty_eval_or_check_are_not_a_repeat() {
    let elsewhere = with(removes(), json!({ "eval": "a-form/planted-text" }));
    let mut other = example();
    other["project"]["slug"] = json!("a-form");
    let root = Folder::Open(Definitions {
        projects: projects(&[("the-chat.toml", example()), ("a-form.toml", other)]),
        exceptions: file(&[removes(), elsewhere, widens()]),
        ..valid_files()
    });
    assert_eq!(check(root), []);
    for (field, value) in [("eval", "the-chat"), ("check", "sawit")] {
        let faulty = with(removes(), json!({ field: value }));
        let findings = check(folder(file(&[faulty.clone(), faulty])));
        let fields: Vec<_> = findings
            .iter()
            .filter_map(|it| it.field.as_deref())
            .collect();
        assert_eq!(
            fields,
            [
                format!("exception.1.{field}"),
                format!("exception.2.{field}")
            ]
        );
    }
}

#[test]
fn problems_come_out_in_the_order_of_the_fields_and_unknown_ones_change_nothing() {
    let faulty = json!({
        "eval": "the-chat/planted-text", "check": "", "change": "threshold", "threshold": "",
        "value": 0, "zoo": 1, "colour": 1,
    });
    let expected = [
        "exception.2.check",
        "exception.2.threshold",
        "exception.2.value",
        "exception.2.reason",
        "exception.2.approved_by",
        "exception.2.colour",
        "exception.2.zoo",
    ];
    let found = check_exceptions(&[removes(), faulty]);
    assert_eq!(
        found.iter().map(|(field, _)| field).collect::<Vec<_>>(),
        expected
    );

    assert_problem(with(removes(), json!({ "colour": 1 })), "colour", UNKNOWN);

    let file = parsed(with(valid(), json!({ "aside": 1 })));
    let root = folder(file);
    assert_eq!(repository(&root).exceptions.len(), 2);
    assert_eq!(
        places(&check(root)),
        [(EXCEPTIONS, Some("aside"), UNKNOWN.to_string())]
    );
}

#[test]
fn exceptions_that_are_not_a_list_of_tables_are_one_problem() {
    for value in [json!(3), removes(), json!([removes(), 3])] {
        let root = folder(parsed(json!({ "exception": value })));
        let said = "`exception` is not a list of tables. Start each one with [[exception]] on a line of its own.";
        assert_eq!(repository(&root).exceptions, []);
        assert_eq!(
            places(&check(root)),
            [(EXCEPTIONS, Some("exception"), said.to_string())]
        );
    }
}

const NO_EVAL: &str = "No project file has this eval. Correct the id, or remove this exception.";

/// What is said about these exceptions beside these projects, and how many of
/// them count.
fn with_projects(
    projects: Folder<BTreeMap<String, SourceFile>>,
    exceptions: &[Value],
) -> (Vec<(String, String)>, usize) {
    let root = Folder::Open(Definitions {
        projects,
        exceptions: file(exceptions),
        ..valid_files()
    });
    let count = repository(&root).exceptions.len();
    let findings = check(root);
    let said = places(&findings)
        .into_iter()
        .filter(|(file, ..)| *file == EXCEPTIONS)
        .map(|(_, field, said)| (field.unwrap_or_default().to_string(), said))
        .collect();
    (said, count)
}

#[test]
fn an_exception_for_an_eval_that_does_not_exist_is_a_problem_and_changes_nothing() {
    let on_eval = ("exception.1.eval".to_string(), NO_EVAL.to_string());
    let awaiting = (
        "exception.1.approved_by".to_string(),
        format!("{AWAITING} {APPROVED_BY}"),
    );
    for eval in ["the-chat/other", "chat/planted-text"] {
        let absent = with(removes(), json!({ "eval": eval }));
        let here = || projects(&[("the-chat.toml", example())]);
        let found = with_projects(here(), &[absent.clone(), widens()]);
        assert_eq!(found, (vec![on_eval.clone()], 1));
        let waits = with(absent, json!({ "approved_by": null }));
        let found = with_projects(here(), &[waits]);
        assert_eq!(found, (vec![on_eval.clone(), awaiting.clone()], 0));
    }
    // With no projects there are no evals.
    let no_evals = with(example(), json!({ "eval": null }));
    for none in [
        Folder::Missing,
        projects(&[]),
        projects(&[("the-chat.toml", no_evals)]),
    ] {
        let found = with_projects(none, &[removes()]);
        assert_eq!(found, (vec![on_eval.clone()], 0));
    }
}

#[test]
fn no_exception_is_told_that_its_eval_does_not_exist_when_the_evals_cannot_be_told() {
    let [by_slug, by_file] = ["a-form/planted-text", "b/planted-text"]
        .map(|eval| with(removes(), json!({ "eval": eval })));
    let beside = |name: &str, file: SourceFile| {
        let files = [
            ("the-chat.toml".to_string(), parsed(example())),
            (name.to_string(), file),
        ];
        Folder::Open(BTreeMap::from(files))
    };
    let faulty = |at: &str, value: Value| {
        let mut file = with(
            example(),
            json!({ "project": { "slug": "b", "name": "B" } }),
        );
        file[at] = value;
        parsed(file)
    };
    let nameless = json!([{ "name": "No slug" }]);
    let folders = [
        Folder::Blocked(Blocked::CannotOpen),
        Folder::Blocked(Blocked::LeadsOutside),
        beside("The Form.toml", parsed(example())),
        beside(
            "b.toml",
            faulty("project", json!({ "slug": "a-form", "name": "B" })),
        ),
        beside("b.toml", faulty("project", json!({ "name": "B" }))),
        beside("b.toml", faulty("project", json!("b"))),
        beside("b.toml", faulty("eval", json!("planted-text"))),
        beside("b.toml", faulty("eval", nameless)),
        beside("b.toml", faulty("eval", json!([{ "slug": "A" }]))),
    ];
    let unread = unreadable("")
        .into_iter()
        .map(|(file, _)| beside("b.toml", file));
    for projects in folders.into_iter().chain(unread) {
        // The two names of `b.toml` can differ, and either may be the wrong one.
        let both = [by_slug.clone(), widens(), by_file.clone()];
        assert_eq!(with_projects(projects, &both), (vec![], 3));
    }
    // A list of evals may have its name misspelt, beside a sound one too.
    let evals = example()["eval"].clone();
    for more in [
        json!({ "eval": null, "evals": evals }),
        json!({ "eval": null, "evals": evals[0] }),
        json!({ "evals": evals }),
        json!({ "evals": evals[0] }),
    ] {
        let file = parsed(with(example(), more));
        let projects = Folder::Open(BTreeMap::from([("the-chat.toml".to_string(), file)]));
        let other = with(removes(), json!({ "eval": "the-chat/other" }));
        assert_eq!(with_projects(projects, &[other]), (vec![], 1));
    }
    // Any other fault in the project file leaves its evals known.
    let sound = beside("b.toml", faulty("colour", json!(1)));
    assert_eq!(with_projects(sound, &[by_slug, by_file]).1, 1);
}

#[test]
fn an_exception_is_approved_by_somebody_and_not_by_a_date_or_a_number() {
    let said = format!("`approved_by` does not name anyone. {NAME_THEM}");
    for text in [
        "2026-12-26",
        " 2026-12-26 ",
        "07:32:00",
        "2026-12-26T07:32:00Z",
        "2026-12-26t07:32:00.5z",
        "2026-12-26T07:32:00-06:00",
        "2026-12-26T07:32:00+02:00",
        "2026-12-26 07:32:00",
        "2026-12-26 07:32:00-06:00",
        "2026-12-26 07:32:00Z",
        "nan",
        "+nan",
        "-nan",
        "inf",
        "+inf",
        "-inf",
        "7",
        "?",
    ] {
        let exception = with(removes(), json!({ "approved_by": text }));
        assert_problem(exception, "approved_by", &said);
    }
    for name in [
        "Ada",
        "Ada 2",
        "Nan",
        "Inf",
        "nana",
        "-nan-",
        "李",
        "李小龙李小龙",
        "2026-12-26 Ada Example",
        "2026-12-26 Zoe",
        "2026-12-26 ZZ",
        "2026-12-26 3rd floor",
        "2026-12-26T Ada",
        "2026-12-26Ada",
        "2026-13-26T07:32:00Z",
        "Ada, 2026-12-26",
        "3rd floor",
    ] {
        let exceptions = [with(removes(), json!({ "approved_by": name }))];
        assert_eq!(check_exceptions(&exceptions), [], "{name}");
        assert_eq!(counted(&exceptions)[0].approved_by, name);
    }
}
