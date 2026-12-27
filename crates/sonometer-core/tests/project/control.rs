//! `[[eval.control]]`: what happens without the thing being tested.

use super::{Row, assert_rows, changed, eval_with, example, fields, found, text_and};
use serde_json::{Value, json};
use sonometer_core::catalogue::Control;

const CASES: &str = "Write a list with the id of each case this control covers, or [\"*\"] for every selected case.";
const KIND: &str = "Write `named`, `generated` or `argued`.";
const CASE: &str = "Write the id of the case that leaves out the thing being tested.";
const ARGUMENT: &str = "Write why the result could not happen without the thing being tested.";

/// The example with its one control in another form.
fn with_control(control: Value) -> Value {
    eval_with("control", Some(json!([control])))
}

fn assert_control_rows(file: &Value, rows: Vec<Row>) {
    assert_rows(
        file,
        "eval.0.control.0.",
        "eval.planted-text.control.1.",
        rows,
    );
}

#[test]
fn a_fault_in_a_control_is_one_problem_that_says_what_to_write() {
    let list = "is not a list of texts in quotes";
    let rows = vec![
        Row {
            path: "cases",
            required: true,
            needs: CASES,
            refused: vec![
                (json!("*"), list),
                (json!([1]), list),
                (json!([]), "is empty"),
                (json!([" "]), "holds a blank text"),
            ],
            accepted: vec![json!(["tide-table"]), json!(["a", "b"]), json!(["*"])],
        },
        Row {
            path: "kind",
            required: true,
            needs: KIND,
            refused: text_and(vec![(
                json!("Argued"),
                "is not a name that can be used here",
            )]),
            accepted: vec![json!("argued")],
        },
        Row {
            path: "argument",
            required: true,
            needs: ARGUMENT,
            refused: text_and(vec![]),
            accepted: vec![json!("It cannot be.")],
        },
    ];
    assert_control_rows(&example(), rows);
    let named = with_control(json!({ "cases": ["*"], "kind": "named", "case": "plain" }));
    let row = Row {
        path: "case",
        required: true,
        needs: CASE,
        refused: text_and(vec![]),
        accepted: vec![json!("R 1")],
    };
    assert_control_rows(&named, vec![row]);
}

#[test]
fn a_star_stands_alone() {
    let said = "`cases` holds `*` beside something else. Write [\"*\"] alone, or only the ids of the cases.";
    for cases in [json!(["*", "a"]), json!(["a", "*"]), json!(["*", "*"])] {
        let expected = [(
            "eval.planted-text.control.1.cases".to_string(),
            said.to_string(),
        )];
        assert_eq!(found(eval_with("control.0.cases", Some(cases))), expected);
    }
}

#[test]
fn a_case_belongs_with_named_only_and_an_argument_with_argued_only() {
    for (kind, name) in Control::ALL.iter().zip(Control::NAMES) {
        assert!(KIND.contains(&format!("`{name}`")), "{name} in {KIND}");
        let plain = json!({ "cases": ["*"], "kind": name });
        for (field, needs, belongs, only_with) in [
            ("case", CASE, *kind == Control::Named, "named"),
            ("argument", ARGUMENT, *kind == Control::Argued, "argued"),
        ] {
            let path = format!("eval.planted-text.control.1.{field}");
            let is_missing = (path.clone(), format!("`{field}` is missing. {needs}"));
            let found_without = found(with_control(plain.clone()));
            assert_eq!(found_without.contains(&is_missing), belongs);
            for value in [json!("a"), json!(7)] {
                let refused = (
                    path.clone(),
                    format!(
                        "`{field}` belongs with `kind = \"{only_with}\"` only. Remove it, or write that kind."
                    ),
                );
                let found_with = found(with_control(changed(plain.clone(), field, Some(value))));
                assert_eq!(found_with.contains(&refused), !belongs, "{name}: {field}");
            }
        }
    }
    let generated = json!({ "cases": ["*"], "kind": "generated" });
    assert_eq!(found(with_control(generated)), []);
}

#[test]
fn a_faulty_kind_is_not_also_a_fault_of_what_depends_on_it() {
    for kind in [None, Some(json!("other")), Some(json!(1))] {
        for (case, argument) in [(None, None), (Some(json!("a")), Some(json!("b")))] {
            let file = eval_with("control.0.kind", kind.clone());
            let file = changed(file, "eval.0.control.0.case", case);
            let file = changed(file, "eval.0.control.0.argument", argument);
            assert_eq!(fields(file), ["eval.planted-text.control.1.kind"]);
        }
        let faulty = json!({ "cases": ["*"], "kind": kind, "case": "", "argument": 7 });
        let expected = ["kind", "case", "argument"];
        // A null would be a value, and TOML has none.
        let faulty = changed(faulty, "kind", kind);
        assert_eq!(
            fields(with_control(faulty)),
            expected.map(|it| format!("eval.planted-text.control.1.{it}"))
        );
    }
}

#[test]
fn an_eval_may_have_no_control_or_several_and_each_is_named_by_its_position() {
    assert_eq!(found(eval_with("control", None)), []);
    let two = json!([
        { "cases": ["a"], "kind": "generated" },
        { "cases": ["b"], "kind": "argued" },
    ]);
    let file = eval_with("control", Some(two));
    assert_eq!(fields(file), ["eval.planted-text.control.2.argument"]);
}

#[test]
fn controls_that_are_not_a_list_of_tables_are_one_problem() {
    for value in [json!("argued"), json!({ "kind": "argued" }), json!(["*"])] {
        let said = "`control` is not a list of tables. Start each one with [[eval.control]] on a line of its own.";
        let expected = [("eval.planted-text.control".to_string(), said.to_string())];
        assert_eq!(found(eval_with("control", Some(value))), expected);
    }
}
