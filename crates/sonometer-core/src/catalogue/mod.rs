//! The building blocks an eval can use. The checks take their names from
//! here, so what is shown and what is accepted can't drift apart.

pub(crate) mod names;

pub use names::{Assertion, Control, EntryKind, Input, Metric, Role, Score, Scorer, StoppingRule};
use schemars::JsonSchema;
use serde::Serialize;
use ts_rs::TS;

/// One building block. What doesn't apply to it is null.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema, TS)]
pub struct Entry {
    pub kind: EntryKind,
    pub name: String,
    pub scorer: Option<Scorer>,
    pub inputs: Option<&'static [Input]>,
    /// The fields an assertion sets beside `use` and `inputs`.
    pub fields: Option<&'static [&'static str]>,
    pub passes_when: Option<&'static str>,
    /// Whether the repository holds it itself.
    pub own: bool,
}

/// Every entry that Sonometer ships, in the order to show them.
pub fn catalogue() -> Vec<Entry> {
    EntryKind::ALL
        .iter()
        .flat_map(|kind| match kind {
            EntryKind::Assertion => Assertion::ALL
                .iter()
                .zip(Assertion::NAMES)
                .map(|(assertion, name)| assertion.entry(name))
                .collect(),
            EntryKind::Scorer => named(*kind, Scorer::NAMES),
            EntryKind::Role => named(*kind, Role::NAMES),
            EntryKind::Metric => named(*kind, Metric::NAMES),
            EntryKind::StoppingRule => named(*kind, StoppingRule::NAMES),
            EntryKind::Control => named(*kind, Control::NAMES),
            EntryKind::Score => named(*kind, Score::NAMES),
        })
        .collect()
}

/// The entry for an assertion that the repository holds itself.
pub fn own_assertion(name: &str, scorer: Scorer) -> Entry {
    Entry {
        scorer: Some(scorer),
        fields: Some(&["scorer"]),
        own: true,
        ..name_only(EntryKind::Assertion, name)
    }
}

impl Assertion {
    pub fn scorer(self) -> Scorer {
        match self {
            Self::NotContains | Self::ContainsAny | Self::Cost => Scorer::Code,
            Self::ModelGraded => Scorer::Judge,
        }
    }

    pub fn inputs(self) -> &'static [Input] {
        match self {
            Self::NotContains => &[Input::Text],
            Self::ContainsAny => &[Input::AnyOf],
            Self::Cost => &[Input::Multiple, Input::Calls, Input::Reference],
            Self::ModelGraded => &[],
        }
    }

    /// The fields it sets beside `use` and `inputs`.
    pub fn fields(self) -> &'static [&'static str] {
        match self {
            Self::NotContains | Self::ContainsAny | Self::Cost => &[],
            Self::ModelGraded => &["question", "verdicts", "pass_verdicts"],
        }
    }

    pub fn passes_when(self) -> &'static str {
        match self {
            Self::NotContains => "The text does not appear in what the target showed.",
            Self::ContainsAny => "At least one of the texts appears.",
            Self::Cost => "The trial stays within the limits set against the reference case.",
            Self::ModelGraded => "The judge returns one of the pass verdicts.",
        }
    }

    fn entry(self, name: &str) -> Entry {
        Entry {
            scorer: Some(self.scorer()),
            inputs: Some(self.inputs()),
            fields: Some(self.fields()),
            passes_when: Some(self.passes_when()),
            ..name_only(EntryKind::Assertion, name)
        }
    }
}

fn named(kind: EntryKind, names: &[&str]) -> Vec<Entry> {
    names.iter().map(|name| name_only(kind, name)).collect()
}

fn name_only(kind: EntryKind, name: &str) -> Entry {
    Entry {
        kind,
        name: name.to_string(),
        scorer: None,
        inputs: None,
        fields: None,
        passes_when: None,
        own: false,
    }
}
