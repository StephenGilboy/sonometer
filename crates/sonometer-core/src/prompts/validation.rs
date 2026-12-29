//! What the judge validation came to.

use crate::records::{JudgeValidation, Recorded, Records};
use schemars::JsonSchema;
use serde::Serialize;
use ts_rs::TS;

/// How a judge did on the entries of one assertion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub struct JudgeResult {
    pub assertion: String,
    /// All of them, those that the judge wasn't asked about included.
    pub entries: usize,
    pub asked: usize,
    /// Those that the judge got right.
    pub right: usize,
    /// Those that it was asked about and gave no verdict that can be used. They
    /// aren't right, and nobody can say that they were wrong.
    pub no_verdict: usize,
    /// The most that a judge would get right by always giving the same verdict.
    /// Not recorded until the judge was asked about every entry.
    pub constant: Recorded<usize>,
    /// Whether it got every entry right.
    pub passed: bool,
}

/// One result for each assertion that has an entry, in the order of the first of
/// each. A judged assertion that isn't there has no entry, so its judge has not
/// passed.
pub fn judge_results(records: &Records) -> Vec<JudgeResult> {
    let entries = &records.run.validation;
    let mut assertions: Vec<&str> = Vec::new();
    for entry in entries {
        if !assertions.contains(&entry.assertion.as_str()) {
            assertions.push(&entry.assertion);
        }
    }
    let result = |assertion: &str| {
        let numbered = (1..).zip(entries);
        let numbers: Vec<u64> = numbered
            .filter(|(_, entry)| entry.assertion == assertion)
            .map(|(number, _)| number)
            .collect();
        let of_these = |it: &&JudgeValidation| numbers.contains(&it.entry);
        let asked: Vec<&JudgeValidation> =
            records.judge_validations.iter().filter(of_these).collect();
        let count =
            |is_it: &dyn Fn(&JudgeValidation) -> bool| asked.iter().filter(|it| is_it(it)).count();
        let same = asked.iter().map(|one| count(&|it| it.right == one.right));
        let most = same.max().unwrap_or_default();
        let right = count(&|it| it.agrees);
        JudgeResult {
            assertion: assertion.into(),
            entries: numbers.len(),
            asked: asked.len(),
            right,
            no_verdict: count(&|it| it.verdict == Recorded::NotRecorded),
            constant: if asked.len() == numbers.len() {
                Recorded::Recorded(most)
            } else {
                Recorded::NotRecorded
            },
            passed: right == numbers.len(),
        }
    };
    assertions.into_iter().map(result).collect()
}
