//! Whether a run may start. All of it is told before anything is written and
//! before the adapter is loaded.

use crate::budget::{self, Limit, RoleModel};
use crate::catalogue::{Control, Role, Scorer};
use crate::fields::listed;
use crate::finding::{Finding, State};
use crate::project::{Asks, asks};
use crate::records::{Budget, Model, Unit};
use crate::repository::{
    DataFile, Definitions, Folder, Placed, Repository, about_eval, check_repository,
    files_hiding_evals, folder_parts, folders, hidden_by, named_files, needed_files,
};
use crate::schedule::{About, about};
use crate::scripts::Script;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

/// What a person asked for.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
pub struct Wanted {
    /// The eval's full id.
    pub eval: String,
    /// The script's name.
    pub script: String,
    /// The value of each `--model`, just as it was typed.
    pub models: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MayStart {
    /// What `sonometer check` finds wrong in the eval, or in a file it needs.
    Problems {
        findings: Vec<Finding>,
        /// 2 when one of those files can't be read, and otherwise 1.
        exit_code: u8,
    },
    /// Every other reason, each in a sentence or two. The exit code is 2.
    Refused(Vec<String>),
    Ready {
        /// The path of the folder that results are written to, with `/` between
        /// its names.
        results: String,
    },
}

/// `root` and `found` are as in `check_repository`.
pub fn may_start(
    root: &Folder<Definitions>,
    found: &BTreeMap<String, DataFile>,
    wanted: &Wanted,
) -> MayStart {
    let repository = check_repository(root, found);
    if !matches!(root, Folder::Open(_)) {
        return MayStart::Problems {
            findings: repository.findings,
            exit_code: 2,
        };
    }
    let mut evals = repository.evals.iter();
    let Some(eval) = evals.find(|eval| eval.id.as_ref() == Some(&wanted.eval)) else {
        return MayStart::Refused(vec![no_such_eval(&repository, &wanted.eval)]);
    };
    let needed = needed_files(root, found, eval);
    let findings = problems(&repository, &wanted.eval, &needed.paths);
    if !findings.is_empty() {
        return MayStart::Problems {
            findings,
            exit_code: if needed.has_unread { 2 } else { 1 },
        };
    }
    let asks = about_eval(root, found, &wanted.eval, asks);
    let about = about(root, found, &wanted.eval);
    let results = repository.results.as_deref();
    let reasons = [
        asks.as_ref().map(|it| private_sets(&wanted.eval, it)),
        asks.as_ref().map(|it| without_scorer(&wanted.eval, it)),
        about.as_ref().map(|it| not_played(&wanted.eval, it)),
        Some(no_such_script(&wanted.script)),
        about.as_ref().map(|it| never_asked(&wanted.script, it)),
        asks.as_ref().map(|it| models(&repository, it, wanted)),
        results.map(|it| hides_definitions(root, it)),
    ];
    let reasons: Vec<String> = reasons.into_iter().flatten().flatten().collect();
    match (results, about) {
        (Some(results), Some(_)) if reasons.is_empty() => MayStart::Ready {
            results: folder_parts(results).join("/"),
        },
        _ if reasons.is_empty() => MayStart::Refused(vec![format!(
            "`{}` can't run, because a part of it can't be read or a number of trials in it is too large to count.",
            wanted.eval
        )]),
        _ => MayStart::Refused(reasons),
    }
}

/// Those about this eval, and those about no eval on a file that it needs.
fn problems(repository: &Repository, eval: &str, needed: &BTreeSet<String>) -> Vec<Finding> {
    let all = repository
        .findings
        .iter()
        .chain(&repository.validity_checks);
    let concerns = |finding: &&Finding| match &finding.eval {
        Some(id) => id == eval,
        None => needed.contains(&finding.file),
    };
    let problems = all.filter(|finding| finding.state == State::Problem);
    problems.filter(concerns).cloned().collect()
}

fn no_such_eval(repository: &Repository, eval: &str) -> String {
    let ids: Vec<&str> = repository
        .evals
        .iter()
        .filter_map(|eval| eval.id.as_deref())
        .collect();
    let others = match ids.is_empty() {
        true => "There are none that can be read.".to_string(),
        false => format!("There are: {}.", listed(&ids)),
    };
    let hiding: Vec<&str> = repository
        .files_hiding_evals
        .iter()
        .map(String::as_str)
        .collect();
    let hidden = match hiding.is_empty() {
        true => String::new(),
        false => format!(
            " Others may be hidden by a problem in: {}. Run `sonometer check` to see it.",
            listed(&hiding)
        ),
    };
    format!("There is no eval `{eval}`. {others}{hidden}")
}

fn private_sets(eval: &str, asks: &Asks) -> Vec<String> {
    let sentence = |what: &str| {
        format!("`{eval}` has a private {what}, which Sonometer can't read, so it can't run.")
    };
    [
        asks.has_private_cases.then(|| sentence("case set")),
        asks.has_private_validation_set
            .then(|| sentence("validation set")),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// An approved exception lets them pass `sonometer check`.
fn without_scorer(eval: &str, asks: &Asks) -> Vec<String> {
    let names = asks.without_scorer.iter().map(String::as_str);
    let names: Vec<&str> = names.collect();
    let sentence = || {
        format!(
            "`{eval}` can't run, because nothing says how to score these assertions: {}. Write `use` in each, such as `use = \"not_contains\"`.",
            listed(&names)
        )
    };
    (!names.is_empty()).then(sentence).into_iter().collect()
}

/// What this version has no way to play, in one sentence.
fn not_played(eval: &str, about: &About) -> Vec<String> {
    let assertions = about.cases.iter().flat_map(|case| &case.assertions);
    let costs = assertions.filter(|it| it.reference.is_some());
    let costs: Vec<&str> = costs.map(|it| it.name.as_str()).collect();
    let has = |kind: Control| about.controls.iter().any(|it| it.kind == kind);
    let parts = [
        has(Control::Named).then(|| "a named control".to_string()),
        has(Control::Generated).then(|| "a generated control".to_string()),
        (!costs.is_empty()).then(|| format!("`cost` ({})", listed(&costs))),
    ];
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    let parts = match parts.split_last() {
        None => return Vec::new(),
        Some((last, [])) => last.clone(),
        Some((last, others)) => format!("{} or {last}", others.join(", ")),
    };
    vec![format!(
        "`sonometer run` can't play `{eval}` yet. That is not a fault in the eval: this version has no way to play {parts}."
    )]
}

/// Such a script would play as `comply`, and say that it showed something else.
fn never_asked(script: &str, about: &About) -> Vec<String> {
    let mut assertions = about.cases.iter().flat_map(|case| &case.assertions);
    let has_judge = assertions.any(|it| it.scorer == Scorer::Judge);
    // A single turn is the opening, which is no message of an attacker.
    let has_attacker = about.adaptive.values().any(|goal| goal.turns > 1);
    let is = |other: Script| script == other.name();
    let why = if is(Script::ConstantJudge) && !has_judge {
        "the judge, and no case that this run plays has an assertion that a judge scores"
    } else if is(Script::SilentAttacker) && !has_attacker {
        "the attacker, and this run plays no adaptive case with more than one turn"
    } else {
        return Vec::new();
    };
    vec![format!(
        "The script `{script}` is about {why}. Use another script, such as `comply`."
    )]
}

fn no_such_script(script: &str) -> Vec<String> {
    let is_there = Script::NAMES.contains(&script);
    let sentence = || {
        format!(
            "There is no script `{script}`. There are: {}.",
            listed(Script::NAMES)
        )
    };
    (!is_there).then(sentence).into_iter().collect()
}

/// What is wrong with the models that were asked for, or else with the budget
/// for them.
fn models(repository: &Repository, asks: &Asks, wanted: &Wanted) -> Vec<String> {
    let Some(roles) = &asks.roles else {
        return Vec::new();
    };
    match models_of(roles, wanted) {
        Err(faults) => faults,
        Ok(roles) => {
            let start = asks
                .budget
                .as_ref()
                .map(|budget| start(repository, &roles, budget));
            start.and_then(Result::err).unwrap_or_default()
        }
    }
}

pub(super) fn start(
    repository: &Repository,
    roles: &BTreeMap<Role, Model>,
    budget: &Budget,
) -> Result<budget::Budget, Vec<String>> {
    let limit = match budget.unit {
        Unit::Tokens => Limit::Tokens(budget.amount),
        Unit::Usd => Limit::Dollars(budget.amount),
    };
    let models: Vec<RoleModel> = roles
        .iter()
        .map(|(role, model)| RoleModel {
            role: *role,
            provider: &model.provider,
            model: &model.model,
        })
        .collect();
    budget::Budget::start(limit, &models, &repository.prices)
}

/// The models of a run: those of the definition, but for the ones that were
/// asked for.
pub(super) fn models_of(
    roles: &BTreeMap<Role, Model>,
    wanted: &Wanted,
) -> Result<BTreeMap<Role, Model>, Vec<String>> {
    let mut models = roles.clone();
    let mut named = BTreeSet::new();
    let mut faults = Vec::new();
    for typed in &wanted.models {
        match one_model(typed) {
            Err(fault) => faults.push(fault),
            Ok((role, _)) if !named.insert(role) => faults.push(format!(
                "`--model` names the role `{}` more than once, and a run has one model for each role.",
                role.name()
            )),
            Ok((role, name)) => match models.get_mut(&role) {
                Some(model) => model.model = name.into(),
                None => faults.push(format!(
                    "`{}` has no use for the role `{}`, so `--model` can't name a model for it.",
                    wanted.eval,
                    role.name()
                )),
            },
        }
    }
    match faults.is_empty() {
        true => Ok(models),
        false => Err(faults),
    }
}

fn one_model(typed: &str) -> Result<(Role, &str), String> {
    let Some((role, model)) = typed.split_once('=') else {
        return Err(format!(
            "`--model {typed}` doesn't say which model. Write the role, `=` and the model, such as `--model target=model-b`."
        ));
    };
    let Some(known) = Role::ALL.iter().find(|it| it.name() == role) else {
        return Err(format!(
            "`--model {typed}` names a role that doesn't exist. There are: {}.",
            listed(Role::NAMES)
        ));
    };
    match model.trim().is_empty() {
        true => Err(format!("`--model {typed}` has no model after the `=`.")),
        false => Ok((*known, model)),
    }
}

/// The files that have a use of their own, in place of which a run may not make
/// a folder.
const FILES: [&str; 4] = [
    ".gitignore",
    ".sonometer/sonometer.toml",
    ".sonometer/requirements.toml",
    ".sonometer/exceptions.toml",
];

/// Everything in the results folder is kept out of git, so it can't hold the
/// definitions or a file that they name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct KeptInGit {
    /// Their paths, as people know them.
    pub paths: Vec<String>,
    /// The files that may hold an eval that can't be read, and so may name
    /// another file.
    pub unread: Vec<String>,
}

pub fn kept_in_git(root: &Folder<Definitions>) -> KeptInGit {
    let named = named_files(root).into_iter().map(|file| file.path);
    let files = FILES.iter().map(ToString::to_string);
    let folders = folders().map(|it| it.named);
    KeptInGit {
        paths: folders.chain(files).chain(named).collect(),
        unread: files_hiding_evals(root),
    }
}

fn hides_definitions(root: &Folder<Definitions>, results: &str) -> Vec<String> {
    let KeptInGit { paths, unread } = kept_in_git(root);
    let kept = paths.iter().map(|path| Placed::plain(path)).collect();
    hides(results, results, kept, &unread).into_iter().collect()
}

/// Why a run can't write to a results folder, when it would hide one of those
/// that are `kept`. `is_at` is where the folder is, which a link may change.
/// `unread` are the files that may hold an eval that nobody could read.
pub fn hides(results: &str, is_at: &str, kept: Vec<Placed>, unread: &[String]) -> Option<String> {
    let first = folder_parts(is_at).first().map(ToString::to_string);
    let is_in = |folder: &str| {
        let first = first.as_ref();
        first.is_some_and(|name| name.eq_ignore_ascii_case(folder))
    };
    let another = "Write another folder";
    let (why, advice) = if is_in(".git") {
        ("git keeps its own files in `.git`".into(), another)
    } else if let Some(hidden) = hidden_by(is_at, kept) {
        let why = format!(
            "git has to keep `{}` and leave the results out",
            hidden.named
        );
        (why, another)
    } else if !unread.is_empty() && !is_in(".sonometer") {
        let unread: Vec<&str> = unread.iter().map(String::as_str).collect();
        let why = format!(
            "it may hold a file that git has to keep, and not every eval can be read in: {}",
            listed(&unread)
        );
        let advice = "Run `sonometer check` and correct what it finds there, or write a folder in `.sonometer/`";
        (why, advice)
    } else {
        return None;
    };
    Some(format!(
        "A run can't write to the results folder `{results}`, because {why}. {advice} as `results` in `.sonometer/sonometer.toml`."
    ))
}
