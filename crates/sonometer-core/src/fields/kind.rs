//! What a field may hold.

use serde_json::Value;

#[derive(Clone, Copy)]
pub enum Kind {
    Text,
}

impl Kind {
    /// What is wrong with a value, to follow the field's name in a sentence.
    pub fn fault(self, value: &Value) -> Option<&'static str> {
        match self {
            Kind::Text => match value.as_str() {
                None => Some("is not text"),
                Some(text) if text.trim().is_empty() => Some("is blank"),
                Some(_) => None,
            },
        }
    }

    /// One sentence that says what to write instead.
    pub fn needs(self) -> &'static str {
        match self {
            Kind::Text => "Write some text in quotes.",
        }
    }
}
