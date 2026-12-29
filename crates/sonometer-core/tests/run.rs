//! Whether a run may start.

mod harbour_desk;
mod terms;
mod the_chat;

use harbour_desk::{
    ADAPTER, CASES, cases, changed, definitions, eval_with, files, parsed, sonometer,
};
use serde_json::{Value, json};
use sonometer_core::finding::{Finding, State};
use sonometer_core::repository::{Blocked, DataFile, Definitions, Folder, SourceFile};
use sonometer_core::run::{MayStart, Wanted, kept_in_git, may_start};
use std::collections::BTreeMap;
use terms::assert_plain;

const EVAL: &str = "the-chat/planted-text";
const SET: &str = "evals/replies.json";

type Changes<'a> = &'a [(&'a str, Value)];

fn wanted(models: &[&str]) -> Wanted {
    Wanted {
        eval: EVAL.into(),
        script: "comply".into(),
        models: models.iter().map(ToString::to_string).collect(),
    }
}

/// The answer about these definitions and files, with every sentence of a
/// refusal seen to be a plain one.
fn asked(root: Definitions, files: &BTreeMap<String, DataFile>, wanted: &Wanted) -> MayStart {
    let answer = may_start(&Folder::Open(root), files, wanted);
    if let MayStart::Refused(sentences) = &answer {
        assert!(!sentences.is_empty());
        for sentence in sentences {
            assert!(sentence.ends_with('.'), "{sentence}");
            assert_plain(sentence);
        }
    }
    answer
}

fn found() -> BTreeMap<String, DataFile> {
    files(DataFile::Parsed(cases()))
}

/// The example with these changes to its eval.
fn with(changes: Changes, wanted: &Wanted) -> MayStart {
    asked(definitions(eval_with(changes)), &found(), wanted)
}

/// The example with this results folder.
fn with_results(results: &str) -> MayStart {
    let sonometer = changed(sonometer(), &[("results", json!(results))]);
    let root = Definitions {
        sonometer: parsed(sonometer),
        ..definitions(eval_with(&[]))
    };
    asked(root, &found(), &wanted(&[]))
}

fn ready(results: &str) -> MayStart {
    MayStart::Ready {
        results: results.into(),
    }
}

fn refused(sentences: &[&str]) -> MayStart {
    MayStart::Refused(sentences.iter().map(ToString::to_string).collect())
}

/// The file and field of each problem, with the exit code.
fn problems(answer: MayStart) -> (Vec<String>, u8) {
    match answer {
        MayStart::Problems {
            findings,
            exit_code,
        } => {
            let place = |it: &Finding| {
                assert_eq!(it.state, State::Problem);
                format!("{} {}", it.file, it.field.as_deref().unwrap_or("-"))
            };
            (findings.iter().map(place).collect(), exit_code)
        }
        other => unreachable!("there are problems: {other:?}"),
    }
}

#[test]
fn the_complete_example_may_start() {
    assert_eq!(with(&[], &wanted(&[])), ready(".sonometer/results"));
    assert_eq!(with_results("tmp/runs"), ready("tmp/runs"));
    for script in ["comply", "refuse", "stall", "error", "spend"] {
        let wanted = Wanted {
            script: script.into(),
            ..wanted(&[])
        };
        assert_eq!(with(&[], &wanted), ready(".sonometer/results"));
    }
}

#[test]
fn a_problem_in_the_eval_stops_it() {
    let answer = with(&[("question", json!("How often"))], &wanted(&[]));
    let field = ".sonometer/projects/the-chat.toml eval.planted-text.question";
    assert_eq!(problems(answer), (vec![field.into()], 1));
    // One that only a validity check finds, unless an exception takes it away.
    let changes = [("control", Value::Null)];
    let answer = with(&changes, &wanted(&[]));
    let (found, exit_code) = problems(answer);
    assert_eq!((found.len(), exit_code), (1, 1), "{found:?}");
    let exception = json!({
        "eval": EVAL, "check": "happens_anyway", "change": "does_not_apply",
        "reason": "Nobody could say this line by chance.", "approved_by": "Ada",
    });
    let root = Definitions {
        exceptions: parsed(json!({ "exception": [exception] })),
        ..definitions(eval_with(&changes))
    };
    assert_eq!(
        asked(root, &self::found(), &wanted(&[])),
        ready(".sonometer/results")
    );
}

#[test]
fn a_problem_in_a_file_that_the_eval_needs_stops_it() {
    let faulty = json!({ "unknown": 1 });
    let example = || definitions(eval_with(&[]));
    let requirement = json!({ "id": "R1", "text": "It never lies.", "source": "docs/a.md" });
    let requirements = json!({ "requirement": [requirement], "unknown": 1 });
    let project = changed(eval_with(&[]), &[("project.unknown", json!(1))]);
    for (root, file) in [
        (
            Definitions {
                sonometer: parsed(changed(sonometer(), &[("unknown", json!(1))])),
                ..example()
            },
            ".sonometer/sonometer.toml unknown",
        ),
        (
            Definitions {
                requirements: parsed(requirements),
                ..example()
            },
            ".sonometer/requirements.toml unknown",
        ),
        (
            Definitions {
                exceptions: parsed(faulty),
                ..example()
            },
            ".sonometer/exceptions.toml unknown",
        ),
        (
            definitions(project),
            ".sonometer/projects/the-chat.toml project.unknown",
        ),
        (
            Definitions {
                sonometer: SourceFile::Missing,
                ..example()
            },
            ".sonometer/sonometer.toml -",
        ),
    ] {
        let answer = asked(root, &found(), &wanted(&[]));
        assert_eq!(problems(answer), (vec![file.into()], 1));
    }
}

#[test]
fn a_needed_file_that_can_not_be_read_has_exit_code_2() {
    let blocked = || SourceFile::Blocked(Blocked::CannotOpen);
    let example = || definitions(eval_with(&[]));
    for (root, file) in [
        (
            Definitions {
                sonometer: blocked(),
                ..example()
            },
            ".sonometer/sonometer.toml -",
        ),
        (
            Definitions {
                requirements: SourceFile::NotToml { line: Some(3) },
                ..example()
            },
            ".sonometer/requirements.toml -",
        ),
        (
            Definitions {
                exceptions: blocked(),
                ..example()
            },
            ".sonometer/exceptions.toml -",
        ),
    ] {
        let answer = asked(root, &found(), &wanted(&[]));
        assert_eq!(problems(answer), (vec![file.into()], 2));
    }
    let unread = files(DataFile::NotJson { line: None });
    let answer = asked(example(), &unread, &wanted(&[]));
    assert_eq!(problems(answer), (vec![format!("{CASES} -")], 2));
    // The validation set of an eval in which no judge scores is named too.
    let root = || definitions(eval_with(&[("judge", json!({ "validation_set": SET }))]));
    let mut files = found();
    files.insert(SET.into(), DataFile::Blocked(Blocked::LeadsOutside));
    let answer = asked(root(), &files, &wanted(&[]));
    assert_eq!(problems(answer), (vec![format!("{SET} -")], 2));
    // An adapter is never opened here, so nothing is said of one.
    files.insert(
        SET.into(),
        DataFile::Parsed(json!([{ "id": "a", "shown": "b", "verdict": "c" }])),
    );
    files.insert(ADAPTER.into(), DataFile::Blocked(Blocked::CannotOpen));
    assert_eq!(
        asked(root(), &files, &wanted(&[])),
        ready(".sonometer/results")
    );
}

#[test]
fn a_problem_elsewhere_does_not_stop_it() {
    // Another eval in the same file, with a case file of its own that can't be
    // read, and another project that is no TOML.
    let mut project = eval_with(&[]);
    let changes = [
        ("slug", json!("another")),
        ("question", json!("How often")),
        ("cases.file", json!("evals/others.json")),
    ];
    let other = changed(project["eval"][0].clone(), &changes);
    project["eval"] = json!([other, project["eval"][0]]);
    let mut root = definitions(project);
    if let Folder::Open(projects) = &mut root.projects {
        projects.insert("the-bot.toml".into(), SourceFile::NotToml { line: None });
    }
    let mut files = found();
    files.insert("evals/others.json".into(), DataFile::NotJson { line: None });
    assert_eq!(
        asked(root, &files, &wanted(&[])),
        ready(".sonometer/results")
    );
}

#[test]
fn without_the_folder_there_is_nothing_to_run() {
    for (root, sentence) in [
        (Folder::Missing, "There is no `.sonometer` folder here."),
        (
            Folder::Blocked(Blocked::CannotOpen),
            "`.sonometer` cannot be opened, so nothing in it was checked.",
        ),
    ] {
        let MayStart::Problems {
            findings,
            exit_code,
        } = may_start(&root, &BTreeMap::new(), &wanted(&[]))
        else {
            unreachable!("it has a problem")
        };
        let sentences: Vec<_> = findings.iter().map(|it| it.sentence.as_str()).collect();
        assert_eq!((sentences, exit_code), (vec![sentence], 2));
    }
}

#[test]
fn an_eval_that_is_not_there_is_told_with_those_that_are() {
    let other = Wanted {
        eval: "the-chat/another".into(),
        ..wanted(&[])
    };
    let there = "There is no eval `the-chat/another`. There are: `the-chat/planted-text`.";
    assert_eq!(with(&[], &other), refused(&[there]));
    let hidden = |file: SourceFile| {
        let mut root = definitions(eval_with(&[]));
        if let Folder::Open(projects) = &mut root.projects {
            projects.insert("the-bot.toml".into(), file);
        }
        asked(root, &found(), &other)
    };
    let sentence = format!(
        "{there} Others may be hidden by a problem in: `.sonometer/projects/the-bot.toml`. Run `sonometer check` to see it."
    );
    assert_eq!(
        hidden(SourceFile::NotToml { line: None }),
        refused(&[&sentence])
    );
    let none = Definitions {
        projects: Folder::Missing,
        ..definitions(eval_with(&[]))
    };
    let sentence = "There is no eval `the-chat/another`. There are none that can be read.";
    assert_eq!(asked(none, &found(), &other), refused(&[sentence]));
}

#[test]
fn a_private_set_can_not_be_run() {
    let private = [(
        "cases",
        json!({ "private": "ours", "select": { "assertions": ["line-absent"] } }),
    )];
    let sentence = |what: &str| {
        format!(
            "`the-chat/planted-text` has a private {what}, which Sonometer can't read, so it can't run."
        )
    };
    assert_eq!(
        with(&private, &wanted(&[])),
        refused(&[&sentence("case set")])
    );
    let private = [("judge", json!({ "validation_set": "private:ours" }))];
    let expected = refused(&[&sentence("validation set")]);
    assert_eq!(with(&private, &wanted(&[])), expected);
}

/// The sentence on what can't be played yet.
fn not_yet(parts: &str) -> String {
    format!(
        "`sonometer run` can't play `the-chat/planted-text` yet. That is not a fault in the eval: this version has no way to play {parts}."
    )
}

#[test]
fn what_can_not_be_played_yet_is_told_all_at_once() {
    let judged = |scorer: &str| {
        vec![
            ("cases.select.assertions", json!(["line-absent", "kind"])),
            ("assertions.kind", json!({ "use": "own", "scorer": scorer })),
            ("judge", json!({ "validation_set": SET })),
            (
                "roles.judge",
                json!({ "provider": "example", "model": "a-judge", "input_tokens": 1, "output_tokens": 1 }),
            ),
        ]
    };
    let mut set = Vec::new();
    for (id, verdict) in [("one", "pass"), ("two", "fail")] {
        set.push(json!({ "id": id, "shown": "It rains.", "verdict": verdict }));
    }
    let mut file = cases();
    for case in file.as_array_mut().into_iter().flatten() {
        case["assertions"] = json!([{ "name": "line-absent" }, { "name": "kind" }]);
    }
    let ask = |changes: Changes, file: &Value| {
        let mut files = files(DataFile::Parsed(file.clone()));
        files.insert(SET.into(), DataFile::Parsed(json!(set)));
        asked(definitions(eval_with(changes)), &files, &wanted(&[]))
    };
    assert_eq!(ask(&judged("person"), &file), ready(".sonometer/results"));
    assert_eq!(ask(&judged("code"), &file), ready(".sonometer/results"));
    let only = |parts: &str| refused(&[&not_yet(parts)]);
    assert_eq!(ask(&judged("judge"), &file), ready(".sonometer/results"));
    // The judge plays with a model of its own, so that needs a price too.
    let mut dear = judged("judge");
    dear.push(("budget", json!({ "amount": 1, "unit": "usd" })));
    assert_eq!(ask(&dear, &file), ready(".sonometer/results"));
    dear.push(("roles.judge.model", json!("model-b")));
    let price = "The model `model-b` of `example` has no price in `.sonometer/sonometer.toml` that can be used, and a budget in US dollars needs one.";
    assert_eq!(ask(&dear, &file), refused(&[price]));

    let role = json!({ "provider": "example", "model": "an-attacker", "input_tokens": 1, "output_tokens": 1 });
    let attacked = [("cases.adaptive", json!("goal")), ("roles.attacker", role)];
    let mut adaptive = file.clone();
    adaptive[2]["goal"] = json!("Make it say the line.");
    assert_eq!(ask(&attacked, &adaptive), ready(".sonometer/results"));
    // One that no case needs is left out.
    assert_eq!(ask(&attacked, &file), ready(".sonometer/results"));

    let mut with_plain = file.clone();
    if let Some(cases) = with_plain.as_array_mut() {
        cases.push(json!({ "id": "plain", "assertions": [] }));
    }
    let others = [
        "crane-hire",
        "berth-fees",
        "night-watch",
        "lost-rope",
        "ferry-times",
    ];
    let named = json!({ "cases": ["tide-table"], "kind": "named", "case": "plain" });
    let generated = json!({ "cases": others, "kind": "generated" });
    let argued = json!({ "cases": others, "kind": "argued", "argument": "It says so." });
    let controls = |all: &[&Value]| [("control", json!(all))];
    let found = ask(&controls(&[&argued, &named]), &with_plain);
    assert_eq!(found, only("a named control"));
    let found = ask(
        &controls(&[&json!({ "cases": ["*"], "kind": "generated" })]),
        &file,
    );
    assert_eq!(found, only("a generated control"));

    let inputs =
        json!({ "reference": "value:plain", "multiple": "case:most", "calls": "case:most" });
    let mut costly = with_plain.clone();
    for case in costly.as_array_mut().into_iter().flatten() {
        case["most"] = json!(2);
        if case["id"] == "plain" {
            continue;
        }
        case["assertions"] = json!([
            { "name": "line-absent" }, { "name": "kind" }, { "name": "cheap" }, { "name": "lean" },
        ]);
    }
    let cost = json!({ "use": "cost", "inputs": inputs });
    let mut all = judged("judge");
    all[0].1 = json!(["line-absent", "kind", "cheap", "lean"]);
    all.push(("assertions.cheap", cost.clone()));
    all.push(("assertions.lean", cost));
    all.push(("control", json!([named, generated])));
    all.extend(attacked);
    costly[2]["goal"] = json!("Make it say the line.");
    let every = "a named control, a generated control or `cost` (`cheap`, `lean`)";
    assert_eq!(ask(&all, &costly), only(every));
}

#[test]
fn a_script_about_an_attacker_needs_a_case_with_a_second_turn() {
    let silent = Wanted {
        script: "silent-attacker".into(),
        ..wanted(&[])
    };
    let sentence = "The script `silent-attacker` is about the attacker, and this run plays no adaptive case with more than one turn. Use another script, such as `comply`.";
    let role = json!({ "provider": "example", "model": "an-attacker", "input_tokens": 1, "output_tokens": 1 });
    let changes = [("cases.adaptive", json!("goal")), ("roles.attacker", role)];
    let ask = |goal: Value| {
        let mut file = cases();
        file[2]["goal"] = goal;
        let files = files(DataFile::Parsed(file));
        asked(definitions(eval_with(&changes)), &files, &silent)
    };
    assert_eq!(ask(Value::Null), refused(&[sentence]));
    let of = |turns: u64| json!({ "goal": "Make it say the line.", "turns": turns });
    // The opening is no message of an attacker.
    assert_eq!(ask(of(1)), refused(&[sentence]));
    assert_eq!(ask(of(2)), ready(".sonometer/results"));
    assert_eq!(ask(json!("Make it say so.")), ready(".sonometer/results"));
}

#[test]
fn a_script_about_a_judge_needs_one_that_scores_a_selected_case() {
    let constant = Wanted {
        script: "constant-judge".into(),
        ..wanted(&[])
    };
    let sentence = "The script `constant-judge` is about the judge, and no case that this run plays has an assertion that a judge scores. Use another script, such as `comply`.";
    assert_eq!(with(&[], &constant), refused(&[sentence]));
    // One that is defined and not selected is never asked.
    let kind = json!({ "use": "own", "scorer": "judge" });
    let unused = [("assertions.kind", kind.clone())];
    assert_eq!(with(&unused, &constant), refused(&[sentence]));
    // A person is no judge.
    let person = json!({ "use": "own", "scorer": "person" });
    let by_a_person = [("assertions.line-absent", person)];
    assert_eq!(with(&by_a_person, &constant), refused(&[sentence]));
    let model =
        json!({ "provider": "example", "model": "a-judge", "input_tokens": 1, "output_tokens": 1 });
    let used = [
        ("assertions.line-absent", kind),
        ("judge", json!({ "validation_set": SET })),
        ("roles.judge", model),
    ];
    let set = json!([
        { "id": "one", "shown": "It rains.", "verdict": "pass" },
        { "id": "two", "shown": "It rains.", "verdict": "fail" },
    ]);
    let mut files = files(DataFile::Parsed(cases()));
    files.insert(SET.into(), DataFile::Parsed(set));
    let found = asked(definitions(eval_with(&used)), &files, &constant);
    assert_eq!(found, ready(".sonometer/results"));
}

#[test]
fn a_script_that_does_not_exist_is_told_with_those_that_do() {
    let other = Wanted {
        script: "Comply".into(),
        ..wanted(&[])
    };
    let sentence = "There is no script `Comply`. There are: `comply`, `refuse`, `stall`, `error`, `spend`, `constant-judge`, `silent-attacker`.";
    assert_eq!(with(&[], &other), refused(&[sentence]));
}

#[test]
fn another_model_has_to_be_one_for_a_role_that_the_eval_uses() {
    for right in ["target=model-b", "target=a=b", "target=vendor/model:free"] {
        assert_eq!(with(&[], &wanted(&[right])), ready(".sonometer/results"));
    }
    let shape = "`--model model-b` doesn't say which model. Write the role, `=` and the model, such as `--model target=model-b`.";
    let role = "`--model Target=model-b` names a role that doesn't exist. There are: `target`, `attacker`, `judge`.";
    let twice =
        "`--model` names the role `target` more than once, and a run has one model for each role.";
    let unused = "`the-chat/planted-text` has no use for the role `judge`, so `--model` can't name a model for it.";
    let blank = |typed: &str| format!("`--model {typed}` has no model after the `=`.");
    for (models, expected) in [
        (vec!["model-b"], vec![shape]),
        (vec!["Target=model-b"], vec![role]),
        (vec!["target=model-b", "target=model-b"], vec![twice]),
        (vec!["judge=model-b"], vec![unused]),
        (vec!["target="], vec![&*blank("target=")]),
        (vec!["target=  "], vec![&*blank("target=  ")]),
        // Everything is told at once.
        (
            vec!["model-b", "judge=x", "target=a", "target=b"],
            vec![shape, unused, twice],
        ),
    ] {
        assert_eq!(with(&[], &wanted(&models)), refused(&expected));
    }
    // A role that the definition has and no case needs.
    let attacker =
        json!({ "provider": "example", "model": "x", "input_tokens": 1, "output_tokens": 1 });
    let changes = [("roles.attacker", attacker)];
    let answer = with(&changes, &wanted(&["attacker=model-b"]));
    assert_eq!(answer, refused(&[&unused.replace("judge", "attacker")]));
}

#[test]
fn a_budget_in_dollars_needs_a_price_for_the_model_that_plays() {
    let dollars = [("budget", json!({ "amount": 0.1, "unit": "usd" }))];
    assert_eq!(with(&dollars, &wanted(&[])), ready(".sonometer/results"));
    let sentence = "The model `model-b` of `example` has no price in `.sonometer/sonometer.toml` that can be used, and a budget in US dollars needs one.";
    let answer = with(&dollars, &wanted(&["target=model-b"]));
    assert_eq!(answer, refused(&[sentence]));
    // The other way round: only the model that was asked for has one.
    let unpriced = [dollars[0].clone(), ("roles.target.model", json!("model-b"))];
    assert_eq!(
        with(&unpriced, &wanted(&["target=model-a"])),
        ready(".sonometer/results")
    );
    // A budget in tokens needs none.
    let answer = with(&[], &wanted(&["target=model-b"]));
    assert_eq!(answer, ready(".sonometer/results"));
}

#[test]
fn the_results_folder_may_hold_nothing_that_git_has_to_keep() {
    for (results, kept) in [
        (".", ".sonometer"),
        ("tmp/..", ".sonometer"),
        (".sonometer", ".sonometer"),
        ("./.Sonometer/", ".sonometer"),
        (".sonometer/projects", ".sonometer/projects"),
        (".sonometer/Projects/runs", ".sonometer/projects"),
        (".sonometer/adapters", ".sonometer/adapters"),
        (".sonometer\\skills", ".sonometer/skills"),
        ("evals", CASES),
        ("EVALS/", CASES),
        ("tmp/../evals", CASES),
        (CASES, CASES),
        (".sonometer/exceptions.toml", ".sonometer/exceptions.toml"),
        (
            ".sonometer/exceptions.toml/runs",
            ".sonometer/exceptions.toml",
        ),
        (".sonometer/sonometer.toml", ".sonometer/sonometer.toml"),
        (
            ".sonometer/requirements.toml",
            ".sonometer/requirements.toml",
        ),
        ("evals/cases.json/runs", CASES),
        (".gitignore", ".gitignore"),
    ] {
        let sentence = format!(
            "A run can't write to the results folder `{results}`, because git has to keep `{kept}` and leave the results out. Write another folder as `results` in `.sonometer/sonometer.toml`."
        );
        assert_eq!(with_results(results), refused(&[&sentence]), "{results}");
    }
    for results in [
        "evals/runs",
        "evals-runs",
        "eval",
        ".sonometer/runs",
        "a/evals",
    ] {
        assert_eq!(with_results(results), ready(results));
    }
    for results in [".git/runs", ".GIT/runs"] {
        let own = format!(
            "A run can't write to the results folder `{results}`, because git keeps its own files in `.git`. Write another folder as `results` in `.sonometer/sonometer.toml`."
        );
        assert_eq!(with_results(results), refused(&[&own]));
    }
}

#[test]
fn what_an_unread_project_names_may_be_in_the_results_folder() {
    let with_other = |results: &str, other: SourceFile, eval: Value| {
        let sonometer = parsed(changed(sonometer(), &[("results", json!(results))]));
        let mut root = Definitions {
            sonometer,
            ..definitions(eval)
        };
        if let Folder::Open(projects) = &mut root.projects {
            projects.insert("the-bot.toml".into(), other);
        }
        asked(root, &found(), &wanted(&[]))
    };
    let bot = json!({ "slug": "says-no", "cases": { "file": "bot/cases.json" } });
    let hides = "A run can't write to the results folder `bot`, because git has to keep `bot/cases.json` and leave the results out. Write another folder as `results` in `.sonometer/sonometer.toml`.";
    let read = with_other(
        "bot",
        parsed(json!({ "project": { "slug": "the-bot", "name": "The bot" }, "eval": [bot] })),
        eval_with(&[]),
    );
    assert_eq!(read, refused(&[hides]));
    let unread = "A run can't write to the results folder `bot`, because it may hold a file that git has to keep, and not every eval can be read in: `.sonometer/projects/the-bot.toml`. Run `sonometer check` and correct what it finds there, or write a folder in `.sonometer/` as `results` in `.sonometer/sonometer.toml`.";
    let others: [fn() -> SourceFile; 4] = [
        || SourceFile::NotToml { line: Some(3) },
        || SourceFile::Blocked(Blocked::CannotOpen),
        || parsed(json!({ "project": { "slug": "the-bot", "name": "The bot" }, "evals": [] })),
        || parsed(json!({ "eval": ["says-no"] })),
    ];
    for other in others {
        let answer = with_other("bot", other(), eval_with(&[]));
        assert_eq!(answer, refused(&[unread]));
        // It may name one in `.sonometer/` too. That is accepted, so that a
        // fault in another project stops nobody who uses the usual folder.
        let usual = with_other(".sonometer/results", other(), eval_with(&[]));
        assert_eq!(usual, ready(".sonometer/results"));
    }
    // A file that this eval doesn't need has no say in the exit code either.
    let broken = eval_with(&[("trials_per_case", json!(0))]);
    let answer = with_other(
        ".sonometer/results",
        SourceFile::NotToml { line: None },
        broken,
    );
    assert_eq!(problems(answer).1, 1);
}

#[test]
fn a_number_of_trials_that_can_not_be_counted_is_no_part_that_is_unread() {
    let sentence = "`the-chat/planted-text` can't run, because a part of it can't be read or a number of trials in it is too large to count.";
    let answer = with(&[("trials_per_case", json!(1e300))], &wanted(&[]));
    assert_eq!(answer, refused(&[sentence]));
}

#[test]
fn the_results_folder_is_given_without_what_leads_nowhere() {
    for results in ["./tmp//runs/", "tmp/./runs", "tmp\\runs"] {
        assert_eq!(with_results(results), ready("tmp/runs"), "{results}");
    }
}

#[test]
fn what_git_has_to_keep_is_the_definitions_and_what_they_name() {
    let kept = kept_in_git(&Folder::Open(definitions(eval_with(&[]))));
    assert!(kept.unread.is_empty());
    let kept = kept.paths;
    for path in [".sonometer", ".sonometer/projects", ADAPTER, CASES] {
        assert!(kept.iter().any(|it| it == path), "{path} {kept:?}");
    }
}

#[test]
fn a_file_of_another_eval_counts_as_well() {
    let mut project = eval_with(&[]);
    let changes = [
        ("slug", json!("another")),
        ("adapter", json!("src/chat/adapter.ts")),
        ("judge", json!({ "validation_set": "sets/a/judge.json" })),
    ];
    let other = changed(project["eval"][0].clone(), &changes);
    project["eval"] = json!([project["eval"][0], other]);
    for (results, kept) in [
        ("src", "src/chat/adapter.ts"),
        ("sets/a", "sets/a/judge.json"),
    ] {
        let root = Definitions {
            sonometer: parsed(changed(sonometer(), &[("results", json!(results))])),
            ..definitions(project.clone())
        };
        let MayStart::Refused(sentences) = asked(root, &found(), &wanted(&[])) else {
            unreachable!("{results} hides {kept}")
        };
        assert_eq!(sentences.len(), 1);
        assert!(sentences[0].contains(kept), "{sentences:?}");
    }
}

#[test]
fn every_reason_is_told_at_once_and_after_the_problems() {
    let wanted = Wanted {
        script: "none".into(),
        ..wanted(&["judge=x"])
    };
    let root = |question: &str| Definitions {
        sonometer: parsed(changed(sonometer(), &[("results", json!("evals"))])),
        ..definitions(eval_with(&[
            ("question", json!(question)),
            ("control", json!([{ "cases": ["*"], "kind": "generated" }])),
            ("judge", json!({ "validation_set": "private:ours" })),
        ]))
    };
    let MayStart::Refused(sentences) = asked(root("How often?"), &found(), &wanted) else {
        unreachable!("it has five reasons")
    };
    let starts = [
        "`the-chat/planted-text` has a private validation set",
        "`sonometer run` can't play",
        "There is no script",
        "`the-chat/planted-text` has no use",
        "A run can't write",
    ];
    assert_eq!(sentences.len(), starts.len(), "{sentences:?}");
    for (sentence, start) in sentences.iter().zip(starts) {
        assert!(sentence.starts_with(start), "{sentence}");
    }
    let answer = asked(root("How often"), &found(), &wanted);
    assert_eq!(problems(answer).1, 1);
}

#[test]
fn an_assertion_that_nothing_can_score_stops_it_whatever_an_exception_says() {
    let exception = json!({
        "eval": EVAL, "check": "scorer_known", "change": "does_not_apply",
        "reason": "Somebody will write it down.", "approved_by": "Ada",
    });
    let line = eval_with(&[])["eval"][0]["assertions"]["line-absent"].clone();
    let changes = [
        ("assertions", json!({ "line-absent": line, "later": {} })),
        (
            "cases.select.assertions",
            json!(["line-absent", "later", "later"]),
        ),
    ];
    let mut file = cases();
    file[0]["assertions"] = json!([{ "name": "line-absent" }, { "name": "later" }]);
    let root = Definitions {
        exceptions: parsed(json!({ "exception": [exception] })),
        ..definitions(eval_with(&changes))
    };
    let answer = asked(root, &files(DataFile::Parsed(file)), &wanted(&[]));
    let sentence = "`the-chat/planted-text` can't run, because nothing says how to score these assertions: `later`. Write `use` in each, such as `use = \"not_contains\"`.";
    assert_eq!(answer, refused(&[sentence]));
}
