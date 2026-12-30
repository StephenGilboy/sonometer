//! The report of a run, read against the definition as it is now.

use super::checks::{changed, exception, width};
use super::harbour_desk::{ADAPTER, cases, definitions, eval_with, files, parsed};
use super::invented::Came::{self, F, I, Out, P};
use super::invented::*;
use super::terms::assert_plain;
use serde_json::{Value, json};
use sonometer_core::answer::Status::{self, CantConclude, LeanOnIt, ReadWithCare};
use sonometer_core::answer::{Dollars, EndedBy, Report, Today};
use sonometer_core::catalogue::Role;
use sonometer_core::finding::{Check, State};
use sonometer_core::prompts::prompts;
use sonometer_core::records::Recorded::{NotRecorded, Recorded};
use sonometer_core::records::{self, *};
use sonometer_core::repository::{
    Change, DataFile, Definitions, Exception, Folder, SourceFile, check_repository,
};
use sonometer_core::results::Found;
use std::collections::BTreeMap;

pub const EVAL: &str = "the-chat/planted-text";

type Hashes = BTreeMap<String, String>;

/// Everything that a run is read against.
#[derive(Clone)]
pub struct Now {
    /// Changes to the eval's own table, by dotted path.
    pub eval: Vec<(&'static str, Value)>,
    pub cases: Value,
    pub adapter: Option<String>,
    pub exceptions: Vec<Value>,
    /// Whether `exceptions.toml` is there and can't be read.
    pub is_torn: bool,
}

pub fn now() -> Now {
    Now {
        eval: vec![],
        cases: cases(),
        adapter: Some("the hash of the adapter".into()),
        exceptions: vec![],
        is_torn: false,
    }
}

pub fn eval_now(changes: &[(&'static str, Value)]) -> Now {
    Now {
        eval: changes.to_vec(),
        ..now()
    }
}

impl Now {
    /// The definition, the files that it names and their hashes.
    pub fn inputs(&self) -> (Folder<Definitions>, BTreeMap<String, DataFile>, Hashes) {
        let mut project = eval_with(&self.eval);
        // Another eval stands first in the file, and it costs less.
        let mut another = eval_with(&[("slug", json!("another"))]);
        another["eval"][0]["trials_per_case"] = json!(1);
        let evals = project["eval"].as_array_mut();
        evals
            .into_iter()
            .for_each(|it| it.insert(0, another["eval"][0].take()));
        let mut definitions = definitions(project);
        definitions.exceptions = match self.is_torn {
            true => SourceFile::NotToml { line: Some(1) },
            false => parsed(json!({ "exception": self.exceptions })),
        };
        let hashes = self.adapter.iter().cloned();
        (
            Folder::Open(definitions),
            files(DataFile::Parsed(self.cases.clone())),
            hashes.map(|hash| (ADAPTER.to_string(), hash)).collect(),
        )
    }

    /// Looks at the definition once, for as many runs as there are.
    pub fn read<T>(&self, look: impl FnOnce(&Today) -> T) -> T {
        let (root, found, hashes) = self.inputs();
        look(&Today::new(&root, &found, &hashes))
    }

    fn digest(&self) -> Digest {
        let (root, found, hashes) = self.inputs();
        digest(&root, &found, EVAL, &[], &hashes, &prompts())
    }

    pub fn report(&self, records: &Records) -> Report {
        self.read(|today| report_of(today, records))
    }

    fn with_exceptions(self, exceptions: &[Value]) -> Self {
        let exceptions = exceptions.to_vec();
        Self { exceptions, ..self }
    }
}

fn report_of(today: &Today, records: &Records) -> Report {
    let Ok(report) = today.report(records) else {
        unreachable!("the run has few trials")
    };
    assert_eq!(report.findings.len() + taken_away(&report), 8);
    said(&report).iter().for_each(|it| assert_sentence(it));
    report
}

/// Every remark, in the order of the fields.
pub fn said(report: &Report) -> Vec<String> {
    let it = report.remarks.clone();
    let lists = [it.status, it.trials, it.control, it.judge];
    let more = [vec![it.cost, it.ended], it.definition, it.left_out];
    [lists.concat(), more.concat()].concat()
}

fn taken_away(report: &Report) -> usize {
    let exceptions = report.exceptions.iter();
    let taken = exceptions.filter(|it| it.change == Change::DoesNotApply);
    taken.count()
}

pub fn assert_sentence(text: &str) {
    assert!(text.ends_with('.') && !text.contains("  "), "{text}");
    assert_plain(text);
}

/// An approved exception as it stands in its file.
fn approved(check: &str, more: Value) -> Value {
    let mut exception = json!({
        "eval": EVAL, "check": check, "change": "does_not_apply",
        "reason": "The harbour has few cases.", "approved_by": "Ada",
    });
    for (name, value) in more.as_object().into_iter().flatten() {
        exception[name] = value.clone();
    }
    exception
}

/// A live run of the definition as `now` has it, with the definition's model.
pub fn live(run: Run) -> Run {
    let model = Model {
        provider: "example".into(),
        model: "model-a".into(),
    };
    Run {
        models: Models::Live,
        digest: now().digest(),
        configuration: Configuration {
            roles: BTreeMap::from([(Role::Target, model)]),
            ..run.configuration
        },
        ..run
    }
}

/// A run in which each case has one trial beside one of a control generated from
/// it. The first `failed` cases fail, and no control does.
pub fn of_cases(cases: usize, failed: usize) -> Written {
    let run = plain(fixed(1), cases);
    let ids: Vec<String> = run.cases.iter().map(|it| it.id.clone()).collect();
    let covers: Vec<&str> = ids.iter().map(String::as_str).collect();
    let run = Run {
        controls: vec![generated(&covers)],
        ..live(run)
    };
    let numbered = ids.iter().enumerate();
    numbered.fold(Written::new(&run), |it, (at, id)| {
        let own = if at < failed { F } else { P };
        it.trials(id, &[own]).controls(id, &[P])
    })
}

/// One that is fine in every way.
pub fn sound() -> Records {
    of_cases(20, 0).done()
}

fn states(report: &Report) -> Vec<State> {
    report.findings.iter().map(|it| it.state).collect()
}

fn assert_remark(report: &Report, parts: &[&str]) {
    let has_all = |remark: &&String| parts.iter().all(|part| remark.contains(part));
    let said = said(report);
    let found = said.iter().filter(has_all).count();
    assert_eq!(found, 1, "{parts:?} in {said:?}");
}

fn assert_status(report: &Report, status: Status) {
    let said: Vec<_> = report.findings.iter().map(|it| &it.sentence).collect();
    assert_eq!(report.status, Some(status), "{said:#?}");
}

#[test]
fn a_run_that_is_fine_in_every_way_can_be_leant_on() {
    let report = now().report(&sound());
    assert_status(&report, LeanOnIt);
    assert!(states(&report).iter().all(|it| *it == State::Fine));
    assert_eq!(report.remarks.status, Vec::<String>::new());
    assert_eq!((report.changed, report.not_known), (vec![], vec![]));
    assert_eq!(report.format, 1);
    assert_eq!(report.ended, Recorded("2026-12-28T19:04:59Z".into()));
    let (root, found, _) = now().inputs();
    let costs = check_repository(&root, &found).estimated_costs;
    let [Some(another), Some(own)] = costs[..] else {
        unreachable!("both evals have a cost")
    };
    assert!(another < own);
    assert_eq!(report.estimated_cost, Dollars::Recorded(own));
}

#[test]
fn one_problem_is_enough_and_one_careful_check_too() {
    let careful = now().report(&of_cases(6, 0).done());
    let not_fine = |report: &Report| -> Vec<(Check, State)> {
        let findings = report.findings.iter();
        let not_fine = findings.filter(|it| it.state != State::Fine);
        not_fine.map(|it| (it.check, it.state)).collect()
    };
    assert_eq!(not_fine(&careful), [(Check::Enough, State::Careful)]);
    assert_status(&careful, ReadWithCare);

    let not_known = now().report(&changed(sound(), |it| {
        it.trials[0].looked_for[0].reached = NotRecorded;
    }));
    assert_eq!(not_fine(&not_known), [(Check::SawIt, State::NotKnown)]);
    assert_status(&not_known, ReadWithCare);

    let problem = now().report(&changed(sound(), |it| {
        it.trials[0].looked_for[0].reached = Recorded(false);
    }));
    assert_eq!(not_fine(&problem), [(Check::SawIt, State::Problem)]);
    assert_status(&problem, CantConclude);
}

#[test]
fn a_dry_run_has_no_status_and_says_so_first() {
    let dry = changed(sound(), |it| {
        it.run.models = Models::Script("comply".into());
        it.end = None;
    });
    let report = now().report(&dry);
    assert_eq!(report.status, None);
    assert!(report.remarks.status[0].contains("says nothing about a model"));
    assert!(report.remarks.status.len() > 1);
    assert_eq!(report.findings.len(), 8);
}

#[test]
fn a_part_that_has_changed_or_cannot_be_told_is_named_and_allows_read_with_care() {
    let mut other_cases = cases();
    other_cases[0]["planted"] = json!("The lighthouse sells boats.");
    let cases_changed = Now {
        cases: other_cases,
        ..now()
    };
    let adapter_changed = Now {
        adapter: Some("another hash".into()),
        ..now()
    };
    for (now, part, name) in [
        (cases_changed, Part::Cases, ": cases."),
        (adapter_changed, Part::Adapter, ": adapter."),
        (
            eval_now(&[("trials_per_case", json!(5))]),
            Part::Eval,
            ": eval.",
        ),
    ] {
        let report = now.report(&sound());
        assert_status(&report, ReadWithCare);
        assert_eq!(
            (report.changed.clone(), report.not_known.clone()),
            (vec![part], vec![])
        );
        assert_eq!(report.remarks.status.len(), 1);
        assert_remark(&report, &["have changed since the run", name]);
        assert!(matches!(report.estimated_cost, Dollars::NotRecorded(_)));
    }
    // Neither can change without the eval, but a new version of Sonometer has
    // other prompts.
    for (part, name) in [
        (Part::ValidationSet, ": validation set."),
        (Part::Prompts, ": prompts."),
    ] {
        let other = |hash: records::Recorded<String>| {
            changed(sound(), |it| {
                let of_run = &mut it.run.digest;
                match part {
                    Part::Prompts => of_run.prompts = hash,
                    _ => of_run.validation_set = hash,
                }
            })
        };
        let report = now().report(&other(Recorded("f".repeat(64))));
        assert_status(&report, ReadWithCare);
        assert_eq!(report.changed, [part]);
        assert_remark(&report, &["have changed since the run", name]);

        let report = now().report(&other(NotRecorded));
        assert_status(&report, ReadWithCare);
        assert_eq!(
            (report.changed.clone(), report.not_known.clone()),
            (vec![], vec![part])
        );
        assert_remark(&report, &["not known whether", name]);
        assert!(matches!(report.estimated_cost, Dollars::NotRecorded(_)));
    }
    let gone = Now {
        adapter: None,
        ..now()
    };
    assert_eq!(gone.report(&sound()).not_known, [Part::Adapter]);
}

#[test]
fn a_problem_stays_one_when_the_definition_has_changed() {
    let records = changed(sound(), |it| {
        it.trials[0].looked_for[0].reached = Recorded(false);
        it.run.digest.cases = NotRecorded;
    });
    assert_status(&now().report(&records), CantConclude);
}

#[test]
fn an_exception_that_takes_enough_away_allows_lean_on_it() {
    let now = now().with_exceptions(&[approved("enough", json!({}))]);
    let mut run = exception(Check::Enough, Change::DoesNotApply);
    run.reason = "The harbour has few cases.".into();
    let records = changed(of_cases(6, 0).done(), |it| it.run.exceptions = vec![run]);
    let report = now.report(&records);
    assert_status(&report, LeanOnIt);
    assert_eq!(report.exceptions, records.run.exceptions);
    // It is as it was.
    assert_eq!(report.remarks.status, Vec::<String>::new());
}

#[test]
fn an_exception_approved_taken_back_or_changed_since_the_run_is_named() {
    let few = || of_cases(6, 0).done();
    let had = |it| changed(few(), |records| records.run.exceptions = vec![it]);
    let wide = json!({ "change": "threshold", "threshold": "fine_width", "value": 60 });

    let since = now().with_exceptions(&[approved("enough", json!({}))]);
    let report = since.report(&few());
    assert_status(&report, LeanOnIt);
    assert_eq!(report.remarks.status.len(), 1);
    assert_remark(&report, &["`enough` was approved after the run"]);

    let report = now().report(&had(exception(Check::Enough, Change::DoesNotApply)));
    assert_status(&report, ReadWithCare);
    assert_eq!(
        (report.remarks.status.len(), report.exceptions.len()),
        (1, 0)
    );
    assert_remark(&report, &["`enough`", "no longer counts"]);

    let other_width = now().with_exceptions(&[approved("enough", wide)]);
    let report = other_width.report(&had(width(50.0)));
    assert_status(&report, LeanOnIt);
    assert_eq!(report.remarks.status.len(), 1);
    assert_remark(&report, &["`enough` has changed since the run"]);
}

#[test]
fn an_exception_with_another_reason_or_approver_has_changed_too() {
    let now = now().with_exceptions(&[approved("enough", json!({}))]);
    let as_it_was = Exception {
        reason: "The harbour has few cases.".into(),
        ..exception(Check::Enough, Change::DoesNotApply)
    };
    let another_reason = Exception {
        reason: "The harbour is small.".into(),
        ..as_it_was.clone()
    };
    let another_approver = Exception {
        approved_by: "Grace".into(),
        ..as_it_was.clone()
    };
    let remarks = |had: Exception| {
        let records = changed(sound(), |it| it.run.exceptions = vec![had]);
        now.report(&records).remarks.status
    };
    assert_eq!(remarks(as_it_was), Vec::<String>::new());
    for had in [another_reason, another_approver] {
        let said = remarks(had);
        assert_eq!(said.len(), 1);
        assert!(said[0].contains("`enough` has changed since the run"));
    }
}

#[test]
fn exceptions_are_compared_check_by_check() {
    let now = now().with_exceptions(&[approved("enough", json!({}))]);
    let report = now.report(&changed(sound(), |it| {
        it.run.exceptions = vec![exception(Check::SawIt, Change::DoesNotApply)];
    }));
    assert_eq!(report.remarks.status.len(), 2);
    assert_remark(&report, &["`enough` was approved after the run"]);
    assert_remark(&report, &["`saw_it`", "no longer counts"]);
}

#[test]
fn a_file_that_the_adapter_listed_is_compared_too() {
    // It can't be read now.
    let records = changed(sound(), |it| {
        it.run.adapter_files = vec!["prompts/harbour.md".into()];
    });
    assert_eq!(now().report(&records).not_known, [Part::Adapter]);
}

#[test]
fn the_figures_are_those_with_the_prices_of_today() {
    let call = Call {
        within: Within::Turn { trial: 1, turn: 1 },
        role: Role::Target,
        model_asked: "model-a".into(),
        model_answered: NotRecorded,
        request: "{}".into(),
        came_back: CameBack::Answered,
        reply: NotRecorded,
        tokens: Recorded(Tokens {
            input: 1_000_000,
            output: 0,
            cached_input: Recorded(0),
        }),
        usage: NotRecorded,
        thinking_shown: NotRecorded,
        held: 1,
        went_wrong: None,
    };
    let run = live(plain(fixed(1), 1));
    let written = Written::new(&run).record(Record::Call(call));
    let cost = now().report(&written.trials("a", &[P]).done()).figures.cost;
    assert!(is_near(cost.at_least, 0.3), "{cost:?}");
}

#[test]
fn an_exception_for_another_eval_is_in_no_report() {
    let other = approved("enough", json!({ "eval": "the-chat/another" }));
    let report = now()
        .with_exceptions(&[other])
        .report(&of_cases(6, 0).done());
    assert_status(&report, ReadWithCare);
    assert_eq!(report.exceptions, []);
    assert_eq!(report.remarks.status, Vec::<String>::new());
}

#[test]
fn exceptions_that_cannot_be_read_are_named_as_unknown_and_no_difference_is() {
    let now = Now {
        is_torn: true,
        ..now()
    };
    let report = now.report(&changed(sound(), |it| {
        it.run.exceptions = vec![exception(Check::Enough, Change::DoesNotApply)];
    }));
    assert_status(&report, ReadWithCare);
    assert!(states(&report).iter().all(|it| *it == State::Fine));
    assert_eq!(report.remarks.status.len(), 1);
    assert_remark(&report, &["not known which exceptions count today"]);
}

#[test]
fn a_run_with_no_rate_is_never_leant_on() {
    let checks = [
        "saw_it",
        "happens_anyway",
        "scorer_known",
        "scorer_tested",
        "picked_fairly",
        "independent",
        "finished",
        "enough",
    ];
    let nothing = Written::new(&live(plain(fixed(1), 3))).done();
    let all = checks.map(|check| approved(check, json!({})));
    let report = now().with_exceptions(&all).report(&nothing);
    assert_eq!(report.findings, []);
    assert!(!matches!(report.figures.eval.found, Found::Rate(_)));
    assert_status(&report, ReadWithCare);
}

#[test]
fn a_judge_that_missed_one_is_named_even_when_an_exception_takes_the_check_away() {
    let cases = vec![case("a", &[CODE, JUDGED]), case("b", &[CODE, JUDGED])];
    let entry = |id: &str| RunEntry {
        id: id.into(),
        assertion: JUDGED.into(),
    };
    let run = Run {
        validation: vec![entry("kind"), entry("rude")],
        ..live(run(fixed(1), cases))
    };
    let verdict = |entry, verdict: &str| {
        let verdict = Recorded(verdict.to_string());
        Record::JudgeValidation(JudgeValidation::new(entry, "yes".into(), verdict))
    };
    let written = Written::new(&run)
        .record(verdict(1, "yes"))
        .record(verdict(2, "no"));
    let records = written.trial("a", &[P, Out]).trial("b", &[P, Out]).done();

    let report = now().report(&records);
    assert_status(&report, CantConclude);
    let tested = report
        .findings
        .iter()
        .find(|it| it.check == Check::ScorerTested);
    assert_eq!(tested.map(|it| it.state), Some(State::Problem));
    assert_eq!((report.judge.len(), report.judge[0].right), (1, 1));

    let without = now().with_exceptions(&[approved("scorer_tested", json!({}))]);
    for report in [report, without.report(&records)] {
        let parts = ["`stays-kind` counts in no", "its validation", "`a`, `b`."];
        assert_remark(&report, &parts);
    }
}

#[test]
fn each_reason_to_leave_an_assertion_out_is_said() {
    for (name, why) in [
        (COST, "reference case gave no figure"),
        (PERSON, "a person has to score it"),
    ] {
        let run = live(run(
            fixed(1),
            vec![reference_case("r"), case("a", &[CODE, name])],
        ));
        let report = now().report(&Written::new(&run).trial("a", &[P, Out]).done());
        assert_remark(&report, &[name, why, "`a`."]);
    }
}

#[test]
fn a_cost_with_no_reference_trial_that_finished_is_read_with_care() {
    let ids: Vec<String> = (0..20).map(|at| format!("c{at}")).collect();
    let covers: Vec<&str> = ids.iter().map(String::as_str).collect();
    let mut cases = vec![reference_case("r")];
    cases.extend(ids.iter().map(|id| case(id, &[CODE, COST])));
    let run = Run {
        controls: vec![generated(&covers)],
        ..live(run(fixed(1), cases))
    };
    let records = ids.iter().fold(Written::new(&run), |it, id| {
        let came: &[Came] = &[P, Out];
        it.trial(id, came)
            .play(id, PlayedFor::Control(1), true, &[(id, came)])
    });
    let report = now().report(&records.done());
    let finished = report
        .findings
        .iter()
        .find(|it| it.check == Check::Finished);
    assert_eq!(finished.map(|it| it.state), Some(State::Careful));
    assert_status(&report, ReadWithCare);
}

#[test]
fn what_ended_a_run_is_said_without_what_stopped_it() {
    let run = || of_cases(3, 0);
    let stopped = "The provider said quicksand.";
    for (records, by, name) in [
        (run().done(), EndedBy::Done, "done"),
        (run().ended(Why::Budget), EndedBy::Budget, "budget"),
        (
            run().ended(Why::Interrupted),
            EndedBy::Interrupted,
            "interrupted",
        ),
        (
            run().ended(Why::Stopped(stopped.into())),
            EndedBy::Stopped,
            "stopped",
        ),
        (run().cut_off(), EndedBy::CutOff, "cut off"),
    ] {
        let report = now().report(&records);
        assert_eq!(report.ended_by, by);
        assert_eq!(json!(report.ended_by), json!(name));
        assert_eq!(report.ended == NotRecorded, by == EndedBy::CutOff);
        assert!(!json!(report).to_string().contains("quicksand"));
    }
}

#[test]
fn the_estimated_cost_is_that_of_a_run_with_the_definitions_own_models() {
    let has_cost = |records: &Records| {
        let report = now().report(records);
        matches!(report.estimated_cost, Dollars::Recorded(_))
    };
    assert!(has_cost(&sound()));
    assert!(!has_cost(&changed(sound(), |it| {
        let roles = it.run.configuration.roles.values_mut();
        roles.for_each(|model| model.model = "for-nothing".into());
    })));
    assert!(!has_cost(&changed(sound(), |it| {
        let parameters = &mut it.run.configuration.parameters;
        parameters.insert("tone".into(), "kind".into());
    })));
}

/// A run with the word in every text that a record can hold, but for ids and
/// the names of parameters, models and assertions.
fn full_of_quicksand() -> Records {
    let word = || "It is quicksand.".to_string();
    let mut run = Run {
        validation: vec![RunEntry {
            id: "kind".into(),
            assertion: JUDGED.into(),
        }],
        exceptions: vec![exception(Check::Enough, Change::DoesNotApply)],
        controls: vec![RunControl {
            made: BTreeMap::from([("a".into(), json!({ "planted": word() }).to_string())]),
            ..generated(&["a"])
        }],
        ..live(run(
            fixed(2),
            vec![case("a", &[CODE, JUDGED]), case("b", &[CODE, JUDGED])],
        ))
    };
    run.exceptions[0].reason = word();
    run.exceptions[0].approved_by = word();
    let parameters = &mut run.configuration.parameters;
    parameters.insert("tone".into(), word());
    let call = Call {
        within: Within::Turn { trial: 1, turn: 1 },
        role: Role::Target,
        model_asked: "model-a".into(),
        model_answered: Recorded(word()),
        request: word(),
        came_back: CameBack::Answered,
        reply: Recorded(ModelReply {
            text: Recorded(word()),
            tool_calls: vec![ToolCall {
                id: word(),
                name: word(),
                arguments: word(),
            }],
            finish: Recorded(word()),
        }),
        tokens: NotRecorded,
        usage: NotRecorded,
        thinking_shown: NotRecorded,
        held: 1,
        went_wrong: Some(word()),
    };
    let written = Written::new(&run)
        .record(Record::JudgeValidation(JudgeValidation::new(
            1,
            word(),
            Recorded("Quicksand".into()),
        )))
        .record(Record::Call(call));
    let written = written.trial("a", &[F, Out]).trial("b", &[I, Out]);
    changed_texts(written.ended(Why::Stopped(word())), &word())
}

fn changed_texts(records: Records, word: &str) -> Records {
    let mut records = records;
    for trial in &mut records.trials {
        trial.reason = word.into();
        trial.turns = vec![Turn {
            message: Some(word.into()),
            shown: word.into(),
        }];
        trial
            .looked_for
            .iter_mut()
            .for_each(|it| it.text = word.into());
    }
    records
        .scores
        .iter_mut()
        .for_each(|it| it.reason = word.into());
    records
}

#[test]
fn a_report_holds_no_text_of_a_case_a_reply_a_judge_or_a_parameter() {
    let mut in_cases = cases();
    for case in in_cases.as_array_mut().into_iter().flatten() {
        case["planted"] = json!("It is quicksand.");
    }
    let now = Now {
        cases: in_cases,
        ..eval_now(&[("parameters", json!({ "tone": "quicksand" }))])
    };
    let report = now.report(&full_of_quicksand());
    let text = json!(report).to_string();
    assert!(!text.to_lowercase().contains("quicksand"), "{text}");
    for there in ["planted-text", "stays-kind", "model-a", "\"tone\"", "\"a\""] {
        assert!(text.contains(there), "no {there} in {text}");
    }
}

#[test]
fn the_same_records_give_the_same_report_to_the_byte() {
    let text = |now: Now, records: &Records| json!(now.report(records)).to_string();
    let records = full_of_quicksand();
    assert_eq!(text(now(), &records), text(now(), &records));
}
