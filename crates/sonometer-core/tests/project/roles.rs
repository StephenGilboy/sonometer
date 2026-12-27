//! `[eval.roles.<role>]` and `[eval.judge]`: the models an eval needs, and
//! what a judge is tested with.

use super::{
    Row, TEXT, UNKNOWN, assert_eval_rows, assert_rows, changed, check, definitions, eval_with,
    evals, example, fields, found, text_and,
};
use serde_json::{Value, json};
use sonometer_core::catalogue::{Role, Scorer};

fn role() -> Value {
    json!({ "provider": "example", "model": "model-b", "input_tokens": 1, "output_tokens": 0 })
}

fn needs(role: &str) -> String {
    format!(
        "Write [eval.roles.{role}] on a line of its own, with `provider`, `model`, `input_tokens` and `output_tokens` below it."
    )
}

fn problem(field: &str, said: String) -> (String, String) {
    (format!("eval.planted-text.{field}"), said)
}

/// The example with its assertion scored by the repository's own scorer.
fn scored_by(scorer: &str) -> Value {
    let own = json!({ "use": "own", "scorer": scorer });
    eval_with("assertions.line-absent", Some(own))
}

#[test]
fn a_fault_in_a_role_is_one_problem_that_says_what_to_write() {
    let tokens = |path, needs| Row {
        path,
        required: true,
        needs,
        refused: vec![
            (json!("2400"), "is not a number without quotes"),
            (json!(0.5), "is not a whole number"),
            (json!(-1), "is less than 0"),
        ],
        accepted: vec![json!(0), json!(2400.0)],
    };
    for name in Role::NAMES {
        let rows = vec![
            Row {
                path: "provider",
                required: true,
                needs: "Write the name of the model's provider.",
                refused: text_and(vec![]),
                accepted: vec![json!("example")],
            },
            Row {
                path: "model",
                required: true,
                needs: "Write the provider's own id for the model.",
                refused: text_and(vec![]),
                // No price names this one, which is not a fault.
                accepted: vec![json!("model-z"), json!("org/model-4.1")],
            },
            tokens(
                "input_tokens",
                "Write how many tokens this role reads in one trial, 0 or more.",
            ),
            tokens(
                "output_tokens",
                "Write how many tokens this role writes in one trial, 0 or more.",
            ),
        ];
        let file = eval_with(&format!("roles.{name}"), Some(role()));
        let at = format!("eval.0.roles.{name}.");
        let named = format!("eval.planted-text.roles.{name}.");
        assert_rows(&file, &at, &named, rows);
        let unknown = changed(file, &format!("{at}colour"), Some(json!(1)));
        assert_eq!(
            found(unknown),
            [(format!("{named}colour"), UNKNOWN.to_string())]
        );
    }
}

#[test]
fn the_target_is_always_required() {
    let missing = format!("`target` is missing. {}", needs("target"));
    for (path, value) in [
        ("roles.target", None),
        ("roles", None),
        ("roles", Some(json!({}))),
    ] {
        let expected = [problem("roles.target", missing.clone())];
        assert_eq!(found(eval_with(path, value)), expected);
    }
}

#[test]
fn a_text_in_place_of_a_role_or_of_all_of_them_is_one_problem() {
    for name in Role::NAMES {
        let file = eval_with(&format!("roles.{name}"), Some(json!("model-a")));
        let said = format!("`{name}` is not a table. {}", needs(name));
        assert_eq!(found(file), [problem(&format!("roles.{name}"), said)]);
    }
    let said = format!("`roles` is not a table. {}", needs("target"));
    let file = eval_with("roles", Some(json!("model-a")));
    assert_eq!(found(file), [problem("roles", said)]);
}

#[test]
fn a_judge_is_required_when_a_judge_scores_a_selected_assertion() {
    let missing = "`judge` is missing. Write [eval.roles.judge] with `provider`, `model`, `input_tokens` and `output_tokens`, because a judge scores an assertion this eval selects.";
    let graded = json!({
        "use": "model_graded", "question": "Is it?", "verdicts": ["a", "b"], "pass_verdicts": ["a"],
    });
    let entries = [
        (json!({ "use": "own", "scorer": "judge" }), true),
        (graded.clone(), true),
        (json!({ "use": "own", "scorer": "code" }), false),
        (json!({ "use": "own", "scorer": "person" }), false),
    ];
    for (entry, judged) in entries {
        let file = eval_with("assertions.line-absent", Some(entry.clone()));
        let expected = judged.then(|| problem("roles.judge", missing.into()));
        assert_eq!(found(file.clone()), Vec::from_iter(expected));
        let file = changed(file, "eval.0.roles.judge", Some(role()));
        assert_eq!(found(file.clone()), []);
        // A validation set says nothing about whether a judge is there.
        let tested = changed(
            file,
            "eval.0.judge",
            Some(json!({ "validation_set": "a.json" })),
        );
        let tested = changed(tested, "eval.0.roles.judge", None);
        let expected = judged.then(|| "eval.planted-text.roles.judge".to_string());
        assert_eq!(fields(tested), Vec::from_iter(expected));
        // One that isn't selected needs none.
        assert_eq!(found(eval_with("assertions.other", Some(entry))), []);
    }
    // One judged assertion among several is enough, wherever it stands.
    let mut file = eval_with("assertions.other", Some(graded));
    for both in [["other", "line-absent"], ["line-absent", "other"]] {
        file = changed(file, "eval.0.cases.select.assertions", Some(json!(both)));
        let expected = [problem("roles.judge", missing.into())];
        assert_eq!(found(file.clone()), expected);
    }
    let neither = changed(file, "eval.0.roles", None);
    let expected = [
        "eval.planted-text.roles.target",
        "eval.planted-text.roles.judge",
    ];
    assert_eq!(fields(neither), expected);
}

#[test]
fn a_faulty_scorer_or_selection_does_not_ask_for_a_judge() {
    assert_eq!(
        fields(scored_by("juge")),
        ["eval.planted-text.assertions.line-absent.scorer"]
    );
    // The scorer that a catalogue assertion wrongly names is not its scorer.
    let refused = "eval.planted-text.assertions.line-absent.scorer";
    for (used, expected) in [("not_contains", vec![refused]), ("contians", vec![])] {
        let inputs = json!({ "text": "case:planted" });
        let entry = json!({ "use": used, "scorer": "judge", "inputs": inputs });
        let file = eval_with("assertions.line-absent", Some(entry));
        assert_eq!(fields(file), expected);
    }
    let file = changed(scored_by("judge"), "eval.0.cases.select.assertions", None);
    assert_eq!(fields(file), ["eval.planted-text.cases.select.assertions"]);
}

#[test]
fn a_finding_on_a_role_or_on_the_judge_names_the_eval_in_full() {
    let file = eval_with("roles.target", None);
    let file = changed(file, "eval.0.roles.attacker", Some(json!("model-a")));
    let file = changed(file, "eval.0.judge", Some(json!({ "validation_set": 7 })));
    let expected = ["roles.target", "roles.attacker", "judge.validation_set"].map(|field| {
        let eval = "the-chat/planted-text".to_string();
        (Some(eval), format!("eval.planted-text.{field}"))
    });
    assert_eq!(evals(check(definitions("the-chat.toml", file))), expected);
}

#[test]
fn a_role_that_does_not_exist_is_an_unknown_field() {
    let file = eval_with("roles.referee", Some(role()));
    let file = changed(file, "eval.0.roles.judge", Some(json!({})));
    let expected = [
        "judge.provider",
        "judge.model",
        "judge.input_tokens",
        "judge.output_tokens",
        "referee",
    ];
    let expected = expected.map(|it| format!("eval.planted-text.roles.{it}"));
    assert_eq!(fields(file.clone()), expected);
    assert_eq!(found(file)[4].1, UNKNOWN);
}

#[test]
fn a_validation_set_is_a_path_or_a_private_set_with_a_name() {
    let no_name = "is a private set with no name";
    let row = Row {
        path: "judge.validation_set",
        required: false,
        needs: "Write the path of the validation set, starting from the repository's root, or `private:` and the name of a private one.",
        refused: text_and(vec![
            (json!("private:"), no_name),
            (json!("private: "), no_name),
            (
                json!("/a.json"),
                "does not start from the repository's root",
            ),
            (json!("../a.json"), "leads outside the repository"),
        ]),
        accepted: vec![json!("evals/validation.json")],
    };
    let judge = json!({ "validation_set": "a.json" });
    let file = eval_with("judge", Some(judge));
    assert_rows(&file, "eval.0.", "eval.planted-text.", vec![row]);
}

#[test]
fn a_judge_with_no_validation_set_is_no_problem_here() {
    for scorer in Scorer::NAMES {
        let file = changed(scored_by(scorer), "eval.0.roles.judge", Some(role()));
        assert_eq!(found(file.clone()), []);
        assert_eq!(found(changed(file, "eval.0.judge", Some(json!({})))), []);
    }
}

#[test]
fn a_text_in_place_of_the_judges_table_and_an_unknown_field_in_it_are_problems() {
    let needs = "Write [eval.judge] on a line of its own, with `validation_set` below it.";
    let row = Row {
        path: "judge",
        required: false,
        needs,
        refused: vec![
            (json!("a.json"), "is not a table"),
            (json!(7), "is not a table"),
        ],
        accepted: vec![],
    };
    assert_eval_rows(vec![row]);
    let file = changed(
        example(),
        "eval.0.judge",
        Some(json!({ "colour": 1, "validation_set": 7 })),
    );
    let found = found(file);
    let fields: Vec<_> = found.iter().map(|(field, _)| field.as_str()).collect();
    let expected = [
        "eval.planted-text.judge.validation_set",
        "eval.planted-text.judge.colour",
    ];
    assert_eq!(fields, expected);
    assert!(found[0].1.contains(TEXT));
    assert_eq!(found[1].1, UNKNOWN);
}
