//! `sonometer.toml`: the repository's name and the prices of its models.

use crate::fields::{
    Field, Kind, Place, Table, check_fields, check_items, check_unknown, items, optional, required,
    sound, sound_text,
};
use crate::finding::Finding;
use serde_json::Value;

const DEFAULT_RESULTS: &str = ".sonometer/results";

const FIELDS: &[Field] = &[
    required("format", Kind::Format, "Write `format = 1`."),
    required(
        "slug",
        Kind::ShortName,
        "Write a name made of a to z, 0 to 9 and hyphens that starts with a letter.",
    ),
    required(
        "name",
        Kind::Text,
        "Write the repository's name as people know it.",
    ),
    optional(
        "results",
        Kind::Path,
        "Write the path of a folder inside the repository, starting from the repository's root.",
    ),
];

const PRICES: Field = optional(
    "price",
    Kind::Tables,
    "Start each one with [[price]] on a line of its own.",
);

const PRICE: &[Field] = &[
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
        "input_per_million",
        Kind::Dollars,
        "Write the US dollars for a million input tokens, 0 or more.",
    ),
    required(
        "output_per_million",
        Kind::Dollars,
        "Write the US dollars for a million output tokens, 0 or more.",
    ),
    optional(
        "cached_input_per_million",
        Kind::Dollars,
        "Write the US dollars for a million cached input tokens, 0 or more.",
    ),
    required(
        "read_on",
        Kind::Date,
        "Write the day the price was read, such as 2026-12-26.",
    ),
    required(
        "source",
        Kind::Text,
        "Write the link the price was read from.",
    ),
];

/// US dollars for a million tokens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Price {
    pub input_per_million: f64,
    pub output_per_million: f64,
    pub cached_input: CachedInput,
}

/// What cached input costs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CachedInput {
    /// The file gives no price of its own for it.
    OrdinaryPrice,
    /// US dollars for a million tokens.
    PerMillion(f64),
    /// The file gives one, and it has a fault.
    Unknown,
}

/// Every price in the file. What has a fault is `None`.
#[derive(Debug, Default)]
pub struct Prices(Vec<Row>);

#[derive(Debug)]
struct Row {
    provider: Option<String>,
    model: Option<String>,
    read_on: Option<String>,
    price: Option<Price>,
}

impl Prices {
    /// The price read last, and of two read on one day the lower in the file.
    /// `None` when there is none, or when a fault leaves it open which it is
    /// or what it says.
    pub fn price_for(&self, provider: &str, model: &str) -> Option<Price> {
        self.row_for(provider, model)?.price
    }

    /// The day on which that price was read. `None` when nobody can say which it
    /// is.
    pub fn read_on(&self, provider: &str, model: &str) -> Option<&str> {
        self.row_for(provider, model)?.read_on.as_deref()
    }

    fn row_for(&self, provider: &str, model: &str) -> Option<&Row> {
        let could_be =
            |field: &Option<String>, wanted| field.as_deref().is_none_or(|it| it == wanted);
        let candidates = self
            .0
            .iter()
            .filter(|row| could_be(&row.provider, provider) && could_be(&row.model, model))
            .map(|row| row.read_on.as_ref().map(|read_on| (read_on, row)))
            .collect::<Option<Vec<_>>>()?;
        let (_, row) = candidates.into_iter().max_by_key(|(read_on, _)| *read_on)?;
        row.provider.as_ref().and(row.model.as_ref()).map(|_| row)
    }
}

pub fn check(file: &str, table: &Table) -> Vec<Finding> {
    let top = Place::top(file);
    let known: Vec<&str> = FIELDS
        .iter()
        .map(|field| field.name)
        .chain([PRICES.name])
        .collect();
    let check_price = |place: &Place, _, price: &Table| {
        let known: Vec<&str> = PRICE.iter().map(|field| field.name).collect();
        [
            check_fields(place, price, PRICE, |_| None),
            check_unknown(place, price, &known),
        ]
        .concat()
    };
    [
        check_fields(&top, table, FIELDS, |_| None),
        check_items(&top, table, &PRICES, |_| None, check_price),
        check_unknown(&top, table, &known),
    ]
    .concat()
}

/// The folder results are written to, or `None` when `results` has a fault.
pub fn results(table: &Table) -> Option<String> {
    match table.get("results") {
        None => Some(DEFAULT_RESULTS.to_string()),
        Some(_) => sound_text(table, FIELDS, "results"),
    }
}

pub fn prices(table: &Table) -> Prices {
    let row = |price: &Table| {
        let dollars = |name| sound(price, PRICE, name).and_then(Value::as_f64);
        let cached_input = match price.get("cached_input_per_million") {
            None => CachedInput::OrdinaryPrice,
            Some(_) => dollars("cached_input_per_million")
                .map_or(CachedInput::Unknown, CachedInput::PerMillion),
        };
        Row {
            provider: sound_text(price, PRICE, "provider"),
            model: sound_text(price, PRICE, "model"),
            read_on: sound_text(price, PRICE, "read_on"),
            price: dollars("input_per_million")
                .zip(dollars("output_per_million"))
                .map(|(input_per_million, output_per_million)| Price {
                    input_per_million,
                    output_per_million,
                    cached_input,
                }),
        }
    };
    Prices(
        items(table, "price")
            .unwrap_or_default()
            .into_iter()
            .map(row)
            .collect(),
    )
}
