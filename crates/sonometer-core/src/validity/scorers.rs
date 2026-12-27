//! What depends on who scores the assertions that an eval selects.

use super::Answer;
use crate::catalogue::Scorer;
use crate::fields::listed;
use crate::finding::State;
use crate::project::{Definition, Scoring, Unusable, use_advice};

/// Each selected assertion, with what is known of who scores it.
type Selected<'a> = Vec<(&'a str, Result<Scoring, Unusable>)>;

fn selected<'a>(definition: &Definition<'a>) -> Result<Selected<'a>, Unusable> {
    let names = definition.selected_assertions()?;
    let scoring = |name| (name, definition.scoring(name));
    Ok(names.into_iter().map(scoring).collect())
}

/// Who scores it?
///
/// A fault that was reported on one assertion doesn't hide what is wrong with
/// another.
pub fn known(definition: &Definition) -> Result<Answer, Unusable> {
    let selected = selected(definition)?;
    let unknown = selected.iter().filter_map(|(name, scoring)| match scoring {
        Ok(Scoring::Unknown(field)) => Some((*name, field)),
        Ok(Scoring::By(_)) | Err(_) => None,
    });
    let (names, fields): (Vec<&str>, Vec<&String>) = unknown.unzip();
    if let (Some(name), Some(field)) = (names.first(), fields.first()) {
        let sentence = format!(
            "No scorer is known for what this eval selects: {}.",
            listed(&names)
        );
        return Ok(Answer {
            field: Some(field.to_string()),
            ..Answer::problem(sentence, &use_advice(name))
        });
    }
    for (_, scoring) in selected {
        scoring?;
    }
    Ok(Answer::fine(
        "Every selected assertion is in the catalogue or is the repository's own.",
    ))
}

/// Did the scorer pass its own test?
pub fn tested(definition: &Definition) -> Result<Answer, Unusable> {
    let selected = selected(definition)?;
    let scored_by = |wanted| {
        let names = selected.iter().filter_map(|(name, scoring)| match scoring {
            Ok(Scoring::By(Ok(scorer))) if *scorer == wanted => Some(*name),
            _ => None,
        });
        names.collect::<Vec<_>>()
    };
    let judged = listed(&scored_by(Scorer::Judge));
    let by_a_person = listed(&scored_by(Scorer::Person));

    if !judged.is_empty() && !definition.names_a_validation_set() {
        return Ok(Answer {
            field: Some("judge.validation_set".into()),
            ..Answer::problem(
                format!("A judge scores {judged}, and no validation set tests that judge."),
                "Write `validation_set` under [eval.judge], with the path of a file of texts whose right verdict is known.",
            )
        });
    }
    let mut scorers = Vec::new();
    for (name, scoring) in selected {
        match scoring? {
            Scoring::By(scorer) => scorers.push(scorer),
            Scoring::Unknown(field) => {
                let because = format!("`{field}` does not say what scores `{name}`");
                return Ok(Answer::not_known_until(&because, &field));
            }
        }
    }
    for scorer in scorers {
        scorer?;
    }
    if !judged.is_empty() {
        definition.check_validation_set()?;
    }
    let run_it = Some("Run the judge on its validation set.");
    let (sentence, needs) = match (judged.is_empty(), by_a_person.is_empty()) {
        (true, true) => {
            return Ok(Answer::fine(
                "Code scores every selected assertion, so there is no judge to test.",
            ));
        }
        (false, true) => (
            format!("A judge scores {judged}, and has not been run on its validation set yet."),
            run_it,
        ),
        // Nothing here would change that.
        (true, false) => (
            format!("A person scores {by_a_person}, and Sonometer cannot test a person."),
            None,
        ),
        (false, false) => (
            format!(
                "A judge scores {judged} and has not been run on its validation set yet, and a person scores {by_a_person}, whom Sonometer cannot test."
            ),
            run_it,
        ),
    };
    Ok(Answer::new(State::NotKnown, sentence, needs))
}
