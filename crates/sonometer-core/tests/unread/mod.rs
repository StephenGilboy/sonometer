//! For tests about definitions alone. Every file they name is there and none
//! was read, so nothing is said about what is in one.

use sonometer_core::finding::{Check, Finding, State};
use sonometer_core::repository::{
    DataFile, Definitions, FileKind, Folder, Repository, check_repository, named_files,
};
use std::collections::BTreeSet;

/// The answer without the one finding that each unread file gives. It fails
/// when one of those isn't there, so that no other can be left out.
pub fn check_unread(root: &Folder<Definitions>, found: &[String]) -> Repository {
    let files = found
        .iter()
        .map(|path| (path.clone(), DataFile::NotOpened))
        .collect();
    let mut answer = check_repository(root, &files);
    let unread: BTreeSet<String> = named_files(root)
        .into_iter()
        .filter(|file| file.kind != FileKind::Adapter && found.contains(&file.path))
        .map(|file| file.path)
        .collect();
    for path in unread {
        let expected = finding(&path);
        let place = answer.findings.iter().position(|it| *it == expected);
        assert!(place.is_some(), "{path}: {:?}", answer.findings);
        answer.findings.remove(place.unwrap_or_default());
    }
    answer
}

fn finding(path: &str) -> Finding {
    Finding {
        check: Check::Definition,
        state: State::Problem,
        eval: None,
        case: None,
        file: path.to_string(),
        field: None,
        sentence: format!("`{path}` cannot be opened, so nothing in it was checked."),
        needs: Some("Make sure it is a file that you have permission to read.".into()),
    }
}
