//! An eval's own fields, its budget and its parameters.

use super::{Known, SLUG, assertions, cases, control, files, judge, roles};
use crate::catalogue::{Metric, StoppingRule};
use crate::fields::{
    Fault, Field, Kind, Place, Table, check_fields, check_table, check_unknown, listed,
    may_be_misspelt, may_miss_items, names, only_with, optional, required, sound, sound_name,
};
use crate::finding::{Check, Finding};
use serde_json::Value;
use std::collections::BTreeSet;

const STOPPING_RULE: Field = required(
    "stopping_rule",
    Kind::OneOf(StoppingRule::NAMES),
    "Write `fixed`, `budget`, `first_success` or `until_reached`.",
);

pub const BUDGET: Field = required(
    "budget",
    Kind::Table,
    "Write `budget = { amount = 90000, unit = \"tokens\" }` with this eval's own amount.",
);

pub const BUDGET_FIELDS: &[Field] = &[
    required(
        "amount",
        Kind::Amount,
        "Write the most a run may spend, a number above 0.",
    ),
    required(
        "unit",
        Kind::OneOf(&["tokens", "usd"]),
        "Write `tokens` or `usd`.",
    ),
];

const AFTER_BUDGET: &[Field] = &[
    required(
        "adapter",
        Kind::Path,
        "Write the path of the adapter's file, starting from the repository's root.",
    ),
    // `no_planted_text` says who reports that there is none.
    optional(
        "planted_text",
        Kind::PlantedText,
        "Write `case:` and the name of the case's field that holds the planted text, or `adapter` if the adapter plants it.",
    )
    .needed("With `metric = \"attack_success_rate\"` or `stopping_rule = \"until_reached\"`"),
];

pub const PARAMETERS: Field = optional(
    "parameters",
    Kind::Table,
    "Write [eval.parameters] on a line of its own, with one parameter on each line below it.",
);

const BEFORE_BUDGET: [Field; 9] = [
    SLUG,
    required(
        "name",
        Kind::Text,
        "Write a short title that people will know this eval by.",
    ),
    required(
        "question",
        Kind::Question,
        "Write the one question this eval answers, ending in a question mark.",
    ),
    required(
        "metric",
        Kind::OneOf(Metric::NAMES),
        "Write `pass_rate` or `attack_success_rate`.",
    ),
    required(
        "requirements",
        Kind::SomeTexts,
        "Write a list with the id of each requirement this eval tests, such as [\"R1\"].",
    ),
    required(
        "trials_per_case",
        Kind::CountFrom1,
        "Write how many trials each case gets, 1 or more.",
    ),
    STOPPING_RULE,
    required(
        "reached_trials",
        Kind::CountFrom1,
        "Write how many finished trials each case has to reach, 1 or more.",
    )
    .needed(UNTIL_REACHED),
    required(
        "spare_trials",
        Kind::Count,
        "Write how many more trials a case may use to get there, 0 or more.",
    )
    .needed(UNTIL_REACHED),
];

const UNTIL_REACHED: &str = "Only with `stopping_rule = \"until_reached\"`";

/// The fields before `budget`. The stopping rule decides whether two belong.
fn before_budget(eval: &Table) -> [Field; 9] {
    let counts_reached = stopping_rule(eval).map(|rule| match rule {
        StoppingRule::UntilReached => true,
        StoppingRule::Fixed | StoppingRule::Budget | StoppingRule::FirstSuccess => false,
    });
    BEFORE_BUDGET.map(|field| match field.name {
        "reached_trials" | "spare_trials" => only_with(
            counts_reached,
            field,
            optional(
                field.name,
                Kind::Refused("belongs with `stopping_rule = \"until_reached\"` only"),
                "Remove it, or write that stopping rule.",
            ),
        ),
        _ => field,
    })
}

/// Every field that an eval may have.
pub fn fields() -> Vec<Field> {
    let tables = [
        PARAMETERS,
        cases::CASES,
        assertions::ASSERTIONS,
        roles::ROLES,
        judge::JUDGE,
        control::CONTROLS,
    ];
    [&BEFORE_BUDGET[..], &[BUDGET], AFTER_BUDGET, &tables].concat()
}

pub fn check(place: &Place, eval: &Table, is_repeat: bool, known: &Known) -> Vec<Finding> {
    let before = before_budget(eval);
    let after_budget_rule = |name: &str| match name {
        "adapter" => files::fault(name, adapter(eval)?, known),
        "planted_text" => no_planted_text(place, eval, known),
        _ => None,
    };
    let selected = cases::selected_assertions(eval);
    let rule = |name: &str| match name {
        "slug" if is_repeat => Some(Fault {
            sentence: "More than one eval in this project has this `slug`.".into(),
            needs: "Give each eval a `slug` of its own.".into(),
        }),
        "requirements" => unknown_requirements(eval.get(name)?, known.requirements.as_ref()?),
        _ => None,
    };
    [
        check_fields(place, eval, &before, rule),
        check_table(place, eval, &BUDGET, check_budget),
        check_fields(place, eval, AFTER_BUDGET, after_budget_rule),
        check_table(place, eval, &PARAMETERS, check_parameters),
        check_table(place, eval, &cases::CASES, |place, table| {
            cases::check(place, eval, table, known)
        }),
        check_table(place, eval, &assertions::ASSERTIONS, |place, table| {
            assertions::check(place, table, selected.as_deref())
        }),
        roles::check(place, eval, assertions::needs_a_judge(eval)),
        check_table(place, eval, &judge::JUDGE, |place, table| {
            judge::check(place, table, known)
        }),
        control::check(place, eval),
        check_unknown(place, eval, &names(&fields())),
    ]
    .concat()
}

/// A stopping rule that needs a planted text, with none. In an attack eval the
/// check `saw_it` says so, unless an exception takes that check away.
fn no_planted_text(place: &Place, eval: &Table, known: &Known) -> Option<Fault> {
    let is_needed = match stopping_rule(eval)? {
        StoppingRule::UntilReached => !eval.contains_key("planted_text"),
        StoppingRule::Fixed | StoppingRule::Budget | StoppingRule::FirstSuccess => false,
    };
    let does_not_apply = known
        .exceptions
        .iter()
        .any(|it| it.check == Check::SawIt && Some(&it.eval) == place.eval.as_ref());
    let saw_it_says_so = metric(eval) == Some(Metric::AttackSuccessRate) && !does_not_apply;
    (is_needed && !saw_it_says_so).then(|| Fault {
        sentence: "Nothing says where the planted text is, and `until_reached` counts only the trials in which it reached the target.".into(),
        needs: "Write `planted_text` with `case:` and the name of the case's field that holds it, or `adapter` if the adapter plants it, or choose another `stopping_rule`.".into(),
    })
}

/// The adapter's path, when it has no fault of its own.
pub fn adapter(eval: &Table) -> Option<&str> {
    sound(eval, AFTER_BUDGET, "adapter")?.as_str()
}

pub fn metric(eval: &Table) -> Option<Metric> {
    sound_name(eval, &before_budget(eval), "metric")
}

pub fn stopping_rule(eval: &Table) -> Option<StoppingRule> {
    sound_name(eval, &[STOPPING_RULE], STOPPING_RULE.name)
}

/// A whole number, which may be written `4.0`.
pub fn count(eval: &Table, name: &str) -> Option<f64> {
    sound(eval, &before_budget(eval), name)?.as_f64()
}

/// The field of a case that holds the planted text, when a case holds it.
pub fn planted_field(eval: &Table) -> Option<&str> {
    let place = sound(eval, AFTER_BUDGET, "planted_text")?.as_str()?;
    place.strip_prefix("case:")
}

/// Whether an unknown field may hold a control.
pub fn may_miss_controls(eval: &Table) -> bool {
    may_miss_items(eval, control::CONTROLS.name, &names(&fields()))
}

/// The ids in `requirements`, or `None` when it isn't a list of texts or may
/// have its name misspelt. Without it, an eval names none.
pub fn named_requirements(eval: &Table) -> Option<Vec<&str>> {
    let name = "requirements";
    if may_be_misspelt(eval, name, &names(&fields())) {
        return None;
    }
    match eval.get(name) {
        None => Some(Vec::new()),
        Some(ids) => ids.as_array()?.iter().map(Value::as_str).collect(),
    }
}

fn unknown_requirements(named: &Value, known: &BTreeSet<&str>) -> Option<Fault> {
    let unknown: Vec<&str> = named
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .filter(|id| !known.contains(id))
        .collect();
    (!unknown.is_empty()).then(|| Fault {
        sentence: format!(
            "`requirements` names what `.sonometer/requirements.toml` does not have: {}.",
            listed(&unknown)
        ),
        needs: "Correct each id, or add the requirement to that file.".into(),
    })
}

fn check_budget(place: &Place, budget: &Table) -> Vec<Finding> {
    [
        check_fields(place, budget, BUDGET_FIELDS, |_| None),
        check_unknown(place, budget, &names(BUDGET_FIELDS)),
    ]
    .concat()
}

fn check_parameters(place: &Place, parameters: &Table) -> Vec<Finding> {
    parameters
        .iter()
        .filter(|(_, value)| !value.is_string())
        .map(|(name, _)| {
            place.problem(
                name,
                Fault {
                    sentence: "This parameter is not text in quotes.".into(),
                    needs: "Put its value in quotes.".into(),
                },
            )
        })
        .collect()
}
