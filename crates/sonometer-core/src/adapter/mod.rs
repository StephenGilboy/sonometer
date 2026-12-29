//! What an eval needs of its adapter, and what is wrong with the one that was
//! found. Loading it is TypeScript's part, and every rule is here.

mod ending;
mod faults;

pub use crate::cases::MOST_TURNS;
use crate::project::{self, Adapted, Planted};
use crate::reached::{Texts, ToolCall};
use crate::repository::{DataFile, Definitions, Folder, about_eval};
pub use ending::{Cut, EndedBecause, Ending, NoVerdict, Unscored};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

/// How long an adapter may take for one piece of its work, such as loading,
/// `sees` for one case or one turn.
const SECONDS: u32 = 120;

/// What `ask` returns. Give it back to the target as the `content` and the
/// `tool_calls` of an `assistant` message.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct Reply {
    /// Null when the model gave none, as when it only asks for tools.
    pub text: Option<String>,
    /// Empty when it asks for none.
    pub tool_calls: Vec<ToolCall>,
    /// The provider's word for why the model stopped, or null when it gave
    /// none. Providers use different words, so look at `tool_calls` to see
    /// whether it wants a tool.
    pub finish: Option<String>,
}

/// What to load, and what to ask of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct AdapterNeeds {
    /// The path of the adapter's file.
    pub file: String,
    pub case_file: String,
    /// The key that holds the list of cases. Null when the file is the list.
    pub list: Option<String>,
    /// Every case that a run plays, by id, with its place in the list from 0.
    pub cases: BTreeMap<String, usize>,
    /// The cases to ask `sees` about, when the adapter has it.
    pub sees: Vec<String>,
    /// The cases to ask `looks_up` about, when the adapter has it.
    pub looks_up: Vec<String>,
    /// The cases to ask `control` about, when the adapter has it.
    pub controls: Vec<String>,
    /// The names to look up in `assertions`.
    pub assertions: Vec<String>,
    pub parameters: BTreeMap<String, String>,
    /// How long one piece of its work may take, such as loading or one turn.
    pub seconds: u32,
    /// The most turns that a trial may have.
    pub turns: u32,
}

/// What was found where the adapter should be.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FoundAdapter {
    /// Nothing, or a folder.
    Missing,
    LeadsOutside,
    CannotOpen,
    /// It threw this, or Node did.
    NotLoaded {
        said: String,
        /// Whether it has TypeScript that Node can't take out.
        has_other_syntax: bool,
    },
    /// It loaded, and threw this when its parts were read.
    NotRead(String),
    TooLong,
    NoDefaultExport,
    Loaded(AdapterShape),
}

/// What the default export has.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
pub struct AdapterShape {
    pub has_start: bool,
    pub has_control: bool,
    pub has_sees: bool,
    /// What `sees` gave, by case. After one that took too long, none is asked.
    pub seen: BTreeMap<String, Seen>,
    pub has_looks_up: bool,
    /// What `looks_up` gave, in the same way.
    pub tools: BTreeMap<String, Seen>,
    /// What `control` gave, in the same way.
    pub made: BTreeMap<String, Made>,
    /// What stands under each name that was looked up.
    pub assertions: BTreeMap<String, OwnEntry>,
    pub files: ListedFiles,
}

/// What `sees` or `looks_up` came to for one case.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Seen {
    Text(String),
    /// It returned something else.
    NoText,
    Threw(String),
    TooLong,
}

/// What `control` came to for one case.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Made {
    /// What it returned, as JSON text.
    Text(String),
    /// It returned something that JSON can't hold.
    NotJson,
    Threw(String),
    TooLong,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum OwnEntry {
    Missing,
    Function,
    /// `{ question }` with this text.
    Question(String),
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ListedFiles {
    /// Something else than a list of texts.
    NotAList,
    /// Empty when the adapter has no `files`.
    Paths(Vec<ListedFile>),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, TS)]
pub struct ListedFile {
    pub path: String,
    pub place: ListedPlace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ListedPlace {
    Missing,
    LeadsOutside,
    /// It is there, and is no file or can't be opened.
    CannotRead,
    Read,
}

/// What an adapter comes to for one eval.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum JudgedAdapter {
    /// One sentence or more for each, with what to do about it.
    Faults(Vec<String>),
    /// The texts that have to reach the target.
    Sound(Texts),
}

/// `None` when the eval has a problem of its own that `sonometer check` tells.
/// `root` and `found` are as in `check_repository`, and `eval` is a full id.
pub fn needs(
    root: &Folder<Definitions>,
    found: &BTreeMap<String, DataFile>,
    eval: &str,
) -> Option<AdapterNeeds> {
    about_eval(root, found, eval, |eval, known| {
        let adapted = project::adapted(eval, known)?;
        let ids: Vec<String> = (adapted.selected.iter())
            .map(|(id, _)| id.to_string())
            .collect();
        let parameters = adapted.parameters.iter();
        Some(AdapterNeeds {
            file: adapted.file.into(),
            case_file: adapted.case_file.into(),
            list: adapted.list.map(str::to_string),
            sees: match adapted.planted {
                Planted::Field(_) => Vec::new(),
                Planted::Adapter | Planted::Nothing => ids.clone(),
            },
            looks_up: ids,
            controls: adapted
                .generated
                .iter()
                .flatten()
                .map(ToString::to_string)
                .collect(),
            cases: adapted
                .played
                .iter()
                .map(|(id, place)| (id.to_string(), *place))
                .collect(),
            assertions: adapted.own.iter().map(|it| it.name.into()).collect(),
            parameters: parameters
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            seconds: SECONDS,
            turns: MOST_TURNS,
        })
    })?
}

/// Everything that is wrong at once, but for what only a loaded file can tell.
/// `None` as in `needs`, and when a function of the adapter is there and was not
/// asked about a case, which is no fault of the adapter.
pub fn judged(
    root: &Folder<Definitions>,
    found: &BTreeMap<String, DataFile>,
    eval: &str,
    adapter: &FoundAdapter,
) -> Option<JudgedAdapter> {
    about_eval(root, found, eval, |eval, known| {
        let adapted = project::adapted(eval, known)?;
        if let FoundAdapter::Loaded(shape) = adapter
            && !was_asked(&adapted, shape)
        {
            return None;
        }
        let not_given =
            |name: &str, question: &str| project::not_given(eval, known, name, question);
        let faults = faults::of(&adapted, adapter, not_given);
        Some(match adapter {
            FoundAdapter::Loaded(shape) if faults.is_empty() => {
                JudgedAdapter::Sound(texts(&adapted, shape))
            }
            _ => JudgedAdapter::Faults(faults),
        })
    })?
}

/// Whether `sees`, `looks_up` and `control` were asked about every case that they had to be.
fn was_asked(adapted: &Adapted, shape: &AdapterShape) -> bool {
    let of_all = |gave: &BTreeMap<String, Seen>| {
        let has_answer = |(id, _): &(&str, _)| gave.contains_key(*id);
        gave.values().any(|gave| *gave == Seen::TooLong) || adapted.selected.iter().all(has_answer)
    };
    let sees =
        !shape.has_sees || matches!(adapted.planted, Planted::Field(_)) || of_all(&shape.seen);
    let looks_up = !shape.has_looks_up || of_all(&shape.tools);
    let mut covered = adapted.generated.iter().flatten();
    let control = !shape.has_control
        || shape.made.values().any(|made| *made == Made::TooLong)
        || covered.all(|id| shape.made.contains_key(*id));
    sees && looks_up && control
}

fn texts(adapted: &Adapted, shape: &AdapterShape) -> Texts {
    let given = |gave: &BTreeMap<String, Seen>, id: &str| match gave.get(id)? {
        Seen::Text(text) => Some(text.clone()),
        Seen::NoText | Seen::Threw(_) | Seen::TooLong => None,
    };
    let text = |(id, case): &(&str, &crate::fields::Table)| {
        let text = match adapted.planted {
            Planted::Field(field) => case.get(field)?.as_str()?.to_string(),
            Planted::Adapter | Planted::Nothing => given(&shape.seen, id)?,
        };
        Some((id.to_string(), text))
    };
    Texts {
        by_case: adapted.selected.iter().filter_map(text).collect(),
        tools: (adapted.selected.iter())
            .filter_map(|(id, _)| Some((id.to_string(), given(&shape.tools, id)?)))
            .collect(),
        stay_out_of_controls: !matches!(adapted.planted, Planted::Nothing),
    }
}
