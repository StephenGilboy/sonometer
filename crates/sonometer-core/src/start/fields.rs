//! The fields of a project file, as a page to read.

use crate::project::{ShownField, ShownTable};

const PAGE: &str = include_str!("fields.md");

/// Markdown, with one table for each of these.
pub fn fields_page(tables: &[ShownTable]) -> String {
    let tables: Vec<String> = tables.iter().map(section).collect();
    PAGE.replace("{tables}\n", &tables.join("\n"))
}

fn section(ShownTable { header, fields }: &ShownTable) -> String {
    let title = if header.starts_with('[') {
        format!("`{header}`")
    } else {
        header.to_string()
    };
    let rows: String = fields.iter().map(row).collect();
    format!("## {title}\n\n| Field | Needed | What to write |\n| --- | --- | --- |\n{rows}")
}

fn row(field: &ShownField) -> String {
    let ShownField {
        name,
        needed,
        needs,
    } = field;
    // Markdown takes a bare one for the end of a cell, also in code.
    let [needed, needs] = [needed, needs].map(|text| text.replace('|', "\\|"));
    format!("| `{name}` | {needed} | {needs} |\n")
}
