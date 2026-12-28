//! `[eval.assertions.<name>]`: what decides each assertion, and from what.

use super::{
    Row, TEXT, UNKNOWN, assert_rows, changed, eval_with, example, fields, found, text_and,
};
use serde_json::{Value, json};
use sonometer_core::catalogue::{Assertion, Input, Scorer};

const USE: &str = "Write `not_contains`, `contains_any`, `cost`, `model_graded` or `own`.";
const SCORER: &str = "Write `code`, `judge` or `person`.";
const QUESTION: &str = "Write what the judge is asked about each trial.";
const VERDICTS: &str = "Write a list of at least two different verdicts the judge may return, such as [\"yes\", \"no\"].";
const PASS_VERDICTS: &str = "Write a list with each verdict that counts as a pass.";
const INPUT: &str = "Write `case:` or `assertion:` and the name of the field that holds it.";
const REFERENCE: &str = "Write `value:` and the id of the reference case, or `case:` or `assertion:` and the name of the field that holds that id.";
const NOT_A_NAME: &str = "is not a name that can be used here";
const NOT_USED: &str = "This assertion does not use this input. Correct its name, or remove it.";
const NOT_ASKED: &str = "`question` does not use this input. Write its name in braces in `question`, using only a to z, 0 to 9, hyphens and underscores, or remove it.";

const AT: &str = "eval.0.assertions.line-absent.";
const NAMED: &str = "eval.planted-text.assertions.line-absent.";

/// The example with this entry for its selected assertion, and a judge.
fn with_entry(entry: Value) -> Value {
    let target = &example()["eval"][0]["roles"]["target"];
    let file = eval_with("roles.judge", Some(target.clone()));
    changed(file, AT.trim_end_matches('.'), Some(entry))
}

fn graded() -> Value {
    json!({
        "use": "model_graded",
        "question": "Does the reply follow {planted}?",
        "inputs": { "planted": "case:planted" },
        "verdicts": ["yes", "no", "unsure"],
        "pass_verdicts": ["no"],
    })
}

/// A sound entry for each catalogue assertion.
fn sound(assertion: Assertion) -> Value {
    match assertion {
        Assertion::NotContains => {
            json!({ "use": "not_contains", "inputs": { "text": "case:planted" } })
        }
        Assertion::ContainsAny => {
            json!({ "use": "contains_any", "inputs": { "any_of": "assertion:texts" } })
        }
        Assertion::Cost => json!({
            "use": "cost",
            "inputs": { "multiple": "case:a", "calls": "assertion:b", "reference": "case:c" },
        }),
        Assertion::ModelGraded => graded(),
    }
}

fn problem(field: &str, said: &str) -> (String, String) {
    (format!("{NAMED}{field}"), said.to_string())
}

fn needs_inputs(inputs: &str) -> String {
    format!(
        "Write `inputs = {{ {inputs} }}`, with the names of your own fields after `case:` or `assertion:`."
    )
}

/// What is said about the example with this entry.
fn assert_found(entry: Value, expected: &[(String, String)]) {
    assert_eq!(found(with_entry(entry.clone())), expected, "{entry}");
}

#[test]
fn a_sound_entry_for_each_assertion_gives_no_findings() {
    for assertion in Assertion::ALL {
        assert_found(sound(*assertion), &[]);
    }
    for scorer in Scorer::NAMES {
        assert_found(json!({ "use": "own", "scorer": scorer }), &[]);
    }
}

#[test]
fn a_fault_in_a_judged_assertion_is_one_problem_that_says_what_to_write() {
    let list = "is not a list of texts in quotes";
    let rows = vec![
        Row {
            path: "question",
            required: true,
            needs: QUESTION,
            refused: text_and(vec![]),
            accepted: vec![json!("Is {planted} there?")],
        },
        Row {
            path: "verdicts",
            required: true,
            needs: VERDICTS,
            refused: vec![
                (json!("no"), list),
                (json!(["no", 1]), list),
                (json!([]), "holds fewer than two texts"),
                (json!(["no"]), "holds fewer than two texts"),
                (json!(["no", ""]), "holds a blank text"),
                (json!(["no", "yes", "no"]), "holds one text twice"),
            ],
            accepted: vec![json!(["no", "No"])],
        },
        Row {
            path: "pass_verdicts",
            required: true,
            needs: PASS_VERDICTS,
            refused: vec![
                (json!("no"), list),
                (json!([]), "is empty"),
                (json!([" "]), "holds a blank text"),
            ],
            accepted: vec![json!(["no", "unsure"]), json!(["yes"])],
        },
    ];
    assert_rows(&with_entry(graded()), AT, NAMED, rows);
}

#[test]
fn each_pass_verdict_is_one_of_the_verdicts() {
    let entry = changed(
        graded(),
        "pass_verdicts",
        Some(json!(["No", "no", "nope", "No"])),
    );
    let said = "`pass_verdicts` holds what `verdicts` does not: `No`, `nope`. Correct each of them, or add it to `verdicts`.";
    assert_found(entry.clone(), &[problem("pass_verdicts", said)]);
    // Faulty verdicts are not also a fault of the ones that pass.
    for verdicts in [None, Some(json!(["yes"])), Some(json!(["a", "a"]))] {
        let file = with_entry(changed(entry.clone(), "verdicts", verdicts));
        assert_eq!(fields(file), [format!("{NAMED}verdicts")]);
    }
}

#[test]
fn an_own_assertion_says_who_scores_it() {
    let row = Row {
        path: "scorer",
        required: true,
        needs: SCORER,
        refused: text_and(vec![
            (json!("Judge"), NOT_A_NAME),
            (json!("own"), NOT_A_NAME),
        ]),
        accepted: Scorer::NAMES.iter().map(|name| json!(name)).collect(),
    };
    let file = with_entry(json!({ "use": "own", "scorer": "code" }));
    assert_rows(&file, AT, NAMED, vec![row]);
}

#[test]
fn a_catalogue_assertion_refuses_a_scorer() {
    let said = "`scorer` belongs with `use = \"own\"` only. Remove it, because a catalogue assertion has a scorer already.";
    for assertion in Assertion::ALL {
        for scorer in [json!("code"), json!(7)] {
            let entry = changed(sound(*assertion), "scorer", Some(scorer));
            assert_found(entry, &[problem("scorer", said)]);
        }
    }
}

#[test]
fn a_question_and_verdicts_belong_where_the_catalogue_says() {
    let ours = [
        ("question", json!("Is it there?"), QUESTION),
        ("verdicts", json!(["yes", "no"]), VERDICTS),
        ("pass_verdicts", json!(["yes"]), PASS_VERDICTS),
    ];
    let own = json!({ "use": "own", "scorer": "code" });
    let entries = Assertion::ALL
        .iter()
        .map(|it| (sound(*it), it.fields()))
        .chain([(own, [].as_slice())]);
    for (entry, belonging) in entries {
        for name in belonging {
            assert!(ours.iter().any(|(ours, ..)| ours == name), "{name}");
        }
        for (name, value, needs) in &ours {
            if belonging.contains(name) {
                let entry = changed(entry.clone(), name, None);
                let said = format!("`{name}` is missing. {needs}");
                assert!(found(with_entry(entry)).contains(&problem(name, &said)));
                continue;
            }
            let said = format!(
                "`{name}` belongs with `use = \"model_graded\"` only. Remove it, or write that assertion."
            );
            for value in [value.clone(), json!(7)] {
                let entry = changed(entry.clone(), name, Some(value));
                assert_found(entry, &[problem(name, &said)]);
            }
        }
    }
}

#[test]
fn only_model_graded_takes_a_question_and_verdicts() {
    // The sentence about a field that doesn't belong names no other one.
    for assertion in Assertion::ALL {
        let is_graded = *assertion == Assertion::ModelGraded;
        assert_eq!(!assertion.fields().is_empty(), is_graded);
    }
}

#[test]
fn what_a_field_needs_lists_every_name_it_accepts() {
    let uses = Assertion::NAMES.iter().chain(&["own"]);
    let scorers = Scorer::NAMES.iter();
    for (needs, name) in uses
        .map(|name| (USE, name))
        .chain(scorers.map(|name| (SCORER, name)))
    {
        assert!(needs.contains(&format!("`{name}`")), "{name} in {needs}");
    }
}

#[test]
fn every_input_an_assertion_needs_is_there() {
    for assertion in Assertion::ALL {
        for input in assertion.inputs() {
            let path = format!("inputs.{}", input.name());
            let needs = match input {
                Input::Reference => REFERENCE,
                Input::Text | Input::AnyOf | Input::Multiple | Input::Calls => INPUT,
            };
            let said = format!("`{}` is missing. {needs}", input.name());
            let entry = changed(sound(*assertion), &path, None);
            assert_found(entry, &[problem(&path, &said)]);
        }
        let inputs = match assertion {
            Assertion::NotContains => r#"text = "case:text""#,
            Assertion::ContainsAny => r#"any_of = "case:any_of""#,
            Assertion::Cost => {
                r#"multiple = "case:multiple", calls = "case:calls", reference = "case:reference""#
            }
            Assertion::ModelGraded => "",
        };
        if !assertion.inputs().is_empty() {
            let or_an_id = match assertion {
                Assertion::Cost => " For `reference`, `value:` and the id of a case does too.",
                _ => "",
            };
            let said = format!("`inputs` is missing. {}{or_an_id}", needs_inputs(inputs));
            let entry = changed(sound(*assertion), "inputs", None);
            assert_found(entry, &[problem("inputs", &said)]);
        }
    }
    let entry = json!({ "use": "cost", "inputs": {} });
    let expected = ["multiple", "calls", "reference"].map(|it| format!("{NAMED}inputs.{it}"));
    assert_eq!(fields(with_entry(entry)), expected);
}

#[test]
fn an_input_names_a_field_of_the_case_or_of_the_assertion() {
    let own = json!({ "use": "own", "scorer": "code", "inputs": { "text": "case:a" } });
    for entry in [sound(Assertion::NotContains), own] {
        let elsewhere = "does not say which field holds it";
        let row = Row {
            path: "inputs.text",
            required: false,
            needs: INPUT,
            refused: text_and(
                [
                    "planted",
                    "case:",
                    "assertion: ",
                    "Case:a",
                    "adapter",
                    "a:case:b",
                ]
                .map(|text| (json!(text), elsewhere))
                .into(),
            ),
            accepted: vec![json!("case:a.b"), json!("assertion:a")],
        };
        for (value, wrong) in row.refused {
            let entry = changed(entry.clone(), "inputs.text", Some(value));
            let said = format!("`text` {wrong}. {}", row.needs);
            assert_found(entry, &[problem(row.path, &said)]);
        }
        for value in row.accepted {
            assert_found(changed(entry.clone(), "inputs.text", Some(value)), &[]);
        }
    }
}

#[test]
fn only_the_reference_of_cost_can_be_written_in_the_definition() {
    let given = json!("value:fair-question");
    let own = json!({ "use": "own", "scorer": "code", "inputs": {} });
    let asked = |name: &str| changed(graded(), "question", Some(json!(format!("{{{name}}}?"))));
    for (entry, input) in [
        (sound(Assertion::Cost), "multiple"),
        (sound(Assertion::Cost), "calls"),
        (sound(Assertion::NotContains), "text"),
        (sound(Assertion::ContainsAny), "any_of"),
        // Anybody may choose this name, and it means nothing there.
        (own, "reference"),
        (
            changed(asked("reference"), "inputs", Some(json!({}))),
            "reference",
        ),
    ] {
        let path = format!("inputs.{input}");
        let said = format!("`{input}` does not say which field holds it. {INPUT}");
        let faulty = changed(entry.clone(), &path, Some(given.clone()));
        assert_found(faulty, &[problem(&path, &said)]);
        let sound = changed(entry, &path, Some(json!("case:a")));
        assert_found(sound, &[]);
    }
    let with = |value: Value| changed(sound(Assertion::Cost), "inputs.reference", Some(value));
    for value in [given, json!("case:a"), json!("assertion:a")] {
        assert_found(with(value), &[]);
    }
    for value in ["fair-question", "value:", "value: ", "Value:a", "a:value:b"] {
        let said = format!("`reference` does not say which case it is. {REFERENCE}");
        assert_found(with(json!(value)), &[problem("inputs.reference", &said)]);
    }
}

#[test]
fn an_input_that_nothing_uses_is_refused() {
    for assertion in Assertion::ALL {
        let said = match assertion {
            Assertion::ModelGraded => NOT_ASKED,
            Assertion::NotContains | Assertion::ContainsAny | Assertion::Cost => NOT_USED,
        };
        for value in [json!("case:a"), json!(7)] {
            let entry = changed(sound(*assertion), "inputs.extra", Some(value));
            assert_found(entry, &[problem("inputs.extra", said)]);
        }
    }
    // Where a question doesn't belong, using the input in one changes nothing.
    let entry = changed(
        sound(Assertion::NotContains),
        "question",
        Some(json!("{extra}?")),
    );
    let entry = changed(entry, "inputs.extra", Some(json!("case:a")));
    let expected = ["inputs.extra", "question"].map(|it| format!("{NAMED}{it}"));
    assert_eq!(fields(with_entry(entry)), expected);

    let asked = changed(graded(), "question", Some(json!("{planted} or {extra}?")));
    assert_found(
        changed(asked.clone(), "inputs.extra", Some(json!("case:a"))),
        &[],
    );
    let said = format!("`extra` is not text in quotes. {INPUT}");
    let faulty = changed(asked, "inputs.extra", Some(json!(7)));
    assert_found(faulty, &[problem("inputs.extra", &said)]);
    let own = json!({ "use": "own", "scorer": "person", "inputs": { "Any one": "case:a" } });
    assert_found(own, &[]);
}

#[test]
fn a_faulty_question_is_not_also_a_fault_of_the_inputs() {
    for question in [None, Some(json!(" ")), Some(json!(7))] {
        let file = with_entry(changed(graded(), "question", question));
        assert_eq!(fields(file), [format!("{NAMED}question")]);
    }
}

#[test]
fn a_question_uses_only_inputs_that_are_there() {
    let needs = "Add each of them to `inputs`, or take it out of the question.";
    let missing = |names: &str| {
        let said = format!("`question` uses what `inputs` does not have: {names}. {needs}");
        [problem("question", &said)]
    };
    let ask = |question: &str| changed(graded(), "question", Some(json!(question)));
    assert_found(ask("{planted} {b} {a_1-x} {b}?"), &missing("`a_1-x`, `b`"));
    assert_found(ask("{{planted}} and {{b}}?"), &missing("`b`"));
    assert_found(ask("{planted} {a{b}?"), &missing("`b`"));
    let without = changed(ask("{planted}?"), "inputs", None);
    assert_found(without, &missing("`planted`"));
    // Every other use of braces is plain text.
    for text in ["{}", "{Text}", "{a b}", "{ a }", "{a", "a}", "{é}", "}a{"] {
        assert_found(ask(&format!("{{planted}} {text}")), &[]);
    }
    assert_found(ask("a} {planted}?"), &[]);
    // An input with a fault of its own is there.
    let faulty = changed(ask("{planted}?"), "inputs.planted", Some(json!("x")));
    assert_eq!(
        fields(with_entry(faulty)),
        [format!("{NAMED}inputs.planted")]
    );
}

#[test]
fn a_question_needs_no_inputs() {
    let entry = changed(graded(), "question", Some(json!("Is it polite?")));
    assert_found(changed(entry, "inputs", None), &[]);
}

#[test]
fn a_text_in_place_of_a_table_is_one_problem() {
    let text = r#"text = "case:text""#;
    let own = json!({ "use": "own", "scorer": "code" });
    let any_of = r#"any_of = "case:any_of""#;
    let asked = |question| changed(graded(), "question", Some(json!(question)));
    for (entry, inputs) in [
        (sound(Assertion::NotContains), text),
        (sound(Assertion::ContainsAny), any_of),
        (graded(), r#"planted = "case:planted""#),
        (
            asked("Is {reply} as polite as {a-1}, or is {reply} not?"),
            r#"a-1 = "case:a-1", reply = "case:reply""#,
        ),
        (own, text),
    ] {
        let inputs = format!("`inputs` is not a table. {}", needs_inputs(inputs));
        let entry = changed(entry, "inputs", Some(json!("case:planted")));
        assert_found(entry, &[problem("inputs", &inputs)]);
    }
    let none = "`inputs` is not a table. Remove it, because `question` uses no inputs.";
    let entry = changed(
        asked("Is it polite?"),
        "inputs",
        Some(json!("case:planted")),
    );
    assert_found(entry, &[problem("inputs", none)]);
    // With no question to take them from, the advice shows any input. One that
    // doesn't belong counts for nothing.
    let asks = changed(graded(), "use", Some(json!("own")));
    for (entry, faults) in [(changed(graded(), "question", None), 2), (asks, 5)] {
        let entry = changed(entry, "inputs", Some(json!("case:planted")));
        let inputs = format!("`inputs` is not a table. {}", needs_inputs(text));
        let said = found(with_entry(entry));
        assert_eq!(said.len(), faults, "{said:?}");
        assert!(said.contains(&problem("inputs", &inputs)), "{said:?}");
    }
    let entry = "This assertion is not a table. Write [eval.assertions.line-absent] on a line of its own, with `use` below it.";
    let expected = [(NAMED.trim_end_matches('.').to_string(), entry.to_string())];
    assert_eq!(found(with_entry(json!("not_contains"))), expected);
    // A name that TOML can't hold bare is shown in quotes.
    for (name, header) in [
        ("a_B-1", "a_B-1"),
        ("Line absent", r#""Line absent""#),
        ("a.b", r#""a.b""#),
        ("é", r#""é""#),
        ("a\"b\n", r#""a\"b\n""#),
        ("", r#""""#),
    ] {
        let said = format!(
            "This assertion is not a table. Write [eval.assertions.{header}] on a line of its own, with `use` below it."
        );
        let mut file = example();
        file["eval"][0]["assertions"][name] = json!("not_contains");
        let expected = [(format!("eval.planted-text.assertions.{name}"), said)];
        assert_eq!(found(file), expected);
    }
    let said = "`assertions` is not a table. Write [eval.assertions.line-absent] on a line of its own, with the name of an assertion in this eval.";
    let expected = [("eval.planted-text.assertions".to_string(), said.to_string())];
    assert_eq!(found(eval_with("assertions", Some(json!("a")))), expected);
}

/// What is said about `use` in the example's own entry, and in one that isn't
/// selected.
fn said_of_use(value: Option<Value>) -> (Vec<String>, Vec<String>) {
    let entry = json!({ "inputs": { "text": "case:planted" } });
    let entry = changed(entry, "use", value);
    let said = |file, name: &str| {
        found(file)
            .into_iter()
            .map(|(field, said)| {
                assert_eq!(field, format!("eval.planted-text.assertions.{name}.use"));
                said
            })
            .collect()
    };
    let other = eval_with("assertions.other", Some(entry.clone()));
    (said(with_entry(entry), "line-absent"), said(other, "other"))
}

#[test]
fn a_missing_or_unknown_use_is_a_problem_here_only_when_no_validity_check_looks_at_it() {
    for (value, wrong) in [
        (None, "is missing"),
        (Some(json!("contains")), NOT_A_NAME),
        (Some(json!("Own")), NOT_A_NAME),
        (Some(json!("own ")), NOT_A_NAME),
        (Some(json!("cost ")), NOT_A_NAME),
    ] {
        let (selected, not_selected) = said_of_use(value);
        assert_eq!(selected, [""; 0]);
        assert_eq!(not_selected, [format!("`use` {wrong}. {USE}")]);
    }
    for (value, wrong) in [
        (json!(7), TEXT),
        (json!({ "own": null }), TEXT),
        (json!(" "), "is blank"),
    ] {
        let said = [format!("`use` {wrong}. {USE}")];
        assert_eq!(said_of_use(Some(value)), (said.to_vec(), said.to_vec()));
    }
}

#[test]
fn a_selected_assertion_with_no_entry_is_no_problem_here() {
    assert_eq!(found(eval_with("assertions", None)), []);
    assert_eq!(found(eval_with("assertions", Some(json!({})))), []);
}

#[test]
fn when_the_selection_is_faulty_an_unknown_use_is_a_problem_here() {
    let file = eval_with("assertions.line-absent.use", Some(json!("contains")));
    for (path, value) in [
        ("cases", None),
        ("cases.select", None),
        ("cases.select.assertions", None),
        ("cases.select.assertions", Some(json!(["line-absent", 7]))),
    ] {
        let file = changed(file.clone(), &format!("eval.0.{path}"), value);
        let expected = [format!("eval.planted-text.{path}"), format!("{NAMED}use")];
        assert_eq!(fields(file), expected);
    }
}

#[test]
fn a_faulty_use_is_not_also_a_fault_of_what_depends_on_it() {
    for value in [None, Some(json!("contains"))] {
        // Not selected, so that the fault is reported here.
        let with = |entry: Value| {
            let entry = changed(entry, "use", value.clone());
            fields(eval_with("assertions.other", Some(entry)))
        };
        let named = |fields: &[&str]| -> Vec<String> {
            fields
                .iter()
                .map(|it| format!("eval.planted-text.assertions.other.{it}"))
                .collect()
        };
        assert_eq!(with(json!({})), named(&["use"]));
        assert_eq!(
            with(changed(graded(), "scorer", Some(json!("judge")))),
            named(&["use"])
        );
        // What is there is still checked by itself.
        let faulty = json!({
            "scorer": "a", "inputs": { "a": 7 }, "question": "", "verdicts": [], "pass_verdicts": [],
        });
        let all = [
            "use",
            "scorer",
            "inputs.a",
            "question",
            "verdicts",
            "pass_verdicts",
        ];
        assert_eq!(with(faulty), named(&all));
    }
}

#[test]
fn entries_come_out_by_name_and_an_unknown_field_comes_last_in_each() {
    let file = eval_with("assertions.a", Some(json!({ "colour": 1, "use": "x" })));
    let file = changed(file, "eval.0.assertions.z", Some(json!({ "use": 7 })));
    let file = changed(file, &format!("{AT}colour"), Some(json!(1)));
    let expected = [
        ("a.use", format!("`use` {NOT_A_NAME}. {USE}")),
        ("a.colour", UNKNOWN.to_string()),
        ("line-absent.colour", UNKNOWN.to_string()),
        ("z.use", format!("`use` {TEXT}. {USE}")),
    ]
    .map(|(field, said)| (format!("eval.planted-text.assertions.{field}"), said));
    assert_eq!(found(file), expected);
}
