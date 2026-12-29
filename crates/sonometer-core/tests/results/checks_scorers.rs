//! `scorer_known` and `scorer_tested`.

use super::checks::*;
use super::invented::Came::{self, F, Out, P};
use super::invented::*;
use sonometer_core::finding::Check::{ScorerKnown, ScorerTested};
use sonometer_core::finding::State::{Fine, NotKnown, Problem};
use sonometer_core::records::Recorded::{NotRecorded, Recorded};
use sonometer_core::records::*;

/// One trial of a case with these assertions. The judge is asked about an entry
/// for each of these verdicts, where the right one is `yes`.
fn judged(assertions: &[&str], came: &[Came], entries: u64, verdicts: &[Option<&str>]) -> Records {
    let entry = |number| RunEntry {
        id: format!("entry-{number}"),
        assertion: JUDGED.into(),
    };
    let run = Run {
        validation: (1..=entries).map(entry).collect(),
        ..run(fixed(1), vec![case("a", assertions)])
    };
    let written = (1..)
        .zip(verdicts)
        .fold(Written::new(&run), |it, (number, verdict)| {
            let verdict = verdict.map_or(NotRecorded, |it| Recorded(it.into()));
            let validation = JudgeValidation::new(number, "yes".into(), verdict);
            it.record(Record::JudgeValidation(validation))
        });
    written.trial("a", came).done()
}

#[test]
fn every_score_has_to_say_what_scored_it() {
    let two = || {
        Written::new(&plain(fixed(2), 1))
            .trials("a", &[P, F])
            .done()
    };
    assert_says(&two(), ScorerKnown, Fine, &[]);
    let one = changed(two(), |it| it.scores[1].scorer = NotRecorded);
    assert_says(&one, ScorerKnown, NotKnown, &["Of 2 scores, 1 have"]);
    let none = Written::new(&plain(fixed(2), 1)).cut_off();
    assert_says(&none, ScorerKnown, NotKnown, &["No score is recorded."]);
}

#[test]
fn a_judge_has_to_get_every_entry_right() {
    let yes = Some("yes");
    let right = judged(&[JUDGED], &[P], 2, &[yes, yes]);
    assert_says(&right, ScorerTested, Fine, &["every entry", "`stays-kind`"]);
    for wrong in [Some("no"), None] {
        let missed = judged(&[JUDGED], &[Out], 2, &[yes, wrong]);
        let says = [
            "scores are not counted",
            "1 of 2 entries right for `stays-kind`",
        ];
        assert_says(&missed, ScorerTested, Problem, &says);
        // Two cases have it, and it is one judge.
        let cases = vec![case("a", &[JUDGED]), case("b", &[JUDGED])];
        let twice = changed(missed.clone(), |it| it.run.cases = cases);
        let sentence = said(&twice, ScorerTested).sentence;
        assert_eq!(sentence.matches("entries right").count(), 1);
        // Its scores count nowhere.
        let figures = of(&missed);
        assert_eq!(figures.eval.counts, counts([0, 0, 0, 0, 1], 0));
        assert_eq!(of_assertion(&figures, JUDGED), counts([0, 0, 0, 0, 1], 0));
    }
    // It was wrong before the run was cut.
    let missed = judged(&[JUDGED], &[Out], 3, &[Some("no")]);
    assert_says(&missed, ScorerTested, Problem, &["0 of 1 entries"]);
}

#[test]
fn a_judge_that_was_not_asked_about_everything_is_not_known() {
    let not_asked = judged(&[JUDGED], &[Out], 2, &[Some("yes")]);
    let says = ["not asked about a whole validation set for `stays-kind`"];
    assert_says(&not_asked, ScorerTested, NotKnown, &says);
    let no_entry = judged(&[JUDGED], &[Out], 0, &[]);
    assert_says(&no_entry, ScorerTested, NotKnown, &says);
}

#[test]
fn code_needs_no_test_and_a_person_cannot_have_one() {
    let code = judged(&[CODE], &[P], 0, &[]);
    assert_says(&code, ScorerTested, Fine, &["Code scores"]);
    let person = judged(&[CODE, PERSON], &[P, Out], 0, &[]);
    let says = ["A person scores `sounds-right`"];
    assert_says(&person, ScorerTested, NotKnown, &says);
    assert_eq!(said(&person, ScorerTested).needs, None);
    // A judge beside it that did pass changes nothing, and one that didn't is
    // named too.
    let assertions = [JUDGED, PERSON];
    let both = judged(&assertions, &[P, Out], 1, &[Some("yes")]);
    assert_says(&both, ScorerTested, NotKnown, &says);
    let both = judged(&assertions, &[Out, Out], 1, &[Some("no")]);
    assert_says(&both, ScorerTested, Problem, &["0 of 1", says[0]]);
    let both = judged(&assertions, &[Out, Out], 1, &[]);
    assert_says(&both, ScorerTested, NotKnown, &["not asked", says[0]]);
}
