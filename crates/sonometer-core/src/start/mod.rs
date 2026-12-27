//! What `sonometer init` writes, and how it compares with what is there. The
//! texts of the files are files here, and are under MIT-0, as
//! development/decisions/what-init-writes-is-yours.md says.

mod differences;
mod fields;

pub use crate::project::{ShownField, ShownTable, shown_tables};
use crate::repository::{SourceFile, results_folder};
pub use differences::{Differences, Line, differences};
pub use fields::fields_page;
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

const SONOMETER: &str = include_str!("sonometer.toml");
const REQUIREMENTS: &str = include_str!("requirements.toml");
const EXCEPTIONS: &str = include_str!("exceptions.toml");

/// Some repositories test `AGENTS.md` for certain words, and this line avoids
/// them. Don't improve it.
const AGENTS_LINE: &str = "Before measuring how a model behaves, read .sonometer/skills/.";

/// The skills send their reader here for a field.
const FIELDS: &str = "skills/write-an-eval/fields.md";

/// The name and slug of a repository whose folder has no name to take.
const NO_NAME: &str = "repository";

/// What a repository needs, all but the `SKILL.md` of each skill. Each path starts from its root.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Setup {
    pub folders: Vec<String>,
    pub files: Vec<NewFile>,
    pub lines: Vec<NewLine>,
    /// What to tell a person about the line for the results folder.
    pub note: Option<String>,
}

/// A file, and the text it gets when it isn't there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct NewFile {
    pub path: String,
    pub text: String,
}

/// A line that a file needs, whatever else it holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct NewLine {
    pub path: String,
    pub line: String,
}

/// `sonometer` is what was found of `sonometer.toml`, which may already name
/// another results folder.
pub fn setup(folder_name: &str, sonometer: &SourceFile) -> Setup {
    let (ignored, note) = ignored(sonometer);
    let file = |name: &str, text: String| NewFile {
        path: format!(".sonometer/{name}"),
        text,
    };
    let line = |path: &str, line: String| NewLine {
        path: path.into(),
        line,
    };
    Setup {
        folders: ["projects", "adapters"]
            .map(|name| format!(".sonometer/{name}"))
            .into(),
        files: vec![
            file("sonometer.toml", sonometer_toml(folder_name)),
            file("requirements.toml", REQUIREMENTS.into()),
            file("exceptions.toml", EXCEPTIONS.into()),
            file(FIELDS, fields_page(&shown_tables())),
        ],
        lines: ignored
            .map(|folder| line(".gitignore", folder))
            .into_iter()
            .chain([line("AGENTS.md", AGENTS_LINE.into())])
            .collect(),
        note,
    }
}

/// The text to put at the end of a file so that this line is in it, or `None`
/// when it is there.
pub fn addition(there: &str, line: &str) -> Option<String> {
    // git passes over spaces at the end of a line, but not over a tab.
    if there.lines().any(|it| it.trim_end_matches(' ') == line) {
        return None;
    }
    let is_windows = there
        .rfind('\n')
        .is_some_and(|end| there[..end].ends_with('\r'));
    let line_end = if is_windows { "\r\n" } else { "\n" };
    let before = if there.is_empty() || there.ends_with('\n') {
        ""
    } else {
        line_end
    };
    Some(format!("{before}{line}{line_end}"))
}

fn sonometer_toml(folder_name: &str) -> String {
    let name = if folder_name.trim().is_empty() {
        NO_NAME
    } else {
        folder_name
    };
    // The name comes last, because it may hold anything.
    SONOMETER
        .replace("{slug}", &slug(name))
        .replace("\"{name}\"", &toml_text(name))
}

/// A short name, made from any text.
fn slug(name: &str) -> String {
    let parts: Vec<String> = name
        .to_lowercase()
        .split(|c: char| !matches!(c, 'a'..='z' | '0'..='9'))
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect();
    let joined = parts.join("-");
    let slug = joined.trim_start_matches(|c: char| !c.is_ascii_lowercase());
    if slug.is_empty() { NO_NAME } else { slug }.into()
}

/// Every JSON text is a TOML text, but for one character that TOML refuses.
fn toml_text(text: &str) -> String {
    Value::from(text).to_string().replace('\u{7f}', "\\u007f")
}

/// The line that keeps the results out of git, and a note when it isn't what
/// somebody would expect.
fn ignored(sonometer: &SourceFile) -> (Option<String>, Option<String>) {
    let usual = results_folder(&SourceFile::Missing);
    let Some(folder) = results_folder(sonometer) else {
        let note = "The results folder could not be read from `.sonometer/sonometer.toml`, so the line for `.gitignore` names the usual one. Run `sonometer check` to see what is wrong.";
        let line = usual.and_then(|usual| ignore_line(&usual).ok());
        return (line, Some(note.into()));
    };
    match ignore_line(&folder) {
        Ok(line) => (Some(line), None),
        Err(why) => {
            let note = format!(
                "`results` in `.sonometer/sonometer.toml` is `{folder}`, and `.gitignore` gets no line for it, because {why}. Choose another folder, and run `sonometer init` again."
            );
            (None, Some(note))
        }
    }
}

/// A line of `.gitignore` for exactly this folder, or why there can't be one.
fn ignore_line(folder: &str) -> Result<String, &'static str> {
    if folder.contains(char::is_control) {
        return Err("no line can name a folder with a line break or another control character");
    }
    let mut parts = Vec::new();
    for part in folder.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    // Some systems take `Projects` for `projects`.
    let lower: Vec<String> = parts.iter().map(|part| part.to_lowercase()).collect();
    let lower: Vec<&str> = lower.iter().map(String::as_str).collect();
    if matches!(
        lower[..],
        [] | [".sonometer"] | [".sonometer", "projects" | "adapters" | "skills", ..]
    ) {
        return Err("git would then ignore your definitions or skills too");
    }
    let path: String = parts
        .join("/")
        .chars()
        .flat_map(|c| {
            let is_pattern = matches!(c, '*' | '?' | '[' | ']');
            is_pattern.then_some('\\').into_iter().chain([c])
        })
        .collect();
    // Without a slash before its end, git ignores every folder of this name.
    let start = match path.chars().next() {
        _ if parts.len() == 1 => "/",
        Some('#' | '!') => "\\",
        _ => "",
    };
    Ok(format!("{start}{path}/"))
}
