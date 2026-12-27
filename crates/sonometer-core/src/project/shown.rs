//! The tables of a project file, as they are shown to whoever writes one. They
//! are the lists that the checks take their names from.

use super::{FIELDS, TOP, assertions, cases, control, eval, judge, roles};
use crate::catalogue::Role;
use crate::fields::Field;

pub struct ShownTable {
    /// What starts it in the file, such as `[[eval]]`.
    pub header: &'static str,
    pub fields: Vec<ShownField>,
}

pub struct ShownField {
    pub name: &'static str,
    /// When to write it: yes, no, or a condition.
    pub needed: &'static str,
    /// One sentence or two that say what to write.
    pub needs: &'static str,
}

/// In the order that they are written in a file.
pub fn shown_tables() -> Vec<ShownTable> {
    let roles: Vec<Field> = Role::ALL.iter().map(roles::field).collect();
    [
        ("The top of the file", TOP),
        ("[project]", FIELDS),
        ("[[eval]]", &eval::fields()),
        ("[eval.budget]", eval::BUDGET_FIELDS),
        ("[eval.cases]", &cases::fields()),
        ("[eval.cases.select]", cases::SELECT_FIELDS),
        ("[eval.assertions.<name>]", assertions::FIELDS),
        ("[eval.roles]", &roles),
        ("[eval.roles.<role>]", roles::FIELDS),
        ("[eval.judge]", &[judge::VALIDATION_SET]),
        ("[[eval.control]]", control::FIELDS),
    ]
    .map(|(header, fields)| ShownTable {
        header,
        fields: fields.iter().map(shown).collect(),
    })
    .into()
}

fn shown(field: &Field) -> ShownField {
    ShownField {
        name: field.name,
        needed: field.needed,
        needs: field.needs,
    }
}
