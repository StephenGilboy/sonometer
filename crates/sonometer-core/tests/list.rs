//! What `sonometer list` answers.

mod terms;

use serde_json::{Value, json};
use sonometer_core::catalogue::{Scorer, catalogue, own_assertion};
use sonometer_core::list::{ListAnswer, Projects, list};
use sonometer_core::repository::{Blocked, Folder, SourceFile};
use terms::assert_plain;

fn parsed(table: Value) -> SourceFile {
    let Value::Object(table) = table else {
        unreachable!("a file is a table: {table}")
    };
    SourceFile::Parsed(table)
}

/// A project file with one eval for each table of assertions.
fn with_assertions<const N: usize>(evals: [Value; N]) -> SourceFile {
    let evals = evals.map(|assertions| json!({ "slug": "an-eval", "assertions": assertions }));
    parsed(json!({ "project": { "slug": "a", "name": "A" }, "eval": evals.to_vec() }))
}

fn own(scorer: &str) -> Value {
    json!({ "use": "own", "scorer": scorer })
}

fn answer<const N: usize>(files: [(&str, SourceFile); N]) -> ListAnswer {
    let files = files.map(|(name, file)| (name.to_string(), file));
    list(&Folder::Open(Folder::Open(files.into())))
}

/// The entries after the catalogue, each with its scorer, once the catalogue
/// is seen to come first and whole.
fn own_entries(answer: &ListAnswer) -> Vec<(&str, Scorer)> {
    let shipped = catalogue();
    let (first, rest) = answer.list.entries.split_at(shipped.len());
    assert_eq!(first, shipped);
    assert!(rest.iter().all(|entry| entry.scorer.is_some()));
    rest.iter()
        .filter_map(|entry| Some((entry, entry.scorer?)))
        .map(|(entry, scorer)| {
            assert_eq!(*entry, own_assertion(&entry.name, scorer));
            (entry.name.as_str(), scorer)
        })
        .collect()
}

#[test]
fn with_nothing_of_its_own_a_repository_gets_the_catalogue_alone() {
    let nothing: [Projects; 4] = [
        Folder::Missing,
        Folder::Open(Folder::Missing),
        Folder::Open(Folder::Open([].into())),
        Folder::Open(Folder::Open(
            [("a.toml".to_string(), parsed(json!({})))].into(),
        )),
    ];
    for projects in nothing {
        let answer = list(&projects);
        assert_eq!(own_entries(&answer), []);
        assert_eq!(answer.unread, [""; 0]);
        assert_eq!(answer.list.format, 1);
    }
}

#[test]
fn an_own_assertion_in_several_evals_and_files_is_one_entry() {
    let marker = || json!({ "marker": own("code") });
    let answer = answer([
        ("a.toml", with_assertions([marker(), marker()])),
        ("b.toml", with_assertions([marker()])),
    ]);
    assert_eq!(own_entries(&answer), [("marker", Scorer::Code)]);
    assert_eq!(answer.unread, [""; 0]);
}

#[test]
fn own_assertions_come_by_name_and_then_in_the_catalogues_order_of_scorers() {
    let answer = answer([
        (
            "a.toml",
            with_assertions([
                json!({ "zebra": own("code"), "marker": own("person") }),
                json!({ "marker": own("judge") }),
            ]),
        ),
        (
            "b.toml",
            with_assertions([json!({ "marker": own("code"), "cost": own("judge") })]),
        ),
    ]);
    assert_eq!(
        own_entries(&answer),
        [
            ("cost", Scorer::Judge),
            ("marker", Scorer::Code),
            ("marker", Scorer::Judge),
            ("marker", Scorer::Person),
            ("zebra", Scorer::Code),
        ]
    );
}

#[test]
fn an_assertion_that_is_not_soundly_the_repositorys_own_is_left_out() {
    let answer = answer([(
        "a.toml",
        with_assertions([
            json!({
                "catalogued": { "use": "cost" },
                "catalogued-with-a-scorer": { "use": "cost", "scorer": "code" },
                "no-scorer": { "use": "own" },
                "unknown-scorer": own("dice"),
                "not-text": { "use": "own", "scorer": 1 },
                "no-use": { "scorer": "code" },
                "unknown-use": { "use": "mine", "scorer": "code" },
                "not-a-table": "own",
                "sound": own("code"),
            }),
            json!("not a table"),
            json!({ "sound-too": own("judge") }),
        ]),
    )]);
    assert_eq!(
        own_entries(&answer),
        [("sound", Scorer::Code), ("sound-too", Scorer::Judge)]
    );
    // They are faults of the definitions, which `sonometer check` reports.
    assert_eq!(answer.unread, [""; 0]);
}

#[test]
fn evals_that_are_not_a_list_of_tables_leave_out_only_their_own_file() {
    let marker = json!({ "assertions": { "marker": own("code") } });
    for eval in [json!("x"), marker.clone(), json!([marker, 3])] {
        let answer = answer([
            ("a.toml", parsed(json!({ "eval": eval }))),
            (
                "b.toml",
                with_assertions([json!({ "sound": own("person") })]),
            ),
        ]);
        assert_eq!(own_entries(&answer), [("sound", Scorer::Person)]);
        assert_eq!(answer.unread, [""; 0]);
    }
}

#[test]
fn a_project_file_that_cannot_be_read_is_named_and_the_others_are_listed() {
    let cannot_open = "cannot be opened, so its own assertions are not shown. Make sure it is a file that you have permission to read.";
    let rows = [
        (
            SourceFile::NotToml { line: Some(3) },
            "is not valid TOML on line 3, so its own assertions are not shown. Correct the TOML.",
        ),
        (
            SourceFile::NotToml { line: None },
            "is not valid TOML, so its own assertions are not shown. Correct the TOML.",
        ),
        (SourceFile::Blocked(Blocked::CannotOpen), cannot_open),
        (SourceFile::Missing, cannot_open),
        (
            SourceFile::Blocked(Blocked::LeadsOutside),
            "is a link that leads outside the repository, so it was not opened and its own assertions are not shown. Replace the link with what it leads to.",
        ),
    ];
    for (broken, says) in rows {
        let answer = answer([
            ("a.toml", with_assertions([json!({ "first": own("code") })])),
            ("b.toml", broken),
            ("c.toml", with_assertions([json!({ "last": own("code") })])),
        ]);
        assert_eq!(
            answer.unread,
            [format!("`.sonometer/projects/b.toml` {says}")]
        );
        assert_plain(says);
        assert_eq!(
            own_entries(&answer),
            [("first", Scorer::Code), ("last", Scorer::Code)]
        );
    }
}

#[test]
fn every_project_file_that_cannot_be_read_is_named_in_order() {
    let answer = answer([
        ("b.toml", SourceFile::NotToml { line: None }),
        ("a.toml", SourceFile::NotToml { line: None }),
    ]);
    let names: Vec<&str> = answer
        .unread
        .iter()
        .map(|text| text.split(' ').next().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "`.sonometer/projects/a.toml`",
            "`.sonometer/projects/b.toml`"
        ]
    );
}

#[test]
fn a_folder_that_cannot_be_read_is_named_beside_the_catalogue() {
    let cannot_open = "cannot be opened, so this repository's own assertions are not shown. Make sure it is a folder that you have permission to read.";
    let outside = "is a link that leads outside the repository, so it was not opened and this repository's own assertions are not shown. Replace the link with what it leads to.";
    let rows: [(Projects, String); 4] = [
        (
            Folder::Blocked(Blocked::CannotOpen),
            format!("`.sonometer` {cannot_open}"),
        ),
        (
            Folder::Blocked(Blocked::LeadsOutside),
            format!("`.sonometer` {outside}"),
        ),
        (
            Folder::Open(Folder::Blocked(Blocked::CannotOpen)),
            format!("`.sonometer/projects` {cannot_open}"),
        ),
        (
            Folder::Open(Folder::Blocked(Blocked::LeadsOutside)),
            format!("`.sonometer/projects` {outside}"),
        ),
    ];
    for (projects, says) in rows {
        let answer = list(&projects);
        assert_plain(&says);
        assert_eq!(answer.unread, [says]);
        assert_eq!(own_entries(&answer), []);
    }
}

/// Comparing JSON values ignores the order of the fields, so this compares text.
#[test]
fn the_answer_crosses_as_exactly_these_fields() {
    let answer = answer([("a.toml", SourceFile::NotToml { line: None })]);
    assert_eq!(
        serde_json::to_string(&answer).unwrap(),
        format!(
            r#"{{"list":{{"format":1,"entries":{}}},"unread":[{}]}}"#,
            serde_json::to_string(&catalogue()).unwrap(),
            json!(answer.unread[0])
        )
    );
}
