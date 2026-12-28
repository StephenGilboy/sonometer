//! `[eval.cases]`: where an eval's cases are, and which ones it selects.

use super::{
    Row, assert_eval_rows, assert_rows, changed, eval_with, example, fields, found, text_and,
};
use serde_json::{Value, json};

const PRIVATE: &str = "Write the name of the private case set.";
const LIST: &str = "is not a list of texts in quotes";

fn row(path: &'static str, needs: &'static str) -> Row {
    Row {
        path,
        required: false,
        needs,
        refused: text_and(vec![]),
        accepted: vec![json!("a"), json!("a.b")],
    }
}

fn lists(path: &'static str, needs: &'static str) -> Row {
    Row {
        path,
        required: false,
        needs,
        refused: vec![
            (json!("a"), LIST),
            (json!({ "a": "a" }), LIST),
            (json!(["a", 7]), LIST),
            (json!([""]), "holds a blank text"),
        ],
        accepted: vec![json!(["a", "b"]), json!([])],
    }
}

#[test]
fn a_fault_in_a_field_of_the_cases_is_one_problem_that_says_what_to_write() {
    let select = lists(
        "cases.select.assertions",
        "Write a list with the name of each assertion this eval scores, such as [\"line-absent\"].",
    );
    let mut refused = select.refused;
    refused.push((json!([]), "is empty"));
    assert_eval_rows(vec![
        row(
            "cases.list",
            "Write the name of the key that holds the list of cases, or remove this field if the file is the list.",
        ),
        row(
            "cases.id",
            "Write the name of the field that holds a case's id.",
        ),
        row(
            "cases.kind",
            "Write the name of the field that holds a case's kind.",
        ),
        row(
            "cases.assertions",
            "Write the name of the field that holds a case's assertions.",
        ),
        row(
            "cases.assertion_name",
            "Write the name of the field that holds an assertion's name.",
        ),
        row(
            "cases.adaptive",
            "Write the name of the field that holds the attacker's goal in an adaptive case.",
        ),
        Row {
            required: true,
            refused,
            accepted: vec![json!(["a", "b"])],
            ..select
        },
        lists(
            "cases.select.kinds",
            "Write a list with the name of each kind of case to select.",
        ),
        lists(
            "cases.select.exclude",
            "Write a list with the id of each case to leave out.",
        ),
    ]);
}

/// The faults of `file` and `private` but a missing one, which is on `cases`.
fn assert_refused(file: &Value, row: Row) {
    for (value, wrong) in row.refused {
        let name = row.path.rsplit('.').next().unwrap_or_default();
        let said = format!("`{name}` {wrong}. {}", row.needs);
        let expected = [(format!("eval.planted-text.{}", row.path), said)];
        let file = changed(file.clone(), &format!("eval.0.{}", row.path), Some(value));
        assert_eq!(found(file), expected);
    }
}

#[test]
fn a_faulty_file_or_private_set_is_one_problem_on_it() {
    let path = Row {
        needs: "Write the path of the case file, starting from the repository's root.",
        refused: text_and(vec![
            (
                json!("/etc/cases.json"),
                "does not start from the repository's root",
            ),
            (json!("a/../../b.json"), "leads outside the repository"),
        ]),
        ..row("cases.file", "")
    };
    assert_refused(&example(), path);
    let private = changed(example(), "eval.0.cases.file", None);
    assert_refused(&private, row("cases.private", PRIVATE));
}

#[test]
fn cases_have_a_file_or_a_private_set_and_never_both() {
    let field = "eval.planted-text.cases".to_string();
    let neither = "`cases` has neither `file` nor `private`. Write `file` and the path of the case file, or `private` and the name of a private case set.";
    let none = eval_with("cases.file", None);
    assert_eq!(found(none), [(field.clone(), neither.to_string())]);

    let both =
        "`cases` has both `file` and `private`. Keep the one this eval uses, and remove the other.";
    let file = eval_with("cases.private", Some(json!("spring")));
    assert_eq!(found(file.clone()), [(field, both.to_string())]);
    // Each is still checked by itself, and so is the rest.
    let file = changed(file, "eval.0.cases.private", Some(json!("")));
    let file = changed(file, "eval.0.cases.file", Some(json!("/a")));
    let file = changed(file, "eval.0.cases.id", Some(json!(1)));
    let expected = ["cases", "cases.file", "cases.private", "cases.id"];
    assert_eq!(
        fields(file),
        expected.map(|it| format!("eval.planted-text.{it}"))
    );
}

#[test]
fn a_missing_table_or_a_text_in_its_place_is_one_problem() {
    for (path, needs) in [
        (
            "cases",
            "Write [eval.cases] on a line of its own, with `file` or `private`, and `select`, below it.",
        ),
        (
            "cases.select",
            "Write `select = { assertions = [\"line-absent\"] }` with the names of assertions in this eval.",
        ),
    ] {
        let row = Row {
            path,
            required: true,
            needs,
            refused: vec![
                (json!("a"), "is not a table"),
                (json!(["a"]), "is not a table"),
            ],
            accepted: vec![],
        };
        assert_rows(&example(), "eval.0.", "eval.planted-text.", vec![row]);
    }
}
