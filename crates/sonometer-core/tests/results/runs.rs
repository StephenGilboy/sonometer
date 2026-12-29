//! The runs that were found in a results folder, and the report that somebody
//! asks for.

use super::checks::changed;
use super::harbour_desk::parsed;
use super::report::{EVAL, Now, assert_sentence, eval_now, now, of_cases, sound};
use serde_json::{Value, json};
use sonometer_core::answer::Status::{LeanOnIt, NotRunYet, ReadWithCare};
use sonometer_core::answer::{
    AskedReport, MayReport, MaybeReport, NoRecords, Report, Runs, Standing, may_report,
    no_such_run, one_not_opened, read_one, results_not_opened,
};
use sonometer_core::records::*;
use sonometer_core::repository::{DataFile, Definitions, Folder};
use std::collections::BTreeMap;

const RESULTS: &str = ".sonometer/results";
const LIVE: &str = "20261228T190200Z-kqzm";
const LATER: &str = "20261229T190200Z-aaaa";

/// The records of a run with this id, line by line.
fn lines(id: &str, change: impl FnOnce(&mut Run)) -> Vec<String> {
    let mut run = sound().run;
    run.id = id.into();
    change(&mut run);
    let text = of_cases(20, 0).with_end(Why::Done).text();
    let Ok(first) = line(&Record::Run(Box::new(run))) else {
        unreachable!("it can be written")
    };
    let rest = text.split_inclusive('\n').skip(1).map(String::from);
    [first].into_iter().chain(rest).collect()
}

fn same(_: &mut Run) {}

fn dry(run: &mut Run) {
    run.models = Models::Script("comply".into());
}

fn found(runs: &[(&str, Vec<String>)]) -> Runs {
    let mut all = Runs::new(RESULTS);
    for (id, lines) in runs {
        all.found(EVAL, id, lines.concat().as_bytes());
    }
    all
}

fn standing(runs: &Runs) -> Standing {
    let it = now().read(|today| today.standing(EVAL, runs));
    let unreadable = it.unreadable.iter().map(|it| &it.sentence);
    unreadable.for_each(|it| assert_sentence(it));
    it
}

fn folder(id: &str) -> String {
    format!("{RESULTS}/{EVAL}/{id}")
}

/// Why the only one can't be read, and whether it may be live.
fn unreadable(runs: &Runs) -> (String, bool) {
    let it = standing(runs);
    let [one] = &it.unreadable[..] else {
        unreachable!("{:?}", it.unreadable)
    };
    (one.sentence.clone(), one.may_be_live)
}

#[test]
fn a_run_is_read_from_its_bytes() {
    let it = standing(&found(&[(LIVE, lines(LIVE, same))]));
    assert_eq!((it.status, it.unreadable), (LeanOnIt, vec![]));
    assert_eq!(it.run.map(|it| it.run).as_deref(), Some(LIVE));
}

#[test]
fn a_damaged_run_holds_the_status_down_unless_its_first_line_says_that_it_was_dry() {
    let torn = |change: fn(&mut Run)| {
        let mut torn = lines(LATER, change);
        torn[2] = "{\n".into();
        found(&[(LIVE, lines(LIVE, same)), (LATER, torn)])
    };
    let damaged = "Line 3 of the records is damaged, so the run can't be read.";
    assert_eq!(unreadable(&torn(same)), (damaged.into(), true));
    assert_eq!(standing(&torn(same)).status, ReadWithCare);
    assert_eq!(unreadable(&torn(dry)), (damaged.into(), false));
    let it = standing(&torn(dry));
    assert_eq!((it.status, it.remarks), (LeanOnIt, vec![]));

    // The first line has to be this run's, whole and of the known format.
    let of_another: [fn(&mut Run); 2] = [
        |run| {
            dry(run);
            run.id = LIVE.into();
        },
        |run| {
            dry(run);
            run.eval = "the-chat/another".into();
        },
    ];
    for change in of_another {
        assert!(unreadable(&torn(change)).1);
    }
    let first = lines(LATER, dry)[0].clone();
    let other_format = first.replacen("\"format\":1", "\"format\":2", 1);
    assert_ne!(other_format, first);
    let cut = first.trim_end().trim_end_matches('}').to_string();
    for first in [other_format, cut, String::new()] {
        let runs = found(&[(LATER, vec![first.clone()])]);
        assert!(unreadable(&runs).1, "{first}");
    }
}

#[test]
fn records_of_another_run_or_eval_are_not_those_of_the_folder() {
    let elsewhere = lines(LATER, |run| run.eval = "the-chat/another".into());
    for (lines, id, eval) in [
        (lines(LIVE, dry), LIVE, EVAL),
        (elsewhere, LATER, "the-chat/another"),
    ] {
        let sentence = format!(
            "The folder says that this is the run `{LATER}` of `{EVAL}`, and its records say `{id}` of `{eval}`."
        );
        let runs = found(&[(LATER, lines)]);
        assert_eq!(unreadable(&runs), (sentence, true));
    }
}

#[test]
fn a_folder_that_nobody_can_look_into_is_named_with_the_reason() {
    for (run, why, sentence) in [
        (
            Some(LIVE),
            NoRecords::Missing,
            "It has no `run.jsonl`, which holds the records of a run.",
        ),
        (
            Some(LIVE),
            NoRecords::CannotOpen,
            "Its `run.jsonl` can't be opened, so the run can't be read.",
        ),
        (
            Some(LIVE),
            NoRecords::LeadsOutside,
            "It leads outside the repository, or its `run.jsonl` does, so nobody looked at it.",
        ),
        (
            None,
            NoRecords::CannotOpen,
            "This folder can't be opened, so nobody knows which runs it holds.",
        ),
        (
            None,
            NoRecords::LeadsOutside,
            "This folder leads outside the repository, so nobody knows which runs it holds.",
        ),
    ] {
        let mut runs = Runs::new(RESULTS);
        runs.not_opened(EVAL, run, why);
        assert_eq!(unreadable(&runs), (sentence.into(), true));
        let it = standing(&runs);
        let path = run.map_or(format!("{RESULTS}/{EVAL}"), folder);
        assert_eq!((it.status, &it.unreadable[0].folder), (NotRunYet, &path));
        assert_eq!(it.unreadable[0].run.as_deref(), run);
    }
}

#[test]
fn only_live_runs_need_the_hashes_of_files() {
    let listing = |change: fn(&mut Run)| {
        lines(LIVE, |run| {
            change(run);
            run.adapter_files = vec!["src/prompt.md".into()];
        })
    };
    let files = |change| {
        let runs = found(&[(LIVE, listing(change))]);
        let files = now().read(|today| today.files(&runs));
        files.into_iter().collect::<Vec<_>>()
    };
    let both = [".sonometer/adapters/the-chat.ts", "src/prompt.md"];
    assert_eq!(files(same), both);
    assert_eq!(files(dry), Vec::<String>::new());
    // The one that was named needs them, dry or not.
    let Ok(records) = read_one(RESULTS, EVAL, LIVE, listing(dry).concat().as_bytes()) else {
        unreachable!("it can be read")
    };
    let files = now().read(|today| today.files_of(&records));
    assert_eq!(files.into_iter().collect::<Vec<_>>(), both);
}

fn newest_in(now: &Now, runs: &Runs) -> Result<Report, Vec<String>> {
    match now.read(|today| today.newest(EVAL, runs)) {
        MaybeReport::Reported(it) => Ok(it.report),
        MaybeReport::None(sentences) => {
            sentences.iter().for_each(|it| assert_sentence(it));
            Err(sentences)
        }
    }
}

/// The run that the report is of, its status and the remarks on that.
fn reported(runs: &Runs) -> (String, Option<sonometer_core::answer::Status>, Vec<String>) {
    let Ok(it) = newest_in(&now(), runs) else {
        unreachable!("there is a live run")
    };
    (it.run, it.status, it.remarks.status)
}

#[test]
fn the_report_is_that_of_the_run_that_the_status_comes_from() {
    let mut runs = found(&[(LIVE, lines(LIVE, same)), (LATER, lines(LATER, dry))]);
    assert_eq!(reported(&runs), (LIVE.into(), Some(LeanOnIt), vec![]));

    runs.not_opened(EVAL, Some(LATER), NoRecords::Missing);
    let later = folder(LATER);
    let remarks = vec![
        "This run alone says `Lean on it`.".to_string(),
        format!(
            "What is in `{later}` may be newer, so the status is `Read with care` at most until that folder is moved out of the results folder or can be read again."
        ),
        format!("`{later}`: It has no `run.jsonl`, which holds the records of a run."),
    ];
    assert_eq!(reported(&runs), (LIVE.into(), Some(ReadWithCare), remarks));
}

#[test]
fn the_report_names_five_folders_at_most_and_none_that_is_only_a_dry_run() {
    let mut torn = lines(LATER, dry);
    torn[1] = "{\n".into();
    let mut runs = found(&[(LIVE, lines(LIVE, same)), (LATER, torn)]);
    assert_eq!(reported(&runs), (LIVE.into(), Some(LeanOnIt), vec![]));
    for day in 1..=6 {
        let id = format!("2026123{day}T190200Z-aaaa");
        runs.not_opened(EVAL, Some(&id), NoRecords::Missing);
    }
    let (_, _, remarks) = reported(&runs);
    assert_eq!(remarks.len(), 2 + 5);
    assert!(remarks[2].contains("/20261236T"));
}

#[test]
fn without_a_report_it_explains_five_folders_and_first_those_that_may_be_live() {
    let id = |day: u32| format!("2026123{day}T190200Z-aaaa");
    let mut runs = Runs::new(RESULTS);
    runs.not_opened(EVAL, Some(&id(0)), NoRecords::Missing);
    for day in 1..=5 {
        let mut torn = lines(&id(day), dry);
        torn[1] = "{\n".into();
        runs.found(EVAL, &id(day), torn.concat().as_bytes());
    }
    let Err(sentences) = newest_in(&now(), &runs) else {
        unreachable!("none can be read")
    };
    let folders = sentences[2..].iter().filter_map(|it| it.split('`').nth(1));
    let expected = [0, 5, 4, 3, 2].map(|day| folder(&id(day)));
    assert_eq!(folders.collect::<Vec<_>>(), expected);
}

const NONE: &str =
    "No live run of `the-chat/planted-text` has the models and parameters of its definition.";
const HOW: &str = "Add `--run` and a run's id to see its report.";

#[test]
fn without_a_live_run_it_names_the_newest_dry_one() {
    let newest = |runs: &Runs| newest_in(&now(), runs);
    assert_eq!(newest(&Runs::new(RESULTS)), Err(vec![NONE.into()]));

    // The ids don't decide it, and neither does what comes first.
    let mut older = lines(LATER, dry);
    older[0] = older[0].replacen("2026-12-28T19", "2026-12-28T18", 1);
    let mut both = vec![(LIVE, lines(LIVE, dry)), (LATER, older)];
    for _ in 0..2 {
        both.reverse();
        let dry = format!("The newest dry run is `{LIVE}`.");
        assert_eq!(
            newest(&found(&both)),
            Err(vec![NONE.into(), dry, HOW.into()])
        );
    }

    // One that can't be read may hide no live run.
    let mut torn = lines(LIVE, dry);
    torn[1] = "{\n".into();
    let Err(sentences) = newest(&found(&[(LIVE, torn)])) else {
        unreachable!("it can't be read")
    };
    assert_eq!((&*sentences[0], sentences.len()), (NONE, 2));

    // Nor is it silent when nobody can tell the definition's models.
    let untold = eval_now(&[("roles.target.model", json!(7))]);
    assert_eq!(
        newest_in(&untold, &Runs::new(RESULTS)),
        Err(vec![NONE.into()])
    );
}

#[test]
fn without_a_run_of_the_definitions_own_models_it_names_the_newest_live_one() {
    let other = |id: &str, model: &str, hour: &str| {
        let mut other = lines(id, |run| {
            let roles = run.configuration.roles.values_mut();
            roles.for_each(|it| it.model = model.into());
        });
        other[0] = other[0].replacen("2026-12-28T19", &format!("2026-12-28T{hour}"), 1);
        other
    };
    let mut runs = found(&[
        (LATER, other(LATER, "model-c", "18")),
        (LIVE, other(LIVE, "model-b", "19")),
    ]);
    let others = format!("The newest live run with other models or parameters is `{LIVE}`.");
    assert_eq!(
        newest_in(&now(), &runs),
        Err(vec![NONE.into(), others, HOW.into()])
    );

    let untold = eval_now(&[("roles.target.model", json!(7))]);
    let sentences = [
        "The definition does not tell which models and parameters are its own, so no run counts for the status.".to_string(),
        format!("The newest live run is `{LIVE}`."),
        HOW.into(),
    ];
    assert_eq!(newest_in(&untold, &runs), Err(sentences.to_vec()));

    runs.not_opened(EVAL, Some("20261230T190200Z-aaaa"), NoRecords::Missing);
    let Err(sentences) = newest_in(&now(), &runs) else {
        unreachable!("no run has the definition's models")
    };
    let readable = "No live run of `the-chat/planted-text` that can be read has the models and parameters of its definition.";
    assert_eq!((&*sentences[0], sentences.len()), (readable, 5));
    assert!(sentences[1].contains("nobody can be sure that there is none"));
    let missing = "20261230T190200Z-aaaa`: It has no `run.jsonl`";
    assert!(sentences[3].contains(missing));
}

type Inputs = (
    Folder<Definitions>,
    BTreeMap<String, DataFile>,
    BTreeMap<String, String>,
);

fn asked(eval: &str, run: Option<&str>) -> AskedReport {
    AskedReport {
        eval: eval.into(),
        run: run.map(Into::into),
    }
}

fn may((root, found, _): &Inputs, eval: &str, run: Option<&str>) -> Result<String, String> {
    match may_report(root, found, &asked(eval, run)) {
        MayReport::Ready { results } => Ok(results),
        MayReport::Refused(sentence) => {
            assert_sentence(&sentence);
            Err(sentence)
        }
    }
}

#[test]
fn only_the_ids_of_an_eval_and_a_run_become_a_path() {
    let inputs = now().inputs();
    let ready = || Ok(RESULTS.to_string());
    assert_eq!(may(&inputs, EVAL, None), ready());
    assert_eq!(may(&inputs, EVAL, Some(LIVE)), ready());
    // The definition of an old run may be gone.
    assert_eq!(may(&inputs, "the-chat/gone", Some(LIVE)), ready());
    let ids = "There are: `the-chat/another`, `the-chat/planted-text`.";
    for (eval, run) in [
        ("the-chat/gone", None),
        ("..", Some(LIVE)),
        ("../results", Some(LIVE)),
        ("the-chat/..", Some(LIVE)),
        ("the-chat/planted-text/x", Some(LIVE)),
        ("the-chat", Some(LIVE)),
        ("", None),
    ] {
        let sentence = format!("There is no eval `{eval}`. {ids}");
        assert_eq!(may(&inputs, eval, run), Err(sentence));
    }
    for run in [
        "..",
        "",
        "20261228T190200Z-kqz",
        "20261228T190200Z-kqzma",
        "20261228T190200Z-KQZM",
        "20261228T190200Z-kq/m",
        "20261228T190200Zkkqzm",
        "20261228 190200Z-kqzm",
        "20261228T1902000-kqzm",
        "2026122aT190200Z-kqzm",
    ] {
        let sentence = format!(
            "`{run}` is not the id of a run. One looks like `20261228T190200Z-kqzm`, and a run's folder has it as its name."
        );
        assert_eq!(may(&inputs, EVAL, Some(run)), Err(sentence));
    }
}

#[test]
fn a_results_folder_that_nobody_can_tell_is_refused() {
    let with = |results: Value| {
        let (root, found, hashes) = now().inputs();
        let Folder::Open(mut definitions) = root else {
            unreachable!("it is open")
        };
        definitions.sonometer = parsed(json!({ "results": results }));
        (Folder::Open(definitions), found, hashes)
    };
    let inputs = with(json!("a/./b\\c"));
    assert_eq!(may(&inputs, EVAL, None), Ok("a/b/c".into()));
    let sentence = "The results folder can't be told, because `results` in `.sonometer/sonometer.toml` can't be read, so no run was looked at. Run `sonometer check` to see why.";
    assert_eq!(may(&with(json!(7)), EVAL, None), Err(sentence.into()));
    let (_, found, hashes) = now().inputs();
    let inputs = (Folder::Missing, found, hashes);
    let none = format!(
        "There is no eval `{EVAL}`. There are none that can be read. Others may be hidden by a problem in: `.sonometer`. Run `sonometer check` to see it."
    );
    assert_eq!(may(&inputs, EVAL, Some(LIVE)), Err(none));
    for (why, what) in [
        (NoRecords::LeadsOutside, "leads outside the repository"),
        (NoRecords::CannotOpen, "can't be opened"),
    ] {
        let sentence = format!("The results folder `a/b` {what}, so no run was looked at.");
        assert_eq!(results_not_opened("a/b", why), sentence);
    }
}

#[test]
fn a_run_that_is_not_there_is_told_with_the_newest_that_are() {
    let (root, found, _) = now().inputs();
    let told = |eval: &str, count: usize| {
        let runs: Vec<String> = (1..=count)
            .map(|day| format!("2026122{day}T190200Z-kqzm"))
            .collect();
        let sentence = no_such_run(&root, &found, &asked(eval, Some(LIVE)), Some(&runs));
        assert_sentence(&sentence);
        sentence
    };
    let no = format!("There is no run `{LIVE}` of `{EVAL}`.");
    let none = format!("{no} It has none in the results folder.");
    assert_eq!(told(EVAL, 0), none);
    let closed = no_such_run(&root, &found, &asked("the-chat/gone", Some(LIVE)), None);
    assert_sentence(&closed);
    assert!(
        closed.ends_with("so nobody knows which others there are."),
        "{closed}"
    );
    let ids = |days: &[u8]| {
        let ids = days
            .iter()
            .map(|day| format!("`2026122{day}T190200Z-kqzm`"));
        ids.collect::<Vec<_>>().join(", ")
    };
    let all = ids(&[5, 4, 3, 2, 1]);
    assert_eq!(told(EVAL, 5), format!("{no} There are: {all}."));
    let newest = ids(&[7, 6, 5, 4, 3]);
    assert_eq!(told(EVAL, 7), format!("{no} The newest are: {newest}."));
    assert!(told("the-chat/gone", 0).starts_with("There is no eval `the-chat/gone`."));
    assert!(told("the-chat/gone", 1).starts_with("There is no run "));
}

#[test]
fn a_run_that_was_named_and_cannot_be_read_says_why() {
    let place = format!("`{}`", folder(LIVE));
    let missing = one_not_opened(RESULTS, EVAL, LIVE, NoRecords::Missing);
    let sentence = "It has no `run.jsonl`, which holds the records of a run.";
    assert_eq!(missing, format!("{place}: {sentence}"));
    let Err(cut) = read_one(RESULTS, EVAL, LIVE, b"{}\n") else {
        unreachable!("it is no record")
    };
    let sentence = "Line 1 of the records is damaged, so the run can't be read.";
    assert_eq!(cut, format!("{place}: {sentence}"));
}

#[test]
fn an_old_run_of_an_eval_that_is_gone_has_a_report() {
    let records = changed(sound(), |it| it.run.eval = "the-chat/gone".into());
    let Ok(it) = now().read(|today| today.report(&records)) else {
        unreachable!("the run has few trials")
    };
    assert_eq!(it.question, Recorded::NotRecorded);
    assert_eq!(it.status, Some(ReadWithCare));
    assert_eq!((it.changed, it.not_known.len()), (vec![], 5));
}
