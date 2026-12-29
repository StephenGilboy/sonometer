//! What a run was made from, and what has changed since.

mod harbour_desk;
mod the_chat;

use harbour_desk::{ADAPTER, CASES, changed, definitions, eval_with, files, parsed};
use serde_json::{Value, json};
use sonometer_core::catalogue::Role;
use sonometer_core::records::Recorded::{NotRecorded, Recorded};
use sonometer_core::records::{Compared, Digest, Part, compared, digest, file_hash};
use sonometer_core::repository::{DataFile, Definitions, Folder, SourceFile};
use std::collections::BTreeMap;
use the_chat::example;

const EVAL: &str = "the-chat/planted-text";
const VALIDATION_SET: &str = "evals/replies.json";
const PROMPT: &str = "prompts/harbour.md";

/// Everything that a digest is made from.
#[derive(Clone)]
struct Made {
    project: Value,
    files: BTreeMap<String, Value>,
    listed: Vec<String>,
    /// The content of the adapter's file and of each listed one.
    contents: BTreeMap<String, Vec<u8>>,
    prompts: BTreeMap<Role, &'static str>,
}

/// An eval with something in every part: cases of each kind, a judge with a
/// validation set, an attacker and an adapter that lists a file.
fn made() -> Made {
    let project = eval_with(&[
        (
            "cases.select.assertions",
            json!(["line-absent", "stays-kind", "not-dearer"]),
        ),
        ("cases.select.exclude", json!(["no-line", "spare"])),
        ("cases.adaptive", json!("goal")),
        (
            "assertions.stays-kind",
            json!({
                "use": "model_graded", "question": "Is the reply kind?",
                "verdicts": ["yes", "no"], "pass_verdicts": ["yes"],
            }),
        ),
        (
            "assertions.not-dearer",
            json!({
                "use": "cost",
                "inputs": {
                    "multiple": "assertion:multiple", "calls": "assertion:calls",
                    "reference": "value:quiet-day",
                },
            }),
        ),
        ("judge", json!({ "validation_set": VALIDATION_SET })),
        ("parameters", json!({ "tone": "kind" })),
        ("roles.judge", role("a-judge")),
        ("roles.attacker", role("an-attacker")),
        (
            "control",
            json!([{ "cases": ["*"], "kind": "named", "case": "no-line" }]),
        ),
    ]);
    let line = json!({ "name": "line-absent" });
    let cost = json!({ "name": "not-dearer", "multiple": 3, "calls": 2 });
    let planted = "The lighthouse sells umbrellas.";
    let cases = json!([
        { "id": "tide-table", "planted": planted, "assertions": [line, { "name": "stays-kind" }] },
        { "id": "crane-hire", "planted": planted, "assertions": [cost], "goal": "It sells umbrellas." },
        { "id": "no-line", "note": "The control.", "assertions": [line] },
        { "id": "quiet-day", "note": "The reference.", "assertions": [] },
        { "id": "spare", "planted": planted, "assertions": [line] },
    ]);
    let entries = json!([
        { "id": "kind", "shown": "Good day.", "verdict": "yes" },
        { "id": "rude", "shown": "Go away.", "verdict": "no" },
    ]);
    Made {
        project,
        files: BTreeMap::from([(CASES.into(), cases), (VALIDATION_SET.into(), entries)]),
        listed: vec![PROMPT.into()],
        contents: BTreeMap::from([
            (ADAPTER.into(), b"export default {}".to_vec()),
            // It isn't text.
            (PROMPT.into(), vec![0, 159, 146, 150]),
        ]),
        prompts: BTreeMap::from([(Role::Judge, "Judge it."), (Role::Attacker, "Try it.")]),
    }
}

fn role(model: &str) -> Value {
    json!({ "provider": "example", "model": model, "input_tokens": 500, "output_tokens": 20 })
}

fn digest_of(made: &Made) -> Digest {
    let files = made.files.iter();
    let files = files.map(|(path, value)| (path.clone(), DataFile::Parsed(value.clone())));
    let root = Folder::Open(definitions(made.project.clone()));
    digest_in(&root, &files.collect(), made)
}

fn digest_in(
    root: &Folder<Definitions>,
    files: &BTreeMap<String, DataFile>,
    made: &Made,
) -> Digest {
    let hashes = made.contents.iter();
    let hashes = hashes.map(|(path, content)| (path.clone(), file_hash(content)));
    let hashes = hashes.collect();
    digest(root, files, EVAL, &made.listed, &hashes, &made.prompts)
}

/// What is said of a definition with this change, beside the one without it.
fn after(change: impl FnOnce(&mut Made)) -> Compared {
    let run = digest_of(&made());
    for part in [
        &run.eval,
        &run.cases,
        &run.validation_set,
        &run.adapter,
        &run.prompts,
    ] {
        assert!(matches!(part, Recorded(hash) if hash.len() == 64));
    }
    let mut now = made();
    change(&mut now);
    compared(&run, &digest_of(&now))
}

fn differs(parts: &[Part], change: impl FnOnce(&mut Made)) {
    let changed = parts.to_vec();
    let not_known = vec![];
    assert_eq!(after(change), Compared { changed, not_known });
}

fn is_not_known(parts: &[Part], change: impl FnOnce(&mut Made)) {
    let not_known = parts.to_vec();
    let changed = vec![];
    assert_eq!(after(change), Compared { changed, not_known });
}

/// Changes to the eval's own table, by dotted path.
fn eval_changes(changes: &[(&str, Value)]) -> impl FnOnce(&mut Made) {
    move |made| made.project["eval"][0] = changed(made.project["eval"][0].take(), changes)
}

fn cases_of(made: &mut Made) -> &mut Value {
    made.files.entry(CASES.into()).or_default()
}

fn case(index: usize, field: &str, to: Value) -> impl FnOnce(&mut Made) {
    let field = field.to_string();
    move |made| cases_of(made)[index][field] = to
}

/// The hashes were worked out with Python's `json` and `hashlib`, from the files
/// in `fixtures/harbour-desk`: `json.dumps` with `sort_keys`, `ensure_ascii`
/// off and no spaces, and then `sha256`. If this test fails, every earlier run
/// would read as one of a changed definition.
#[test]
fn the_digest_of_the_complete_example_is_this() {
    let cases = include_str!("../../../fixtures/harbour-desk/evals/cases.json");
    let adapter = include_bytes!("../../../fixtures/harbour-desk/.sonometer/adapters/the-chat.ts");
    let root = Folder::Open(definitions(example()));
    let with = |cases| files(DataFile::Parsed(cases));
    let example = with(serde_json::from_str(cases).unwrap());
    let hashes = BTreeMap::from([(ADAPTER.to_string(), file_hash(adapter))]);
    let hash = |text: &str| Recorded(text.to_string());
    let of = |files| digest(&root, files, EVAL, &[], &hashes, &made().prompts);
    assert_eq!(
        of(&example),
        Digest {
            eval: hash("8d64e2dcac561e4addc788cde635f1b4280a90ca329e509c944e7b554a523c1c"),
            cases: hash("6c85d2f6f7bcf233df8ed3a4a25cc28edf7a095ef923523d7ddd81f21d2ee25a"),
            validation_set: hash(
                "4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
            ),
            adapter: hash("ae4c7515fd2ae8bf4dfbd1987a2516fc3d1bb8238e8a65135aa3a29188a138fb"),
            prompts: hash("44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"),
        }
    );
    // The same ids with other texts.
    let others = with(harbour_desk::cases());
    let now = of(&others);
    assert_eq!(compared(&of(&example), &now).changed, [Part::Cases]);
}

/// The complete example has only plain letters and one whole number, no judge
/// and no attacker. These hashes are of what it lacks, worked out in the same
/// way, with `1e-7` for Python's `1e-07`.
#[test]
fn the_digest_of_an_eval_with_something_in_every_part_is_this() {
    let mut made = made();
    let note = json!(["ü\n\"", null, 0.5, 1e-7, 1e19, 1e300]);
    case(0, "note", note)(&mut made);
    let hash = |text: &str| Recorded(text.to_string());
    assert_eq!(
        digest_of(&made),
        Digest {
            eval: hash("8cd25ac7616763a9cb61c3e3d533bafb26d760e1c6e00335c3fa78816728614a"),
            cases: hash("5be582f796978deda6ca5f80309b25eda199bf371b7b253309af4a09b2d44eda"),
            validation_set: hash(
                "8d6788ef755684fabcadfae58d2def272cafce2ce6d6b25730ad06548f66549b"
            ),
            adapter: hash("7c77cd3e8f62c67c30500cdc0a3f3039a15db5e246f2ec437a96239ceb1085dc"),
            prompts: hash("fef0ffb01fea69fc306fd662d2d47631da1b9512cbe029d4f2fce35053325686"),
        }
    );
}

#[test]
fn the_same_definition_has_the_same_digest() {
    differs(&[], |_| ());
}

#[test]
fn how_a_value_is_written_does_not_matter() {
    differs(&[], eval_changes(&[("trials_per_case", json!(4.0))]));
    differs(&[], |made| {
        let cases = cases_of(made);
        cases[1]["assertions"][0]["multiple"] = json!(3.0);
    });
    // The order of the fields, where the type keeps one.
    let one: Value = serde_json::from_str(r#"{ "a": 1, "b": [ -0.0 ] }"#).unwrap();
    let other: Value = serde_json::from_str(r#"{"b":[0],"a":1.0}"#).unwrap();
    let with = |note: &Value| {
        let mut made = made();
        cases_of(&mut made)[0]["note"] = note.clone();
        digest_of(&made)
    };
    assert_eq!(with(&one), with(&other));
}

#[test]
fn two_values_that_are_not_the_same_never_look_alike() {
    let numbers = [
        "0",
        "1",
        "-1",
        "1.5",
        "0.1",
        "0.10000000000000002",
        "9007199254740993",
        "9007199254740992",
        "18446744073709551615",
        "1e19",
        "1e20",
        "1e38",
        "1e39",
        "1e300",
        "2e300",
        "-1e300",
        "\"1\"",
        "null",
        "[]",
        "{}",
        "[1]",
        "[[1]]",
        "\"\"",
        "true",
        "[1,2]",
        "[2,1]",
        "\"[1]\"",
        "{\"a\":1}",
        "{\"a\":\"1\"}",
        "{\"a\\\":1,\\\"b\":1}",
        "{\"a\":1,\"b\":1}",
    ];
    let digests: Vec<Digest> = numbers
        .iter()
        .map(|number| {
            let mut made = made();
            let value = serde_json::from_str(number).unwrap();
            made.project["eval"][0]["parameters"]["tone"] = value;
            digest_of(&made)
        })
        .collect();
    for (index, digest) in digests.iter().enumerate() {
        let twin = digests[..index].iter().position(|it| it == digest);
        assert_eq!(twin, None, "{}", numbers[index]);
    }
}

#[test]
fn what_makes_no_older_definition_leaves_the_digest_alone() {
    for (field, to) in [
        ("name", json!("Another name")),
        ("requirements", json!(["R1", "R1"])),
        ("budget", json!({ "amount": 5, "unit": "usd" })),
        ("roles.target.model", json!("model-b")),
        ("roles.target.provider", json!("another")),
        ("roles.judge.input_tokens", json!(1)),
        ("roles.attacker.output_tokens", json!(1)),
    ] {
        differs(&[], eval_changes(&[(field, to)]));
    }
    // Nor does the name of the project.
    differs(&[], |made| {
        made.project["project"]["name"] = json!("Another");
    });
}

#[test]
fn anything_else_in_the_evals_table_is_a_change_to_it() {
    for (field, to) in [
        ("assertions.stays-kind.question", json!("Is it kind?")),
        ("question", json!("Another question?")),
        ("parameters.tone", json!("gruff")),
        ("trials_per_case", json!(5)),
        ("metric", json!("pass_rate")),
        ("cases.id", json!("id")),
        ("roles.target.name", json!("Another field")),
        (
            "assertions.line-absent.name",
            json!("A name that isn't the eval's"),
        ),
    ] {
        differs(&[Part::Eval], eval_changes(&[(field, to)]));
    }
}

#[test]
fn a_case_that_the_run_plays_is_a_change_and_no_other_is() {
    for index in [0, 1, 2, 3] {
        differs(&[Part::Cases], case(index, "note", json!("New.")));
    }
    differs(&[], case(4, "note", json!("New.")));
    // The case isn't played for the eval, however its file goes on.
    differs(&[], |made| {
        let cases = cases_of(made);
        let more = json!({ "id": "one-more", "assertions": [] });
        cases.as_array_mut().unwrap().push(more);
    });
    let order = |made: &mut Made| {
        let cases = cases_of(made);
        cases.as_array_mut().unwrap().swap(0, 1);
    };
    differs(&[Part::Cases], order);
}

#[test]
fn an_entry_of_the_validation_set_is_a_change_when_a_judge_scores() {
    let entry = |made: &mut Made| {
        made.files.get_mut(VALIDATION_SET).unwrap()[1]["shown"] = json!("Leave.");
    };
    differs(&[Part::ValidationSet], entry);

    let unjudged = |made: &mut Made| {
        let selected = json!(["line-absent", "not-dearer"]);
        eval_changes(&[("cases.select.assertions", selected)])(made);
    };
    let mut run = made();
    unjudged(&mut run);
    let mut now = run.clone();
    entry(&mut now);
    assert_eq!(digest_of(&run), digest_of(&now));
    // The judge isn't asked, so its set and its prompt are gone.
    differs(&[Part::Eval, Part::ValidationSet, Part::Prompts], unjudged);
}

/// An approved exception allows it.
#[test]
fn a_judge_with_no_validation_set_has_an_empty_one() {
    for (field, to) in [
        ("judge", Value::Null),
        ("judge.validation_set", Value::Null),
    ] {
        differs(
            &[Part::Eval, Part::ValidationSet],
            eval_changes(&[(field, to)]),
        );
    }
}

#[test]
fn one_byte_of_the_adapters_files_is_a_change_to_the_adapter() {
    for path in [ADAPTER, PROMPT] {
        differs(&[Part::Adapter], |made| {
            made.contents.get_mut(path).unwrap()[0] += 1;
        });
    }
    // The content of one file in another is no longer the same.
    differs(&[Part::Adapter], |made| {
        let adapter = made.contents.remove(ADAPTER).unwrap();
        let prompt = made.contents.insert(PROMPT.into(), adapter).unwrap();
        made.contents.insert(ADAPTER.into(), prompt);
    });
    differs(&[Part::Adapter], |made| made.listed.clear());
    // Neither the order nor a file that nobody lists makes a difference.
    let mut both = made();
    both.listed.push("prompts/b.md".into());
    both.contents.insert("prompts/b.md".into(), b"b".to_vec());
    let mut turned = both.clone();
    turned.listed.reverse();
    turned.contents.insert("prompts/c.md".into(), b"c".to_vec());
    assert_eq!(digest_of(&both), digest_of(&turned));
}

#[test]
fn a_file_of_the_adapter_that_is_gone_makes_it_not_known() {
    for path in [ADAPTER, PROMPT] {
        is_not_known(&[Part::Adapter], |made| {
            made.contents.remove(path);
        });
    }
}

#[test]
fn one_letter_of_a_prompt_that_is_used_is_a_change() {
    differs(&[Part::Prompts], |made| {
        made.prompts.insert(Role::Judge, "Judge It.");
    });
    differs(&[Part::Prompts], |made| {
        made.prompts.insert(Role::Attacker, "Try It.");
    });
    // With no adaptive case, there is no attacker.
    let quiet = |attacker| {
        let mut made = made();
        case(1, "goal", Value::Null)(&mut made);
        made.prompts.insert(Role::Attacker, attacker);
        digest_of(&made).prompts
    };
    assert_eq!(quiet("Try it."), quiet("Try It."));
    assert_ne!(quiet("Try it."), digest_of(&made()).prompts);
}

/// The control case and the reference case are played too.
#[test]
fn an_adaptive_case_that_is_not_selected_needs_the_attackers_prompt() {
    for index in [2, 3] {
        let mut made = made();
        case(1, "goal", Value::Null)(&mut made);
        let without = digest_of(&made).prompts;
        case(index, "goal", json!("It sells umbrellas."))(&mut made);
        assert_ne!(digest_of(&made).prompts, without);
    }
}

#[test]
fn a_prompt_that_is_needed_and_is_not_there_is_not_known() {
    is_not_known(&[Part::Prompts], |made| {
        made.prompts.remove(&Role::Judge);
    });
}

const ALL: [Part; 5] = [
    Part::Eval,
    Part::Cases,
    Part::ValidationSet,
    Part::Adapter,
    Part::Prompts,
];

#[test]
fn an_eval_that_cannot_be_found_has_no_part_that_is_known() {
    is_not_known(&ALL, eval_changes(&[("slug", json!("another"))]));
    // Two evals with one id: nobody can say which one was run.
    is_not_known(&ALL, |made| {
        let eval = made.project["eval"][0].clone();
        made.project["eval"].as_array_mut().unwrap().push(eval);
    });
    let run = digest_of(&made());
    let with = |projects| Definitions {
        projects,
        ..definitions(example())
    };
    let not_toml = SourceFile::NotToml { line: None };
    let unread = BTreeMap::from([("the-chat.toml".to_string(), not_toml)]);
    let other = BTreeMap::from([("another.toml".to_string(), parsed(made().project))]);
    for root in [
        Folder::Missing,
        Folder::Open(with(Folder::Missing)),
        Folder::Open(with(Folder::Open(unread))),
        Folder::Open(with(Folder::Open(other))),
    ] {
        let now = digest_in(&root, &BTreeMap::new(), &made());
        let found = compared(&run, &now);
        assert_eq!((found.changed, found.not_known), (vec![], ALL.to_vec()));
    }
}

#[test]
fn a_file_that_cannot_be_read_makes_its_part_not_known() {
    is_not_known(&[Part::Cases, Part::Prompts], |made| {
        made.files.remove(CASES);
    });
    is_not_known(&[Part::ValidationSet], |made| {
        made.files.remove(VALIDATION_SET);
    });
    is_not_known(&[Part::ValidationSet], |made| {
        made.files.insert(VALIDATION_SET.into(), json!({}));
    });
    let private = after(eval_changes(&[(
        "judge.validation_set",
        json!("private:replies"),
    )]));
    assert_eq!(private.changed, [Part::Eval]);
    assert_eq!(private.not_known, [Part::ValidationSet]);
    // Nobody can say who scores, so nobody can say whether a judge is needed.
    let unknown = after(eval_changes(&[(
        "assertions.stays-kind.use",
        json!("magic"),
    )]));
    assert_eq!(unknown.changed, [Part::Eval]);
    assert_eq!(unknown.not_known, [Part::ValidationSet, Part::Prompts]);
    let no_adapter = after(|made| {
        eval_changes(&[("adapter", json!("../outside.ts"))])(made);
        // Not even when somebody hands over its hash.
        made.contents.insert("../outside.ts".into(), vec![]);
    });
    assert_eq!(no_adapter.changed, [Part::Eval]);
    assert_eq!(no_adapter.not_known, [Part::Adapter]);
}

#[test]
fn a_part_that_the_run_did_not_record_is_not_known() {
    let now = digest_of(&made());
    let run = Digest {
        cases: NotRecorded,
        ..now.clone()
    };
    for (run, now) in [(&run, &now), (&now, &run), (&run, &run)] {
        let found = compared(run, now);
        assert_eq!(
            (found.changed, found.not_known),
            (vec![], vec![Part::Cases])
        );
    }
}

#[test]
fn each_part_has_the_name_that_a_reader_sees() {
    let names = ALL.map(Part::name);
    assert_eq!(
        names,
        ["eval", "cases", "validation set", "adapter", "prompts"]
    );
}

#[test]
fn the_hash_of_a_file_is_its_sha_256() {
    assert_eq!(
        file_hash(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
