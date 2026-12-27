//! What `sonometer list` answers: the catalogue, and the assertions that the
//! repository holds itself.

use crate::catalogue::{Entry, Scorer, catalogue, own_assertion};
use crate::project;
use crate::repository::{Blocked, Folder, SourceFile};
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

/// The format of the list. It isn't the format of a definition.
const FORMAT: u32 = 1;

/// What was found of `.sonometer/`, of `projects/` in it, and of each file
/// there by name.
pub type Projects = Folder<Folder<BTreeMap<String, SourceFile>>>;

/// Every building block an eval in this repository can use.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub struct List {
    /// The format of this list.
    pub format: u32,
    /// The catalogue, and then the repository's own assertions.
    pub entries: Vec<Entry>,
}

/// The list, and why it may lack some of the repository's own assertions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct ListAnswer {
    pub list: List,
    /// One text for each file or folder that could not be read.
    pub unread: Vec<String>,
}

pub fn list(projects: &Projects) -> ListAnswer {
    let nobody = BTreeMap::new();
    let (files, folder) = match projects {
        Folder::Missing | Folder::Open(Folder::Missing) => (&nobody, None),
        Folder::Blocked(why) => (&nobody, Some(unread_folder(".sonometer", *why))),
        Folder::Open(Folder::Blocked(why)) => {
            (&nobody, Some(unread_folder(".sonometer/projects", *why)))
        }
        Folder::Open(Folder::Open(files)) => (files, None),
    };
    // In a set, one pair of name and scorer is there once and in order.
    let own: BTreeSet<(&str, Scorer)> = files
        .values()
        .filter_map(|file| match file {
            SourceFile::Parsed(table) => Some(project::own_assertions(table)),
            _ => None,
        })
        .flatten()
        .collect();
    let own = own
        .into_iter()
        .map(|(name, scorer)| own_assertion(name, scorer));
    let unread_files = files
        .iter()
        .filter_map(|(name, file)| unread_file(&format!(".sonometer/projects/{name}"), file));
    ListAnswer {
        list: List {
            format: FORMAT,
            entries: catalogue().into_iter().chain(own).collect(),
        },
        unread: folder.into_iter().chain(unread_files).collect(),
    }
}

fn unread_folder(path: &str, why: Blocked) -> String {
    unopened(path, "folder", "this repository's", why)
}

fn unread_file(path: &str, file: &SourceFile) -> Option<String> {
    match file {
        SourceFile::Parsed(_) => None,
        SourceFile::NotToml { line } => {
            let place = line.map_or(String::new(), |line| format!(" on line {line}"));
            Some(format!(
                "`{path}` is not valid TOML{place}, so its own assertions are not shown. Correct the TOML."
            ))
        }
        // One that was there and is gone could not be read either.
        SourceFile::Missing => Some(unopened(path, "file", "its", Blocked::CannotOpen)),
        SourceFile::Blocked(why) => Some(unopened(path, "file", "its", *why)),
    }
}

/// `what` is "file" or "folder", and `whose` says whose assertions it holds.
fn unopened(path: &str, what: &str, whose: &str, why: Blocked) -> String {
    match why {
        Blocked::CannotOpen => format!(
            "`{path}` cannot be opened, so {whose} own assertions are not shown. Make sure it is a {what} that you have permission to read."
        ),
        Blocked::LeadsOutside => format!(
            "`{path}` is a link that leads outside the repository, so it was not opened and {whose} own assertions are not shown. Replace the link with what it leads to."
        ),
    }
}
