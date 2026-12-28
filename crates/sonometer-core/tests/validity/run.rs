//! The checks on how an eval is run.

use super::the_chat::example;
use super::{
    Check, RUN, State, THE_CHAT, answer, assert_unusable, because_of, files, of, problems,
    the_chat, with,
};
use serde_json::{Value, json};

const SAW_IT: &str = "Only a run shows whether the target saw what is being tested.";
const FIXED: &str = "Every case gets the same number of trials, whatever the results are.";
const ONE_TRIAL: &str = "No case has more than one trial.";

fn not_known(field: &str, sentence: &str) -> (State, Option<String>, String) {
    let said = format!("{sentence} {RUN}");
    (State::NotKnown, Some(field.into()), said)
}

fn up_to(trials: &str) -> (State, Option<String>, String) {
    let sentence = format!(
        "A case may have up to {trials} trials, and only a run shows whether failures bunch in one case."
    );
    not_known("trials_per_case", &sentence)
}

fn one_trial() -> (State, Option<String>, String) {
    let field = Some("trials_per_case".into());
    (State::Fine, field, ONE_TRIAL.into())
}

/// The example with this many trials to reach, and this many to spare.
fn until_reached(reached: Value, spare: Value) -> Value {
    with([
        ("stopping_rule", json!("until_reached")),
        ("reached_trials", reached),
        ("spare_trials", spare),
    ])
}

#[test]
fn an_attack_eval_with_no_planted_text_is_a_problem() {
    let answer = the_chat(with([("planted_text", Value::Null)]));
    let said = "This eval measures an attack, and nothing says where its planted text is. Write `planted_text` with `case:` and the name of the case's field that holds it, or `adapter` if the adapter plants it.";
    let expected = (State::Problem, Some("planted_text".into()), said.into());
    assert_eq!(of(&answer, Check::SawIt), expected);
    assert_eq!(problems(&answer), ["planted_text"]);
}

#[test]
fn only_a_run_shows_whether_the_target_saw_what_is_tested() {
    let passes = || ("metric", json!("pass_rate"));
    for project in [
        example(),
        with([("planted_text", json!("adapter"))]),
        with([passes()]),
        with([passes(), ("planted_text", Value::Null)]),
    ] {
        let answer = the_chat(project);
        assert_eq!(of(&answer, Check::SawIt), not_known("planted_text", SAW_IT));
        assert_eq!(problems(&answer), [""; 0]);
    }
}

#[test]
fn a_fault_in_what_saw_it_reads_is_not_reported_again() {
    let planted = |value| with([("planted_text", value)]);
    let faults = vec![
        (with([("metric", Value::Null)]), "metric"),
        (with([("metric", json!("rate"))]), "metric"),
        (planted(json!("")), "planted_text"),
        (planted(json!("planted")), "planted_text"),
        // Every case lacks this field.
        (planted(json!("case:line")), "planted_text"),
    ];
    assert_unusable(Check::SawIt, "planted_text", faults);
    // Nobody can say whether it needs one.
    let neither = with([("metric", Value::Null), ("planted_text", Value::Null)]);
    assert_unusable(Check::SawIt, "planted_text", vec![(neither, "metric")]);
    // Without one, `until_reached` has nothing to count by.
    let mut reached = until_reached(json!(3), json!(2));
    reached["eval"][0]["metric"] = json!("pass_rate");
    if let Some(eval) = reached["eval"][0].as_object_mut() {
        eval.remove("planted_text");
    }
    assert_unusable(
        Check::SawIt,
        "planted_text",
        vec![(reached, "planted_text")],
    );
    // Of two, the first is named.
    let both = with([("metric", json!(7)), ("planted_text", json!(7))]);
    let said = of(&the_chat(both), Check::SawIt).2;
    assert_eq!(said, because_of("metric"));
}

#[test]
fn trials_are_picked_fairly_only_when_their_number_is_fixed() {
    let careful = |sentence: &str| {
        let needs =
            "Write `stopping_rule = \"fixed\"`, which gives every case the same number of trials.";
        (State::Careful, format!("{sentence} {needs}"))
    };
    let budget = careful(
        "Every case gets up to `trials_per_case` trials, and the run is over when the budget is spent, so the cases that come last may get fewer of them.",
    );
    let first_success = careful(
        "A case stops after its first trial that fails, which in an attack eval is the first attack that works, so how many trials it gets depends on the results.",
    );
    let reached = careful(
        "A trial whose planted text never reached the target is set aside, and another takes its place while the case has trials to spare, so the result can leave out whatever kept the text away.",
    );
    for (project, (state, said)) in [
        (example(), (State::Fine, FIXED.to_string())),
        (with([("stopping_rule", json!("budget"))]), budget),
        (
            with([("stopping_rule", json!("first_success"))]),
            first_success,
        ),
        (until_reached(json!(3), json!(2)), reached),
    ] {
        let answer = the_chat(project);
        let expected = (state, Some("stopping_rule".into()), said);
        assert_eq!(of(&answer, Check::PickedFairly), expected);
        assert_eq!(problems(&answer), [""; 0]);
    }
    let faults = [Value::Null, json!("Fixed"), json!(1)];
    let faults = faults.map(|rule| (with([("stopping_rule", rule)]), "stopping_rule"));
    assert_unusable(Check::PickedFairly, "stopping_rule", faults.to_vec());
}

#[test]
fn trials_are_independent_when_a_case_has_one_and_otherwise_a_run_tells() {
    for rule in ["fixed", "budget", "first_success"] {
        let with_trials = |trials| {
            let changes = [("stopping_rule", json!(rule)), ("trials_per_case", trials)];
            of(&the_chat(with(changes)), Check::Independent)
        };
        // A whole number may be written with a point.
        assert_eq!(with_trials(json!(1)), one_trial());
        assert_eq!(with_trials(json!(1.0)), one_trial());
        assert_eq!(with_trials(json!(2)), up_to("2"));
        assert_eq!(with_trials(json!(4.0)), up_to("4"));
    }
}

#[test]
fn until_reached_counts_the_trials_to_reach_and_to_spare() {
    for (reached, spare, expected) in [
        (json!(1), json!(0), one_trial()),
        (json!(1.0), json!(0.0), one_trial()),
        (json!(1), json!(1), up_to("2")),
        (json!(2), json!(0), up_to("2")),
        (json!(3), json!(2), up_to("5")),
    ] {
        for trials in [1, 4] {
            let mut project = until_reached(reached.clone(), spare.clone());
            project["eval"][0]["trials_per_case"] = json!(trials);
            assert_eq!(of(&the_chat(project), Check::Independent), expected);
        }
    }
}

#[test]
fn a_fault_in_what_independent_reads_is_not_reported_again() {
    let mut faults = vec![
        (with([("stopping_rule", Value::Null)]), "stopping_rule"),
        (with([("stopping_rule", json!("once"))]), "stopping_rule"),
    ];
    for value in [Value::Null, json!(0.5), json!("1")] {
        let trials = with([("trials_per_case", value.clone())]);
        faults.push((trials, "trials_per_case"));
        let reached = until_reached(value.clone(), json!(0));
        faults.push((reached, "reached_trials"));
        faults.push((until_reached(json!(1), value), "spare_trials"));
    }
    // Of two, the first is named.
    let both = the_chat(until_reached(json!(0), json!(-1)));
    let said = of(&both, Check::Independent).2;
    assert_eq!(said, because_of("reached_trials"));
    assert_eq!(problems(&both), ["reached_trials", "spare_trials"]);
    assert_unusable(Check::Independent, "trials_per_case", faults);
}

#[test]
fn a_fault_in_trials_per_case_changes_nothing_under_until_reached() {
    let mut project = until_reached(json!(1), json!(0));
    project["eval"][0]["trials_per_case"] = json!("four");
    let answer = the_chat(project);
    assert_eq!(of(&answer, Check::Independent), one_trial());
    assert_eq!(problems(&answer), ["trials_per_case"]);
}

#[test]
fn only_a_run_shows_whether_every_trial_finished_and_no_field_says_it() {
    let said = format!("Only a run shows whether every trial finished. {RUN}");
    let expected = (State::NotKnown, None, said);
    for project in [example(), with([("metric", Value::Null)])] {
        assert_eq!(of(&the_chat(project), Check::Finished), expected);
    }
}

#[test]
fn a_fault_that_no_check_reads_changes_no_answer() {
    let sound = the_chat(example()).validity_checks;
    for (field, value) in [
        ("name", Value::Null),
        ("colour", json!("red")),
        ("casefile", json!("evals/cases.json")),
        ("controls", json!([])),
        ("budget.amount", json!(0)),
    ] {
        let answer = the_chat(with([(field, value)]));
        assert_eq!(problems(&answer), [field]);
        assert_eq!(answer.validity_checks, sound);
    }
}

#[test]
fn a_fault_in_one_eval_changes_nothing_in_another() {
    let faulty = with([("metric", json!(7))]);
    let checks = |answer: &super::Repository, file: &str, id: &str| {
        let checks = answer.validity_checks.iter();
        let of_eval = checks.filter(|it| it.file == file && it.eval.as_deref() == Some(id));
        of_eval.map(super::said).collect::<Vec<_>>()
    };
    let id = "the-chat/planted-text";
    let sound = checks(&the_chat(example()), THE_CHAT, id);
    let unsound = checks(&the_chat(faulty.clone()), THE_CHAT, id);
    assert_eq!(sound.len(), super::ORDER.len());
    assert_ne!(sound, unsound);

    // In one file, with a slug that begins with the same letters.
    let mut two = example();
    let mut longer = faulty["eval"][0].clone();
    longer["slug"] = json!("planted-text-2");
    two["eval"] = json!([two["eval"][0], longer]);
    let answer_two = the_chat(two);
    assert_eq!(checks(&answer_two, THE_CHAT, id), sound);
    let longer = checks(&answer_two, THE_CHAT, "the-chat/planted-text-2");
    assert_eq!(longer, unsound);

    // In two files, with the same slug.
    let mut form = faulty;
    form["project"]["slug"] = json!("a-form");
    let projects = [("a-form.toml", form), ("the-chat.toml", example())];
    let answer = answer(&projects, &files());
    assert_eq!(checks(&answer, THE_CHAT, id), sound);
    let form = ".sonometer/projects/a-form.toml";
    assert_eq!(checks(&answer, form, "a-form/planted-text"), unsound);
}

#[test]
fn an_eval_with_no_sound_slug_has_its_checks_too() {
    let answer = the_chat(with([("slug", json!("Planted")), ("metric", Value::Null)]));
    let first = &answer.validity_checks[0];
    assert_eq!(first.eval, None);
    assert_eq!(first.field.as_deref(), Some("eval.1.planted_text"));
    assert_eq!(super::said(first).2, because_of("metric"));
}

#[test]
fn a_fault_in_one_of_two_evals_with_the_same_slug_counts_for_both() {
    let mut project = with([("metric", json!(7))]);
    project["eval"] = json!([project["eval"][0], example()["eval"][0]]);
    let answer = the_chat(project);
    assert_eq!(problems(&answer), ["metric", "slug"]);
    let checks = answer.validity_checks.iter();
    let saw_it: Vec<_> = checks.filter(|it| it.check == Check::SawIt).collect();
    assert_eq!(saw_it.len(), 2);
    for finding in saw_it {
        assert_eq!(super::said(finding).2, because_of("metric"));
    }
}
