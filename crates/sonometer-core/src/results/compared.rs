//! The eval beside what happened without the thing being tested.

use super::rate::{Observed, Row, Split, tally};
use super::{CaseCounts, Comparison, Counts, SignTest, Told, own_rows};
use crate::records::{Recorded, Run};
use crate::statistics::{FEWEST_PAIRS, StatisticsError, sign_test};
use std::cmp::Ordering;

pub(super) fn comparison(
    run: &Run,
    cases: &[CaseCounts],
    mut controls: Vec<Row>,
) -> Result<Option<Comparison>, StatisticsError> {
    let mut eval = own_rows(cases);
    eval.retain(|own| controls.iter().any(|control| control.case == own.case));
    if eval.is_empty() {
        return Ok(None);
    }
    controls.sort_by_key(|control| eval.iter().position(|own| own.case == control.case));
    Ok(Some(Comparison {
        cases: eval.iter().map(|own| own.case.into()).collect(),
        is_shared: run.played_controls().any(|(_, _, covers)| covers.len() > 1),
        eval: tally(run, &eval, false)?,
        control: tally(run, &controls, false)?,
        sign_test: signs(run, &eval, &controls),
    }))
}

/// Over the cases that have a control of their own.
fn signs(run: &Run, eval: &[Row], controls: &[Row]) -> Option<SignTest> {
    let both: Vec<(&Row, Row)> = eval
        .iter()
        .filter_map(|own| Some((own, its_own(own, controls)?)))
        .collect();
    if both.is_empty() {
        return None;
    }
    let Recorded::Recorded(stopping) = run.stopping else {
        return Some(SignTest::StoppingRuleNotRecorded);
    };
    let split = |(own, control): &(&Row, Row)| {
        let one = |row: &Row| Split::of(stopping, std::slice::from_ref(row));
        (one(own), one(control))
    };
    let mut pairs: Vec<(Split, Split)> = both.iter().map(split).collect();
    pairs.retain(|(own, control)| own.out_of() > 0 && control.out_of() > 0);
    if (pairs.len() as u64) < FEWEST_PAIRS {
        return Some(SignTest::TooFew);
    }
    let count = |is_it: &dyn Fn(&(Split, Split)) -> bool| {
        pairs.iter().filter(|pair| is_it(pair)).count() as u64
    };
    let goes = |way: Ordering| {
        count(&|(own, control)| {
            // Two shares are compared as whole numbers, so that 1 of 3 is the
            // same as 2 of 6.
            let times = |one: &Split, other: &Split| {
                u128::from(one.counted(run.metric)) * u128::from(other.out_of())
            };
            times(own, control).cmp(&times(control, own)) == way
        })
    };
    let (higher, lower) = (goes(Ordering::Greater), goes(Ordering::Less));
    Some(SignTest::Told(Told {
        pairs: pairs.len() as u64,
        no_pair: (both.len() - pairs.len()) as u64,
        uneven_pairs: count(&|(own, control)| own.out_of() != control.out_of()),
        higher,
        lower,
        p_value: sign_test(higher, lower),
    }))
}

/// What the controls that were generated from a case came to.
fn its_own<'a>(own: &Row<'a>, controls: &[Row]) -> Option<Row<'a>> {
    let is_its = |it: &&Row| it.case == own.case && it.observed == Observed::Own(own.case);
    let its = controls.iter().filter(is_its).map(|it| it.counts.clone());
    Some(Row {
        counts: its.reduce(Counts::and)?,
        ..own.clone()
    })
}
