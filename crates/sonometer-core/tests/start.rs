//! What `sonometer init` writes. That the files are sound is tested in
//! TypeScript, which has the TOML parser.

mod terms;

use serde_json::{Map, Value, json};
use sonometer_core::repository::{Blocked, SourceFile};
use sonometer_core::start::{
    Differences, Line, NewLine, Setup, addition, differences, fields_page, setup, shown_tables,
};
use terms::assert_plain;

const AGENTS: &str = "Before measuring how a model behaves, read .sonometer/skills/.";

fn new_setup(folder_name: &str) -> Setup {
    setup(folder_name, &SourceFile::Missing)
}

/// The line of `sonometer.toml` that sets this field.
fn field(folder_name: &str, name: &str) -> String {
    let setup = new_setup(folder_name);
    let start = format!("{name} = ");
    let found = setup.files[0]
        .text
        .lines()
        .find_map(|line| line.strip_prefix(&start));
    found.unwrap_or_default().to_string()
}

/// `sonometer.toml` with this value for `results`.
fn with_results(results: Value) -> SourceFile {
    SourceFile::Parsed(Map::from_iter([("results".to_string(), results)]))
}

/// What `.gitignore` gets, and the note, once the line for `AGENTS.md` is seen
/// to be the last one.
fn ignored(sonometer: &SourceFile) -> (Option<String>, Option<String>) {
    let Setup {
        mut lines, note, ..
    } = setup("a", sonometer);
    let agents = NewLine {
        path: "AGENTS.md".into(),
        line: AGENTS.into(),
    };
    assert_eq!(lines.pop(), Some(agents));
    assert!(lines.len() <= 1);
    let line = lines.pop().map(|NewLine { path, line }| {
        assert_eq!(path, ".gitignore");
        line
    });
    if let Some(note) = &note {
        assert!(note.ends_with('.'));
        assert_plain(note);
    }
    (line, note)
}

#[test]
fn a_new_setup_has_four_files_two_folders_and_two_lines() {
    let setup = new_setup("Harbour Desk");
    let paths: Vec<_> = setup.files.iter().map(|file| file.path.as_str()).collect();
    let expected = [
        ".sonometer/sonometer.toml",
        ".sonometer/requirements.toml",
        ".sonometer/exceptions.toml",
        ".sonometer/skills/write-an-eval/fields.md",
    ];
    assert_eq!(paths, expected);
    assert_eq!(
        setup.folders,
        [".sonometer/projects", ".sonometer/adapters"]
    );
    let usual = (Some(".sonometer/results/".to_string()), None);
    assert_eq!(ignored(&SourceFile::Missing), usual);
    for file in &setup.files {
        assert_plain(&file.text);
        assert!(file.text.ends_with('\n') && !file.text.contains("{slug}"));
        assert!(!file.text.contains("{name}") && !file.text.contains("{tables}"));
    }
    assert_plain(AGENTS);
    assert_eq!(setup.files[3].text, fields_page(&shown_tables()));
}

#[test]
fn the_slug_is_a_short_name_made_from_the_folder_name() {
    for (folder, slug) in [
        ("Harbour Desk", "harbour-desk"),
        ("my_app.v2", "my-app-v2"),
        ("2nd-try", "nd-try"),
        ("Café Notes", "caf-notes"),
        ("日本", "repository"),
        ("--a--", "a"),
        ("a - _b", "a-b"),
        ("A", "a"),
        ("42", "repository"),
        ("4-2-z9", "z9"),
        ("", "repository"),
        (" ", "repository"),
        ("{name}", "name"),
    ] {
        assert_eq!(field(folder, "slug"), format!("{slug:?}"), "{folder:?}");
    }
}

#[test]
fn the_name_is_the_folder_name_whatever_it_holds() {
    for (folder, name) in [
        ("Harbour Desk", r#""Harbour Desk""#),
        (r#"a "b" \c"#, r#""a \"b\" \\c""#),
        ("a\nb\u{7f}\u{1}", r#""a\nb\u007f\u0001""#),
        ("日本", r#""日本""#),
        (" a  b ", r#"" a  b ""#),
        ("{slug}", r#""{slug}""#),
        ("", r#""repository""#),
        (" ", r#""repository""#),
    ] {
        assert_eq!(field(folder, "name"), name);
    }
}

#[test]
fn the_line_for_gitignore_names_exactly_the_results_folder() {
    for (results, line) in [
        (".sonometer/results", ".sonometer/results/"),
        (".sonometer/projects-old", ".sonometer/projects-old/"),
        ("projects/adapters", "projects/adapters/"),
        ("out/evals", "out/evals/"),
        ("out/evals/", "out/evals/"),
        ("./out//evals", "out/evals/"),
        ("out\\evals", "out/evals/"),
        ("x/../out/evals", "out/evals/"),
        ("out", "/out/"),
        ("a/../out", "/out/"),
        ("a[b]/c*/d?", "a\\[b\\]/c\\*/d\\?/"),
        ("#a/b", "\\#a/b/"),
        ("!a/#b", "\\!a/#b/"),
        ("#a", "/#a/"),
        ("a b/é ", "a b/é /"),
    ] {
        let expected = (Some(line.to_string()), None);
        assert_eq!(ignored(&with_results(json!(results))), expected);
    }
}

#[test]
fn no_line_is_given_that_would_hide_the_definitions_or_can_t_be_written() {
    let hides = "git would then ignore your definitions or skills too";
    let control = "no line can name a folder with a line break or another control character";
    for (results, why) in [
        (".", hides),
        ("a/..", hides),
        (".sonometer", hides),
        ("./.sonometer/", hides),
        (".sonometer/projects", hides),
        (".sonometer/adapters", hides),
        (".sonometer\\skills\\x", hides),
        (".Sonometer/Projects", hides),
        (".SONOMETER", hides),
        ("a\nb", control),
        ("a/\r", control),
    ] {
        let note = format!(
            "`results` in `.sonometer/sonometer.toml` is `{results}`, and `.gitignore` gets no line for it, because {why}. Choose another folder, and run `sonometer init` again."
        );
        assert_eq!(ignored(&with_results(json!(results))), (None, Some(note)));
    }
}

#[test]
fn a_results_folder_that_can_t_be_read_gives_the_usual_line_and_says_so() {
    let unread = [
        SourceFile::Blocked(Blocked::CannotOpen),
        SourceFile::Blocked(Blocked::LeadsOutside),
        SourceFile::NotToml { line: Some(1) },
        with_results(json!(7)),
        with_results(json!("../out")),
    ];
    for sonometer in unread {
        let (line, note) = ignored(&sonometer);
        assert_eq!(line.as_deref(), Some(".sonometer/results/"));
        let note = note.unwrap_or_default();
        assert!(note.starts_with("The results folder could not be read"));
        assert!(note.contains("names the usual one. Run `sonometer check`"));
    }
    // One that names no folder has nothing wrong with it.
    let none = SourceFile::Parsed(Map::new());
    let usual = (Some(".sonometer/results/".to_string()), None);
    assert_eq!(ignored(&none), usual);
}

#[test]
fn a_line_is_added_on_a_line_of_its_own_with_the_line_ends_of_the_file() {
    for (there, added) in [
        ("", "x/\n"),
        ("a\n", "x/\n"),
        ("a", "\nx/\n"),
        ("a\r\n", "x/\r\n"),
        ("a\r\nb", "\r\nx/\r\n"),
        ("a\r\nb\n", "x/\n"),
        ("\n", "x/\n"),
        // As a part of a line, it isn't there.
        ("ax/\n", "x/\n"),
        ("x/a\n", "x/\n"),
        (" x/\n", "x/\n"),
        ("X/\n", "x/\n"),
        // git takes these for a part of the name.
        ("x/\t\n", "x/\n"),
        ("x/\u{a0}\n", "x/\n"),
    ] {
        assert_eq!(addition(there, "x/").as_deref(), Some(added), "{there:?}");
        assert_eq!(addition(&format!("{there}{added}"), "x/"), None);
    }
}

#[test]
fn a_line_that_is_there_is_not_added() {
    for there in [
        "x/",
        "x/\n",
        "x/\r\n",
        "a\nx/\nb",
        "a\nx/  \r\n",
        "x/\nx/\n",
    ] {
        assert_eq!(addition(there, "x/"), None, "{there:?}");
    }
}

fn lines(lines: &[(usize, &str)]) -> Vec<Line> {
    let line = |(number, text): &(usize, &str)| Line {
        number: *number,
        text: text.to_string(),
    };
    lines.iter().map(line).collect()
}

#[test]
fn texts_with_the_same_lines_have_no_differences() {
    for (there, wanted) in [
        ("", ""),
        ("a\nb\n", "a\nb\n"),
        ("a\r\nb\r\n", "a\nb\n"),
        ("a\nb", "a\nb\n"),
    ] {
        let same = Differences::default();
        assert_eq!(differences(there, wanted), same);
        assert_eq!(differences(wanted, there), same);
    }
}

type Lines<'a> = &'a [(usize, &'a str)];

#[test]
fn each_line_that_only_one_text_has_is_given_with_its_number() {
    let rows: [(&str, &str, Lines, Lines); 7] = [
        ("a\nx\nb\n", "a\nb\n", &[(2, "x")], &[]),
        ("a\nx\nb\n", "a\ny\nb\n", &[(2, "x")], &[(2, "y")]),
        ("", "a\nb\n", &[], &[(1, "a"), (2, "b")]),
        ("a\nb\nc\nd\n", "b\nc\nd\na\n", &[(1, "a")], &[(4, "a")]),
        ("a\na\na\n", "a\n", &[(2, "a"), (3, "a")], &[]),
        ("a \n\n", "a\n\n", &[(1, "a ")], &[(1, "a")]),
        // Taking the first match each time would lose `b` and `c`.
        ("a\nb\nc\n", "b\nc\na\nb\nc\n", &[], &[(1, "b"), (2, "c")]),
    ];
    for (there, wanted, only_there, only_wanted) in rows {
        let expected = Differences {
            only_there: lines(only_there),
            only_wanted: lines(only_wanted),
        };
        assert_eq!(differences(there, wanted), expected);
        let swapped = Differences {
            only_there: expected.only_wanted,
            only_wanted: expected.only_there,
        };
        assert_eq!(differences(wanted, there), swapped);
    }
}
