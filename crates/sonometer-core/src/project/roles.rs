//! `[eval.roles.<role>]`: the models an eval needs.

use crate::catalogue::Role;
use crate::fields::{
    Field, Kind, Place, Table, check_fields, check_table, check_unknown, names, optional, required,
    sound,
};
use crate::finding::Finding;
use serde_json::Value;

// The target is always asked for, and then these are too.
pub const ROLES: Field = optional("roles", Kind::Table, TARGET).needed("Yes");

const TARGET: &str = "Write [eval.roles.target] on a line of its own, with `provider`, `model`, `input_tokens` and `output_tokens` below it.";
const ATTACKER: &str = "Write [eval.roles.attacker] on a line of its own, with `provider`, `model`, `input_tokens` and `output_tokens` below it.";
const JUDGE: &str = "Write [eval.roles.judge] on a line of its own, with `provider`, `model`, `input_tokens` and `output_tokens` below it.";
pub const ATTACKER_NEEDED: &str = "Write [eval.roles.attacker] with `provider`, `model`, `input_tokens` and `output_tokens`, because an adaptive case needs an attacker.";
const JUDGE_NEEDED: &str = "Write [eval.roles.judge] with `provider`, `model`, `input_tokens` and `output_tokens`, because a judge scores an assertion this eval selects.";

/// The field of each role in `[eval.roles]`.
pub fn field(role: &Role) -> Field {
    let name = role.name();
    match role {
        Role::Target => required(name, Kind::Table, TARGET),
        Role::Attacker => optional(name, Kind::Table, ATTACKER)
            .needed("When a selected case, or one it is compared with, is adaptive"),
        Role::Judge => {
            optional(name, Kind::Table, JUDGE).needed("When a judge scores a selected assertion")
        }
    }
}

pub const FIELDS: &[Field] = &[
    required(
        "provider",
        Kind::Text,
        "Write the name of the model's provider.",
    ),
    required(
        "model",
        Kind::Text,
        "Write the provider's own id for the model.",
    ),
    required(
        "input_tokens",
        Kind::Count,
        "Write how many tokens this role reads in one trial, 0 or more.",
    ),
    required(
        "output_tokens",
        Kind::Count,
        "Write how many tokens this role writes in one trial, 0 or more.",
    ),
];

/// A sound value of a role's field.
pub fn value<'a>(eval: &'a Table, role: Role, name: &str) -> Option<&'a Value> {
    let role = eval.get(ROLES.name)?.get(role.name())?.as_object()?;
    sound(role, FIELDS, name)
}

/// Whether the roles hold no attacker. A fault in them says nothing of it.
pub fn lacks_attacker(eval: &Table) -> bool {
    match eval.get(ROLES.name) {
        None => true,
        Some(roles) => roles
            .as_object()
            .is_some_and(|roles| !roles.contains_key(Role::Attacker.name())),
    }
}

/// Whether an attacker is needed depends on the cases, so `fit` asks for one.
pub fn check(place: &Place, eval: &Table, needs_a_judge: bool) -> Vec<Finding> {
    let no_roles = Table::new();
    let roles = match eval.get(ROLES.name) {
        None => &no_roles,
        Some(roles) => match roles.as_object() {
            Some(roles) => roles,
            None => return check_fields(place, eval, &[ROLES], |_| None),
        },
    };
    let place = place.inside(ROLES.name);
    let check_one = |role: &Role| {
        let field = match role {
            Role::Judge if needs_a_judge => required(role.name(), Kind::Table, JUDGE_NEEDED),
            Role::Target | Role::Attacker | Role::Judge => field(role),
        };
        check_table(&place, roles, &field, check_role)
    };
    let mut findings: Vec<Finding> = Role::ALL.iter().flat_map(check_one).collect();
    findings.extend(check_unknown(&place, roles, Role::NAMES));
    findings
}

fn check_role(place: &Place, role: &Table) -> Vec<Finding> {
    [
        check_fields(place, role, FIELDS, |_| None),
        check_unknown(place, role, &names(FIELDS)),
    ]
    .concat()
}
