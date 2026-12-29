//! Who scored the trials, and whether the judge passed its own test.

use super::super::Answer;
use super::Ran;
use crate::catalogue::Scorer;
use crate::fields::listed;
use crate::finding::State;
use crate::prompts::judge_results;
use crate::records::Recorded;

/// Who scored it?
pub fn known(ran: &Ran) -> Answer {
    let scores = &ran.records.scores;
    let is_unknown = |scorer: &Recorded<Scorer>| *scorer == Recorded::NotRecorded;
    let unknown = scores.iter().filter(|it| is_unknown(&it.scorer)).count();
    let again = Some("Run the eval again.");
    match (scores.len(), unknown) {
        (0, _) => Answer::new(State::NotKnown, "No score is recorded.", again),
        (_, 0) => Answer::fine("Every score says what scored it."),
        (all, _) => {
            let sentence = format!("Of {all} scores, {unknown} have no recorded scorer.");
            Answer::new(State::NotKnown, sentence, again)
        }
    }
}

/// Did the scorer pass its own test?
pub fn tested(ran: &Ran) -> Answer {
    let scored_by = |scorer| -> Vec<&str> {
        let assertions = ran.selected().flat_map(|case| &case.assertions);
        let mut names: Vec<&str> = Vec::new();
        for assertion in assertions.filter(|it| it.scorer == scorer) {
            if !names.contains(&&*assertion.name) {
                names.push(&assertion.name);
            }
        }
        names
    };
    let results = judge_results(ran.records);
    let mut missed = Vec::new();
    let mut not_tested = Vec::new();
    let mut passed = Vec::new();
    for name in scored_by(Scorer::Judge) {
        match results.iter().find(|it| it.assertion == name) {
            Some(it) if it.right < it.asked => missed.push(format!(
                "{} of {} entries right for `{name}`",
                it.right, it.asked
            )),
            Some(it) if it.passed => passed.push(name),
            // One that isn't there has no entry, so its judge has not passed.
            Some(_) | None => not_tested.push(name),
        }
    }
    let by_a_person = scored_by(Scorer::Person);
    let mut sentences = Vec::new();
    if !missed.is_empty() {
        sentences.push(format!(
            "The judge did not pass its validation, so these scores are not counted: it got {}.",
            missed.join(", ")
        ));
    }
    if !not_tested.is_empty() {
        sentences.push(format!(
            "The judge was not asked about a whole validation set for {}.",
            listed(&not_tested)
        ));
    }
    if !by_a_person.is_empty() {
        sentences.push(format!(
            "A person scores {}, and Sonometer cannot test a person.",
            listed(&by_a_person)
        ));
    }
    let sentence = sentences.join(" ");
    if !missed.is_empty() {
        let needs = "Make the question or its verdicts clearer, or use another judge, and run the eval again.";
        return Answer::problem(sentence, needs);
    }
    if !not_tested.is_empty() {
        let needs = "Run the judge on its whole validation set.";
        return Answer::new(State::NotKnown, sentence, Some(needs));
    }
    if !by_a_person.is_empty() {
        return Answer::new(State::NotKnown, sentence, None);
    }
    Answer::fine(match passed.is_empty() {
        true => "Code scored every selected assertion, so there is no judge to test.".into(),
        false => format!(
            "The judge got every entry of its validation set right for {}.",
            listed(&passed)
        ),
    })
}
