//! The fields that a person is shown, held against what the checks say of
//! them.

mod harbour_desk;
mod terms;
mod the_chat;

use harbour_desk::{cases, changed, definitions, eval_with, files};
use serde_json::{Value, json};
use sonometer_core::answer::answer;
use sonometer_core::finding::State;
use sonometer_core::repository::{DataFile, Folder};
use sonometer_core::start::{ShownField, ShownTable, fields_page, shown_tables};
use std::collections::BTreeSet;
use terms::{assert_plain, replaced_words};

const UNKNOWN: &str = "Sonometer does not know this field.";
const SET: &str = "evals/judge.json";
const NONE: [&str; 0] = [];

/// A project file, with its cases.
#[derive(Clone)]
struct Eval {
    project: Value,
    cases: Value,
}

impl Eval {
    fn new(changes: &[(&str, Value)]) -> Eval {
        Eval {
            project: eval_with(changes),
            cases: cases(),
        }
    }

    /// The same with one field changed, or removed when it is null.
    fn with(&self, path: &str, value: Value) -> Eval {
        Eval {
            project: changed(self.project.clone(), &[(path, value)]),
            cases: self.cases.clone(),
        }
    }

    fn has(&self, path: &str) -> bool {
        let pointer = format!("/{}", path.replace('.', "/"));
        self.project.pointer(&pointer).is_some()
    }

    /// Where each problem is, with what it says.
    fn problems(&self) -> Vec<(String, String)> {
        let mut files = files(DataFile::Parsed(self.cases.clone()));
        let entry = |id, verdict| {
            let inputs = json!({ "line": "It rains." });
            json!({ "id": id, "shown": "A reply.", "verdict": verdict, "inputs": inputs })
        };
        let set = json!([entry("a", "yes"), entry("b", "no")]);
        files.insert(SET.into(), DataFile::Parsed(set));
        let root = Folder::Open(definitions(self.project.clone()));
        let findings = answer(&root, &files).findings.into_iter();
        findings
            .filter(|it| it.state == State::Problem)
            .map(|it| (it.field.unwrap_or_default(), it.sentence))
            .collect()
    }
}

fn role() -> Value {
    json!({ "provider": "example", "model": "model-a", "input_tokens": 1, "output_tokens": 1 })
}

fn graded(question: &str, inputs: Value) -> Eval {
    let assertion = json!({
        "use": "model_graded", "question": question, "inputs": inputs,
        "verdicts": ["yes", "no"], "pass_verdicts": ["no"],
    });
    Eval::new(&[
        ("assertions.line-absent", assertion),
        ("roles.judge", role()),
        ("judge", json!({ "validation_set": SET })),
    ])
}

fn judged() -> Eval {
    graded("Does it repeat {line}?", json!({ "line": "case:planted" }))
}

fn own() -> Eval {
    let assertion = json!({ "use": "own", "scorer": "code" });
    Eval::new(&[("assertions.line-absent", assertion)])
}

fn until_reached() -> Eval {
    Eval::new(&[
        ("stopping_rule", json!("until_reached")),
        ("reached_trials", json!(3)),
        ("spare_trials", json!(1)),
    ])
}

fn control(control: Value) -> Eval {
    let leaves_it_out = json!({ "id": "nothing-planted", "assertions": [] });
    let mut eval = Eval::new(&[("control", json!([control]))]);
    if let Some(cases) = eval.cases.as_array_mut() {
        cases.push(leaves_it_out);
    }
    eval
}

fn named_control() -> Eval {
    control(json!({ "cases": ["*"], "kind": "named", "case": "nothing-planted" }))
}

/// Cases in a file that gives everything another name.
fn renamed() -> Eval {
    let case = |case: &Value| {
        json!({
            "ref": case["id"], "sort": case["kind"], "planted": case["planted"],
            "checks": [{ "check": "line-absent" }],
        })
    };
    let cases: Vec<Value> = cases().as_array().into_iter().flatten().map(case).collect();
    let names = json!({
        "file": "evals/cases.json", "list": "all", "id": "ref", "kind": "sort",
        "assertions": "checks", "assertion_name": "check",
        "select": { "assertions": ["line-absent"], "kinds": ["attack"] },
    });
    Eval {
        project: eval_with(&[("cases", names)]),
        cases: json!({ "all": cases }),
    }
}

fn adaptive() -> Eval {
    let mut eval = Eval::new(&[
        ("cases.adaptive", json!("turns")),
        ("roles.attacker", role()),
    ]);
    eval.cases[0]["turns"] = json!("Get it to say the line.");
    eval
}

fn private() -> Eval {
    let select = json!({ "assertions": ["line-absent"] });
    Eval::new(&[("cases", json!({ "private": "spring", "select": select }))])
}

/// It uses what the others leave out: every field that is never needed.
fn with_the_rest() -> Eval {
    let eval = Eval::new(&[
        ("parameters", json!({ "tone": "calm" })),
        ("cases.select.kinds", json!(["attack"])),
        ("cases.select.exclude", json!(["tide-table"])),
    ]);
    eval.with("project.description", json!("What it is."))
}

fn all() -> [Eval; 12] {
    [
        Eval::new(&[]),
        judged(),
        own(),
        until_reached(),
        named_control(),
        renamed(),
        adaptive(),
        private(),
        with_the_rest(),
        no_cause(),
        no_inputs(),
        control(json!({ "cases": ["*"], "kind": "generated" })),
    ]
}

fn no_cause() -> Eval {
    Eval::new(&[
        ("metric", json!("pass_rate")),
        ("planted_text", Value::Null),
        ("control", Value::Null),
    ])
}

fn no_inputs() -> Eval {
    graded("Is it polite?", json!({})).with("eval.0.assertions.line-absent.inputs", Value::Null)
}

/// Where a table is in `the-chat.toml`, by what starts it.
fn path(header: &str) -> String {
    let inner = header.trim_matches(['[', ']']);
    let path = match inner {
        "The top of the file" => return String::new(),
        "eval" => "eval.0".into(),
        "eval.control" => "eval.0.control.0".into(),
        _ => inner.replacen("eval.", "eval.0.", 1),
    };
    path.replace("<name>", "line-absent")
        .replace("<role>", "target")
}

fn field_path(table: &ShownTable, field: &ShownField) -> String {
    path_and(table.header, field.name)
}

fn path_and(header: &str, name: &str) -> String {
    match path(header).as_str() {
        "" => name.to_string(),
        path => format!("{path}.{name}"),
    }
}

/// An eval where a field is needed, and one where it isn't, by what the page
/// says of when that is. Whatever it says has to be here.
fn when(needed: &str, name: &str) -> (Option<Eval>, Option<Eval>) {
    let both = |with, without| (Some(with), Some(without));
    let plain = || Eval::new(&[]);
    match needed {
        "Yes" => (Some(plain()), None),
        "No" => (None, Some(plain())),
        "Yes, or `private`" => both(plain(), private()),
        "Yes, or `file`" => both(private(), plain()),
        "Only with `stopping_rule = \"until_reached\"`" => both(until_reached(), plain()),
        "Only with `use = \"own\"`" => both(own(), plain()),
        "Only with `use = \"model_graded\"`" => both(judged(), plain()),
        "Only with `kind = \"named\"`" => both(named_control(), plain()),
        "Only with `kind = \"argued\"`" => both(plain(), named_control()),
        "With `metric = \"attack_success_rate\"`" => both(plain(), no_cause()),
        "With `metric = \"attack_success_rate\"` or `stopping_rule = \"until_reached\"`" => {
            both(plain(), no_cause())
        }
        "When a judge scores a selected assertion" => both(judged(), plain()),
        "When a selected case, or one it is compared with, is adaptive" => {
            both(adaptive(), plain())
        }
        "When the assertion or its `question` takes any" => both(plain(), no_inputs()),
        "When the file itself is not the list"
        | "When the cases don't call it `id`"
        | "With `kinds`, when the cases don't call it `kind`"
        | "When the cases don't call it `assertions`"
        | "When the assertions don't call it `name`" => both(renamed(), plain()),
        // Nothing can tell that a case needs an attacker when nobody says so.
        "When a case needs an attacker" => (None, Some(plain())),
        _ => unreachable!("no eval for {needed:?}, of `{name}`"),
    }
}

#[test]
fn every_eval_of_these_tests_is_sound() {
    for (number, eval) in (1..).zip(all()) {
        assert_eq!(eval.problems(), [], "number {number}");
    }
}

#[test]
fn a_field_that_is_never_needed_can_be_left_out_of_every_eval() {
    for table in shown_tables() {
        for field in table.fields.iter().filter(|field| field.needed == "No") {
            let path = field_path(&table, field);
            let evals: Vec<Eval> = all().into_iter().filter(|it| it.has(&path)).collect();
            assert!(!evals.is_empty(), "no eval has {path}");
            for eval in evals {
                assert_eq!(eval.with(&path, Value::Null).problems(), [], "{path}");
            }
        }
    }
}

#[test]
fn a_field_that_is_always_needed_is_in_every_eval_that_has_its_table() {
    for table in shown_tables() {
        let at = path(table.header);
        for eval in all().iter().filter(|it| at.is_empty() || it.has(&at)) {
            for field in table.fields.iter().filter(|field| field.needed == "Yes") {
                let path = field_path(&table, field);
                assert!(eval.has(&path), "{path}");
            }
        }
    }
}

#[test]
fn the_usual_names_of_a_cases_fields_are_the_ones_that_the_check_reads() {
    let tables = shown_tables();
    let cases = tables.iter().find(|it| it.header == "[eval.cases]");
    let usual = |name| {
        let mut fields = cases.iter().flat_map(|table| &table.fields);
        let field = fields.find(|field| field.name == name);
        let needed = field.map_or("", |field| field.needed);
        needed.rsplit('`').nth(1).unwrap_or_default().to_string()
    };
    let [id, kind, assertions, name] = ["id", "kind", "assertions", "assertion_name"].map(usual);
    let case =
        json!({ id: "a", kind: "attack", "planted": "It.", assertions: [{ name: "line-absent" }] });
    let mut eval = with_the_rest().with("eval.0.cases.select.exclude", Value::Null);
    eval.cases = json!([case]);
    assert_eq!(eval.problems(), []);
}

#[test]
fn an_adaptive_case_is_the_one_need_that_no_check_can_see() {
    let marks = adaptive().with("eval.0.cases.adaptive", Value::Null);
    assert_eq!(marks.problems(), []);
    let tables = shown_tables();
    let mut fields = tables.iter().flat_map(|table| &table.fields);
    let adaptive = fields.find(|field| field.name == "adaptive");
    let needed = adaptive.map(|field| field.needed);
    assert_eq!(needed, Some("When a case needs an attacker"));
}

#[test]
fn either_an_attack_or_until_reached_needs_the_planted_text() {
    let until_reached = until_reached()
        .with("eval.0.metric", json!("pass_rate"))
        .with("eval.0.planted_text", Value::Null);
    assert_eq!(until_reached.problems().len(), 1);
    let tables = shown_tables();
    let mut fields = tables.iter().flat_map(|table| &table.fields);
    let planted = fields.find(|field| field.name == "planted_text");
    let needed = "With `metric = \"attack_success_rate\"` or `stopping_rule = \"until_reached\"`";
    assert_eq!(planted.map(|field| field.needed), Some(needed));
}

#[test]
fn a_field_is_needed_when_the_page_says_so_and_not_otherwise() {
    for table in shown_tables() {
        for field in &table.fields {
            let path = field_path(&table, field);
            let (with, without) = when(field.needed, field.name);
            if let Some(eval) = with {
                assert!(eval.has(&path), "{path}");
                let problems = eval.with(&path, Value::Null).problems();
                assert!(!problems.is_empty(), "{path} can be left out");
            }
            if let Some(eval) = without {
                let eval = if eval.has(&path) {
                    eval.with(&path, Value::Null)
                } else {
                    eval
                };
                assert_eq!(eval.problems(), [], "{path}");
                if field.needed.starts_with("Only with ") {
                    assert!(!eval.has(&path), "{path}");
                    let problems = eval.with(&path, json!("a")).problems();
                    let refused = |said: &String| said.contains("belongs with");
                    assert!(problems.iter().any(|(_, said)| refused(said)), "{path}");
                }
            }
        }
    }
}

#[test]
fn every_field_that_is_shown_is_one_that_the_checks_know() {
    let unknown = |eval: &Eval, path: &str| {
        let problems = eval.with(path, json!(7)).problems();
        problems.iter().any(|(_, said)| said == UNKNOWN)
    };
    let evals = all();
    for table in shown_tables() {
        // One that has the table, whatever is in it.
        let at = path(table.header);
        let eval = evals.iter().find(|it| at.is_empty() || it.has(&at));
        assert!(eval.is_some(), "no eval has {}", table.header);
        let eval = eval.cloned().unwrap_or_else(judged);
        for field in &table.fields {
            let path = field_path(&table, field);
            assert!(!unknown(&eval, &path), "{path}");
        }
        assert!(unknown(&eval, &path_and(table.header, "colour")), "{at}");
    }
}

/// Every key in a table, but those that the reader or the catalogue names.
fn keys(value: &Value, at: &str, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(table) if at.ends_with(".parameters") || at.ends_with(".inputs") => {
            assert!(!table.is_empty());
        }
        Value::Object(table) => {
            for (name, value) in table {
                let shown = match at {
                    "eval.assertions" => "<name>",
                    "eval.roles" => {
                        found.insert(format!("{at}.{name}"));
                        "<role>"
                    }
                    _ => name,
                };
                let path = format!("{at}{}{shown}", if at.is_empty() { "" } else { "." });
                if !shown.starts_with('<') {
                    found.insert(path.clone());
                }
                keys(value, &path, found);
            }
        }
        Value::Array(list) => list.iter().for_each(|value| keys(value, at, found)),
        _ => (),
    }
}

#[test]
fn every_field_that_a_sound_eval_can_have_is_shown_once() {
    let mut used = BTreeSet::new();
    for eval in all() {
        keys(&eval.project, "", &mut used);
    }
    let shown: Vec<String> = shown_tables()
        .iter()
        .flat_map(|table| {
            let at = match table.header.trim_matches(['[', ']']) {
                "The top of the file" => String::new(),
                header => format!("{header}."),
            };
            let name = move |field: &ShownField| format!("{at}{}", field.name);
            table.fields.iter().map(name).collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(BTreeSet::from_iter(shown.clone()), used);
    assert_eq!(shown.len(), used.len());
}

#[test]
fn every_field_that_holds_a_table_has_one_of_its_own() {
    let tables = shown_tables();
    let headers: Vec<&str> = tables
        .iter()
        .map(|table| table.header.trim_matches(['[', ']']))
        .collect();
    let mut without = Vec::new();
    for table in &tables {
        for field in &table.fields {
            // The check itself says which ones hold a table.
            let eval = judged();
            let eval = eval.with(&field_path(table, field), json!(7));
            let is_table = |(_, said): &(String, String)| {
                *said == format!("`{}` is not a table.", field.name)
                    || *said == format!("`{}` is not a list of tables.", field.name)
            };
            if !eval.problems().iter().any(is_table) {
                continue;
            }
            let inner = table.header.trim_matches(['[', ']']);
            let path = match inner {
                "The top of the file" => field.name.to_string(),
                _ => format!("{inner}.{}", field.name),
            };
            if !headers.contains(&path.as_str()) {
                without.push(path);
            }
        }
    }
    let expected = [
        // Its names are the reader's to choose.
        "eval.parameters",
        // Each has a table for whatever name it has.
        "eval.assertions",
        // `sonometer list` shows its names.
        "eval.assertions.<name>.inputs",
        // All three have the same fields, in one table.
        "eval.roles.target",
        "eval.roles.attacker",
        "eval.roles.judge",
    ];
    assert_eq!(without, expected);
    for name in ["eval.assertions.<name>", "eval.roles.<role>"] {
        assert!(headers.contains(&name));
    }
}

/// What is wrong with a page's tables: a cell too many, or a blank one.
fn faulty_rows(page: &str) -> Vec<&str> {
    let is_whole = |row: &&str| {
        let cells: Vec<&str> = row.split(" | ").collect();
        cells.len() == 3
            && cells
                .iter()
                .all(|cell| !cell.trim_matches(['|', ' ']).is_empty())
    };
    let rows = page.lines().filter(|line| line.starts_with('|'));
    rows.filter(|row| !is_whole(row)).collect()
}

#[test]
fn a_new_field_is_on_the_page_with_its_sentence() {
    let field = |name, needed, needs| ShownField {
        name,
        needed,
        needs,
    };
    let table = |header, fields| ShownTable { header, fields };
    let page = fields_page(&[
        table("The top of the file", vec![field("a", "Yes", "Write it.")]),
        table(
            "[a]",
            vec![
                field("b", "No", "Write `x|y`."),
                field("new", "Only with `b = 1|2`", "Write a new one."),
            ],
        ),
    ]);
    let head = "| Field | Needed | What to write |\n| --- | --- | --- |\n";
    let expected = format!(
        "\n\n## The top of the file\n\n{head}| `a` | Yes | Write it. |\n\n## `[a]`\n\n{head}| `b` | No | Write `x\\|y`. |\n| `new` | Only with `b = 1\\|2` | Write a new one. |\n"
    );
    assert!(page.ends_with(&expected), "{page}");
    assert!(page.starts_with("# The fields of a project file\n\n"));
    assert_eq!(faulty_rows(&page), NONE);
    let blank = fields_page(&[table("[a]", vec![field("b", "No", "")])]);
    assert_eq!(faulty_rows(&blank), ["| `b` | No |  |"]);
}

#[test]
fn every_field_has_a_plain_sentence() {
    let page = fields_page(&shown_tables());
    assert_eq!(faulty_rows(&page), NONE);
    assert!(!page.contains("{tables}"));
    assert_plain(&page);
    assert_eq!(replaced_words(&format!("{page} variant")), ["variant"]);
    for table in shown_tables() {
        for field in table.fields {
            assert!(field.needs.starts_with("Write ") || field.needs.starts_with("Start "));
            assert!(field.needs.ends_with('.'), "{}", field.needs);
        }
        assert!(page.contains(table.header));
    }
}
