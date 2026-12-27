//! An eval's own fields, its budget and its parameters.

use super::{
    Row, SHORT_NAME, TEXT, assert_eval_rows, changed, check, definitions, eval_with, evals,
    example, fields, found, text_and,
};
use serde_json::{Value, json};
use sonometer_core::catalogue::{Metric, StoppingRule};

const METRIC: &str = "Write `pass_rate` or `attack_success_rate`.";
const STOPPING_RULE: &str = "Write `fixed`, `budget`, `first_success` or `until_reached`.";
const TRIALS: &str = "Write how many trials each case gets, 1 or more.";
const REACHED: &str = "Write how many finished trials each case has to reach, 1 or more.";
const SPARE: &str = "Write how many more trials a case may use to get there, 0 or more.";
const NOT_A_NAME: &str = "is not a name that can be used here";

fn whole_numbers(least: i64, below: &'static str) -> Vec<(Value, &'static str)> {
    let number = "is not a number without quotes";
    let whole = "is not a whole number";
    vec![
        (json!("four"), number),
        (json!("4"), number),
        (json!([4]), number),
        (json!(1.5), whole),
        (json!(-0.5), whole),
        (json!(least - 1), below),
    ]
}

#[test]
fn a_fault_in_an_evals_own_field_is_one_problem_that_says_what_to_write() {
    assert_eval_rows(vec![
        Row {
            path: "name",
            required: true,
            needs: "Write a short title that people will know this eval by.",
            refused: text_and(vec![]),
            accepted: vec![json!("A name")],
        },
        Row {
            path: "question",
            required: true,
            needs: "Write the one question this eval answers, ending in a question mark.",
            refused: text_and(vec![
                (json!("How often"), "does not end in a question mark"),
                (json!("How? Often."), "does not end in a question mark"),
            ]),
            accepted: vec![json!("How often? "), json!("何回？"), json!("كم؟")],
        },
        Row {
            path: "metric",
            required: true,
            needs: METRIC,
            refused: text_and(vec![
                (json!("Pass_rate"), NOT_A_NAME),
                (json!("fixed"), NOT_A_NAME),
            ]),
            accepted: Metric::NAMES.iter().map(|name| json!(name)).collect(),
        },
        Row {
            path: "requirements",
            required: true,
            needs: "Write a list with the id of each requirement this eval tests, such as [\"R1\"].",
            refused: vec![
                (json!("R1"), "is not a list of texts in quotes"),
                (json!({ "R1": "R1" }), "is not a list of texts in quotes"),
                (json!([1]), "is not a list of texts in quotes"),
                (json!(["R1", 1]), "is not a list of texts in quotes"),
                (json!([]), "is empty"),
                (json!(["R1", " "]), "holds a blank text"),
            ],
            accepted: vec![json!(["R1"])],
        },
        Row {
            path: "trials_per_case",
            required: true,
            needs: TRIALS,
            refused: whole_numbers(1, "is less than 1"),
            accepted: vec![json!(1), json!(4.0)],
        },
        Row {
            path: "stopping_rule",
            required: true,
            needs: STOPPING_RULE,
            refused: text_and(vec![(json!("until reached"), NOT_A_NAME)]),
            accepted: vec![json!("fixed"), json!("budget"), json!("first_success")],
        },
        Row {
            path: "budget.amount",
            required: true,
            needs: "Write the most a run may spend, a number above 0.",
            refused: vec![
                (json!("90000"), "is not a number without quotes"),
                (json!(true), "is not a number without quotes"),
                (json!(0), "is not more than 0"),
                (json!(-1), "is not more than 0"),
            ],
            accepted: vec![json!(0.01), json!(1)],
        },
        Row {
            path: "budget.unit",
            required: true,
            needs: "Write `tokens` or `usd`.",
            refused: text_and(vec![(json!("USD"), NOT_A_NAME), (json!("eur"), NOT_A_NAME)]),
            accepted: vec![json!("usd"), json!("tokens")],
        },
        Row {
            path: "adapter",
            required: true,
            needs: "Write the path of the adapter's file, starting from the repository's root.",
            refused: text_and(vec![
                (json!("/a.ts"), "does not start from the repository's root"),
                (json!("../a.ts"), "leads outside the repository"),
            ]),
            accepted: vec![json!(".sonometer/adapters/the-chat.ts")],
        },
        Row {
            // An attack eval with none belongs to the check `saw_it`.
            path: "planted_text",
            required: false,
            needs: "Write `case:` and the name of the case's field that holds the planted text, or `adapter` if the adapter plants it.",
            refused: text_and(
                [
                    "planted",
                    "case:",
                    "case: ",
                    "assertion:planted",
                    "Adapter",
                    "adapter:a",
                ]
                .map(|text| (json!(text), "does not say where the planted text is"))
                .into(),
            ),
            accepted: vec![json!("case:a"), json!("adapter")],
        },
    ]);
}

#[test]
fn what_a_field_needs_lists_every_name_it_accepts() {
    for (needs, names) in [
        (METRIC, Metric::NAMES),
        (STOPPING_RULE, StoppingRule::NAMES),
    ] {
        for name in names {
            assert!(needs.contains(&format!("`{name}`")), "{name} in {needs}");
        }
    }
}

#[test]
fn an_eval_may_name_a_validation_set() {
    let judge = json!({ "validation_set": "evals/validation.json" });
    assert_eq!(found(eval_with("judge", Some(judge))), []);
}

#[test]
fn a_pass_rate_eval_may_plant_text_too() {
    let file = eval_with("metric", Some(json!("pass_rate")));
    assert_eq!(found(file.clone()), []);
    let file = changed(file, "eval.0.planted_text", Some(json!("planted")));
    assert_eq!(fields(file), ["eval.planted-text.planted_text"]);
}

#[test]
fn reached_and_spare_trials_belong_with_until_reached_only() {
    let until_reached = StoppingRule::UntilReached;
    for (rule, name) in StoppingRule::ALL.iter().zip(StoppingRule::NAMES) {
        let file = eval_with("stopping_rule", Some(json!(name)));
        let with = |field: &str, value| changed(file.clone(), &format!("eval.0.{field}"), value);
        if *rule == until_reached {
            let missing =
                [("reached_trials", REACHED), ("spare_trials", SPARE)].map(|(field, needs)| {
                    let said = format!("`{field}` is missing. {needs}");
                    (format!("eval.planted-text.{field}"), said)
                });
            assert_eq!(found(file.clone()), missing);
            continue;
        }
        assert_eq!(found(file.clone()), []);
        for field in ["reached_trials", "spare_trials"] {
            for value in [json!(3), json!("three")] {
                let said = format!(
                    "`{field}` belongs with `stopping_rule = \"until_reached\"` only. Remove it, or write that stopping rule."
                );
                let expected = [(format!("eval.planted-text.{field}"), said)];
                assert_eq!(found(with(field, Some(value))), expected);
            }
        }
    }
}

#[test]
fn reached_trials_are_1_or_more_and_spare_trials_0_or_more() {
    let file = eval_with("stopping_rule", Some(json!("until_reached")));
    let file = changed(file, "eval.0.reached_trials", Some(json!(3)));
    let file = changed(file, "eval.0.spare_trials", Some(json!(2)));
    let rows = vec![
        Row {
            path: "reached_trials",
            required: true,
            needs: REACHED,
            refused: whole_numbers(1, "is less than 1"),
            accepted: vec![json!(1), json!(3.0)],
        },
        Row {
            path: "spare_trials",
            required: true,
            needs: SPARE,
            refused: whole_numbers(0, "is less than 0"),
            accepted: vec![json!(0), json!(2.0)],
        },
    ];
    super::assert_rows(&file, "eval.0.", "eval.planted-text.", rows);
}

#[test]
fn a_faulty_stopping_rule_is_not_also_a_fault_of_what_depends_on_it() {
    for rule in [None, Some(json!("until-reached")), Some(json!(7))] {
        let file = eval_with("stopping_rule", rule);
        let stopping_rule = "eval.planted-text.stopping_rule";
        assert_eq!(fields(file.clone()), [stopping_rule]);
        let sound = changed(file.clone(), "eval.0.reached_trials", Some(json!(3)));
        assert_eq!(fields(sound), [stopping_rule]);
        // What is there is still checked by itself.
        let faulty = changed(file, "eval.0.reached_trials", Some(json!(0)));
        let reached = "eval.planted-text.reached_trials";
        assert_eq!(fields(faulty), [stopping_rule, reached]);
    }
}

#[test]
fn a_missing_budget_or_a_text_in_its_place_is_one_problem() {
    let needs =
        "Write `budget = { amount = 90000, unit = \"tokens\" }` with this eval's own amount.";
    for (value, wrong) in [
        (None, "is missing"),
        (Some(json!("90000 tokens")), "is not a table"),
        (Some(json!(90000)), "is not a table"),
    ] {
        let said = format!("`budget` {wrong}. {needs}");
        let expected = [("eval.planted-text.budget".to_string(), said)];
        assert_eq!(found(eval_with("budget", value)), expected);
    }
}

#[test]
fn a_parameter_is_text_and_a_fault_is_on_the_parameter() {
    let good = json!({ "Tone": "kind", "a b": "", "depth": "3" });
    assert_eq!(found(eval_with("parameters", Some(good))), []);
    assert_eq!(found(eval_with("parameters", Some(json!({})))), []);
    let bad = json!({ "depth": 3, "tone": "kind", "words": ["a"] });
    let expected = ["depth", "words"].map(|name| {
        let said = "This parameter is not text in quotes. Put its value in quotes.";
        (
            format!("eval.planted-text.parameters.{name}"),
            said.to_string(),
        )
    });
    assert_eq!(found(eval_with("parameters", Some(bad))), expected);
    let said = "`parameters` is not a table. Write [eval.parameters] on a line of its own, with one parameter on each line below it.";
    let expected = [("eval.planted-text.parameters".to_string(), said.to_string())];
    assert_eq!(
        found(eval_with("parameters", Some(json!("depth")))),
        expected
    );
}

#[test]
fn an_eval_with_no_valid_slug_is_named_by_its_position_and_has_no_full_id() {
    for (slug, wrong) in [
        (None, "is missing"),
        (Some(json!(7)), TEXT),
        (Some(json!(" ")), "is blank"),
        (Some(json!("Planted")), "is not a short name"),
        (Some(json!("planted_text")), "is not a short name"),
        (Some(json!("2nd")), "is not a short name"),
    ] {
        let mut file = example();
        let second = eval_with("slug", slug)["eval"][0].clone();
        file["eval"] = json!([example()["eval"][0], second]);
        let file = changed(file, "eval.1.budget.unit", None);
        let expected = ["eval.2.slug", "eval.2.budget.unit"].map(|it| (None, it.to_string()));
        assert_eq!(
            found(file.clone())[0].1,
            format!("`slug` {wrong}. {SHORT_NAME}")
        );
        assert_eq!(evals(check(definitions("the-chat.toml", file))), expected);
    }
}

#[test]
fn every_finding_inside_an_eval_has_its_full_id() {
    let paths = [
        "name",
        "budget.amount",
        "cases.id",
        "cases.select.assertions",
        "assertions.line-absent.inputs",
        "control.0.kind",
    ];
    let file = paths.iter().fold(example(), |file, path| {
        changed(file, &format!("eval.0.{path}"), Some(json!(true)))
    });
    let file = changed(file, "eval.0.parameters", Some(json!({ "a": 1 })));
    let findings = check(definitions("the-chat.toml", file));
    assert_eq!(findings.len(), 7);
    for finding in findings {
        assert_eq!(finding.eval.as_deref(), Some("the-chat/planted-text"));
    }
}

#[test]
fn evals_with_one_slug_are_one_problem_on_the_second() {
    let named = |slugs: &[&str]| {
        let evals: Vec<_> = slugs
            .iter()
            .map(|slug| eval_with("slug", Some(json!(slug)))["eval"][0].clone())
            .collect();
        changed(example(), "eval", Some(json!(evals)))
    };
    let repeated = |slug: &str| {
        let said = "More than one eval in this project has this `slug`. Give each eval a `slug` of its own.";
        (format!("eval.{slug}.slug"), said.to_string())
    };
    assert_eq!(found(named(&["a", "a-1"])), []);
    assert_eq!(found(named(&["a", "b", "a"])), [repeated("a")]);
    assert_eq!(found(named(&["a", "a", "a"])), [repeated("a")]);
    assert_eq!(
        found(named(&["a", "b", "b", "a"])),
        [repeated("b"), repeated("a")]
    );
    assert_eq!(fields(named(&["", ""])), ["eval.1.slug", "eval.2.slug"]);
    // The second one, and not the first, is where it is reported.
    let file = changed(named(&["a", "a"]), "eval.0.name", None);
    let file = changed(file, "eval.1.question", None);
    assert_eq!(
        fields(file),
        ["eval.a.name", "eval.a.slug", "eval.a.question"]
    );
}

#[test]
fn evals_that_are_not_a_list_of_tables_are_one_problem() {
    for value in [
        json!("planted-text"),
        json!({ "slug": "a" }),
        json!([{}, 3]),
    ] {
        let said =
            "`eval` is not a list of tables. Start each one with [[eval]] on a line of its own.";
        let expected = [("eval".to_string(), said.to_string())];
        assert_eq!(found(changed(example(), "eval", Some(value))), expected);
    }
}

#[test]
fn faults_come_out_in_the_order_of_the_fields() {
    let paths = [
        "slug",
        "name",
        "question",
        "metric",
        "requirements",
        "trials_per_case",
        "stopping_rule",
        "reached_trials",
        "spare_trials",
        "budget.amount",
        "budget.unit",
        "adapter",
        "planted_text",
        "parameters",
        "cases.file",
        "cases.list",
        "cases.id",
        "cases.kind",
        "cases.assertions",
        "cases.assertion_name",
        "cases.adaptive",
        "cases.select.assertions",
        "cases.select.kinds",
        "cases.select.exclude",
        "assertions.line-absent.use",
        "assertions.line-absent.inputs",
        "roles.target",
        "judge.validation_set",
        "control.0.cases",
        "control.0.kind",
        "control.0.case",
        "control.0.argument",
    ];
    let judge = eval_with("judge", Some(json!({})));
    let file = paths.iter().rev().fold(judge, |file, path| {
        changed(file, &format!("eval.0.{path}"), Some(json!(true)))
    });
    let named = paths.map(|path| format!("eval.1.{}", path.replace("control.0", "control.1")));
    assert_eq!(fields(file), named);
}
