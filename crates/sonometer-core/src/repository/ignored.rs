//! What a results folder would hide. git ignores everything in it, and the
//! definitions, with every file that they name, have to stay in git.

use serde::Deserialize;
use ts_rs::TS;

/// The folder of the definitions, then those in it that have a use of their own.
const FOLDERS: [&str; 4] = [
    ".sonometer",
    ".sonometer/projects",
    ".sonometer/adapters",
    ".sonometer/skills",
];

/// A file or folder of the repository.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
pub struct Placed {
    /// The path by which people know it.
    pub named: String,
    /// The path from the root on which it is, which a link may change.
    pub is_at: String,
}

impl Placed {
    /// One that no link leads to.
    pub fn plain(path: &str) -> Placed {
        Placed {
            named: path.into(),
            is_at: path.into(),
        }
    }
}

/// The folders that a results folder must not hide.
pub fn folders() -> impl Iterator<Item = Placed> {
    FOLDERS.iter().map(|path| Placed::plain(path))
}

/// The names on the way to a folder, without what leads nowhere.
pub fn folder_parts(path: &str) -> Vec<&str> {
    path.split(['/', '\\']).fold(Vec::new(), |parts, part| {
        let up = parts.len().saturating_sub(1);
        match part {
            "" | "." => parts,
            ".." => parts[..up].to_vec(),
            _ => [parts, vec![part]].concat(),
        }
    })
}

/// The first of the folders that this results folder would hide, or is in.
pub fn hidden_folder(results: &str) -> Option<Placed> {
    hidden_by(results, folders())
}

/// The first of these that a results folder at this place would hide. Only the
/// folder of the definitions may have one in it: the others have a use of their
/// own, and a file can't hold a folder.
pub fn hidden_by(results: &str, kept: impl IntoIterator<Item = Placed>) -> Option<Placed> {
    let results = parts_in_any_case(results);
    kept.into_iter().find(|it| {
        let place = parts_in_any_case(&it.is_at);
        let may_hold_it = it.named == FOLDERS[0];
        place.starts_with(&results) || (!may_hold_it && results.starts_with(&place))
    })
}

/// Some systems take `Projects` for `projects`.
fn parts_in_any_case(path: &str) -> Vec<String> {
    let parts = folder_parts(path).into_iter();
    parts.map(str::to_lowercase).collect()
}
