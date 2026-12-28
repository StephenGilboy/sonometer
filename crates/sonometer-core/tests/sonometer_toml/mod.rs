//! `sonometer.toml`: the repository's name, its results folder and its prices.

use super::{UNKNOWN, check, parsed, places, unreadable, valid as valid_files};
use serde_json::{Value, json};
use sonometer_core::DEFINITION_FORMAT;
use sonometer_core::repository::{CachedInput, Definitions, Folder, Price, Repository};

const SONOMETER: &str = ".sonometer/sonometer.toml";

const SHORT_NAME: &str =
    "Write a name made of a to z, 0 to 9 and hyphens that starts with a letter.";
const RESULTS: &str =
    "Write the path of a folder inside the repository, starting from the repository's root.";
const DATE: &str = "Write the day the price was read, such as 2026-12-26.";

pub fn valid() -> Value {
    json!({ "format": 1, "slug": "harbour-desk", "name": "Harbour desk", "price": [price()] })
}

fn price() -> Value {
    json!({
        "provider": "example",
        "model": "model-a",
        "input_per_million": 0.30,
        "output_per_million": 2.00,
        "read_on": "2026-12-26",
        "source": "https://example.com/prices",
    })
}

/// A table with some of its fields changed. A null removes a field.
pub fn with(mut table: Value, changes: Value) -> Value {
    if let (Some(table), Value::Object(changes)) = (table.as_object_mut(), changes) {
        table.extend(changes);
        table.retain(|_, value| !value.is_null());
    }
    table
}

fn with_prices(prices: &[Value]) -> Value {
    with(valid(), json!({ "price": prices }))
}

fn folder(sonometer: Value) -> Folder<Definitions> {
    Folder::Open(Definitions {
        sonometer: parsed(sonometer),
        ..valid_files()
    })
}

/// Each finding's field and what it says, all of them in `sonometer.toml`.
fn check_sonometer(file: Value) -> Vec<(String, String)> {
    let findings = check(folder(file));
    places(&findings)
        .into_iter()
        .map(|(file, field, said)| {
            assert_eq!(file, SONOMETER);
            (field.unwrap_or_default().to_string(), said)
        })
        .collect()
}

fn fields(file: Value) -> Vec<String> {
    check_sonometer(file)
        .into_iter()
        .map(|(field, _)| field)
        .collect()
}

fn repository(file: Value) -> Repository {
    super::repository(&folder(file))
}

#[test]
fn a_repository_with_no_prices_gives_no_findings() {
    assert_eq!(fields(valid()), [""; 0]);
    assert_eq!(fields(with(valid(), json!({ "price": null }))), [""; 0]);
    assert_eq!(fields(with_prices(&[])), [""; 0]);
}

#[test]
fn a_missing_wrong_or_blank_value_is_one_problem_that_says_what_to_write() {
    let format = format!("Write `format = {DEFINITION_FORMAT}`.");
    let text = "is not text in quotes";
    let number = "is not a number without quotes";
    let dollars = |what: &str| format!("Write the US dollars for a million {what}, 0 or more.");
    let top = [
        ("format", number, format),
        ("slug", text, SHORT_NAME.into()),
        (
            "name",
            text,
            "Write the repository's name as people know it.".into(),
        ),
        ("results", text, RESULTS.into()),
    ];
    let in_price = [
        (
            "provider",
            text,
            "Write the name of the model's provider.".into(),
        ),
        (
            "model",
            text,
            "Write the provider's own id for the model.".into(),
        ),
        ("input_per_million", number, dollars("input tokens")),
        ("output_per_million", number, dollars("output tokens")),
        (
            "cached_input_per_million",
            number,
            dollars("cached input tokens"),
        ),
        ("read_on", "is not a date", DATE.into()),
        (
            "source",
            text,
            "Write the link the price was read from.".into(),
        ),
    ];
    let cases = top
        .iter()
        .map(|row| (row, "", true))
        .chain(in_price.iter().map(|row| (row, "price.1.", false)));
    for ((name, wrong_type, needs), path, at_top) in cases {
        let said = |value: Value| {
            let change = json!({ *name: value });
            let file = if at_top {
                with(valid(), change)
            } else {
                with_prices(&[with(price(), change)])
            };
            check_sonometer(file)
        };
        let problem = |wrong: &str| {
            [(
                format!("{path}{name}"),
                format!("`{name}` {wrong}. {needs}"),
            )]
        };
        if ["results", "cached_input_per_million"].contains(name) {
            assert_eq!(said(Value::Null), []);
        } else {
            assert_eq!(said(Value::Null), problem("is missing"));
        }
        for value in [json!(true), json!(["a"]), json!({ "a": 1 })] {
            assert_eq!(said(value), problem(wrong_type));
        }
        if wrong_type.contains("number") {
            assert_eq!(said(json!("nan")), problem(wrong_type));
            assert_eq!(said(json!("1")), problem(wrong_type));
        } else {
            assert_eq!(said(json!(7)), problem(wrong_type));
            assert_eq!(said(json!(" ")), problem("is blank"));
        }
    }
}

#[test]
fn format_is_1_and_may_be_written_as_a_decimal() {
    let said = |value: Value| check_sonometer(with(valid(), json!({ "format": value })));
    for right in [json!(1), json!(1.0)] {
        assert_eq!(said(right), []);
    }
    let problem = |wrong: &str| {
        [(
            "format".to_string(),
            format!("`format` {wrong}. Write `format = 1`."),
        )]
    };
    for other in [json!(0), json!(2), json!(2.0), json!(-1)] {
        let wrong = "is a definition format that this version of Sonometer cannot read";
        assert_eq!(said(other), problem(wrong));
    }
    assert_eq!(said(json!(1.5)), problem("is not a whole number"));
}

#[test]
fn a_short_name_is_small_letters_digits_and_hyphens_after_a_letter() {
    let said = |slug: &str| check_sonometer(with(valid(), json!({ "slug": slug })));
    for right in ["a", "z", "a-1", "a0-9z", "a-"] {
        assert_eq!(said(right), [], "{right}");
    }
    for wrong in [
        "1a", "-a", "A", "aB", "é", "aé", "a_b", "a b", "a/b", "a.b", " a", "a ",
    ] {
        let said_wrong = format!("`slug` is not a short name. {SHORT_NAME}");
        assert_eq!(said(wrong), [("slug".to_string(), said_wrong)], "{wrong}");
    }
}

#[test]
fn a_path_stays_inside_the_repository() {
    let said = |path: &str| check_sonometer(with(valid(), json!({ "results": path })));
    for right in [
        ".",
        "./out",
        "out/evals/",
        "a/../b",
        "a/b/../../c",
        "a//b",
        "a..b/..c",
        "...",
        "ab:/c",
        "é/c",
        "..é",
    ] {
        assert_eq!(said(right), [], "{right}");
    }
    let absolute = "does not start from the repository's root";
    let outside = "leads outside the repository";
    for (path, wrong) in [
        ("/etc/passwd", absolute),
        ("/", absolute),
        (r"\other", absolute),
        (r"C:\other", absolute),
        ("c:other", absolute),
        ("..", outside),
        ("../other", outside),
        (r"..\other", outside),
        ("a/../../b", outside),
        ("a//../../b", outside),
        ("./../a", outside),
        ("a/../../a/b", outside),
    ] {
        let said_wrong = format!("`results` {wrong}. {RESULTS}");
        assert_eq!(said(path), [("results".to_string(), said_wrong)], "{path}");
    }
}

#[test]
fn a_date_is_a_real_day() {
    let said =
        |date: &str| check_sonometer(with_prices(&[with(price(), json!({ "read_on": date }))]));
    for right in [
        "2026-01-31",
        "2026-03-31",
        "2026-04-30",
        "2026-05-31",
        "2026-06-30",
        "2026-07-31",
        "2026-08-31",
        "2026-09-30",
        "2026-10-31",
        "2026-11-30",
        "2026-12-31",
        "2026-02-28",
        "2028-02-29",
        "2000-02-29",
        "2026-12-01",
    ] {
        assert_eq!(said(right), [], "{right}");
    }
    for wrong in [
        "2026-02-29",
        "2100-02-29",
        "2028-02-30",
        "2026-01-32",
        "2026-04-31",
        "2026-06-31",
        "2026-09-31",
        "2026-11-31",
        "2026-13-01",
        "2026-00-01",
        "2026-12-00",
        "2026-1-01",
        "2026-01-1",
        "2026-012-26",
        "2026-12-026",
        "2026-12-26-",
        "2026-12",
        "26-12-26",
        "2026-12-26T10:00:00Z",
        "2026/12/26",
        "26-12-2026",
        "2026-+1-01",
        "2026-12-2é",
        "today",
    ] {
        let said_wrong = format!("`read_on` is not a real date. {DATE}");
        assert_eq!(
            said(wrong),
            [("price.1.read_on".to_string(), said_wrong)],
            "{wrong}"
        );
    }
}

#[test]
fn an_amount_is_0_or_more() {
    for name in [
        "input_per_million",
        "output_per_million",
        "cached_input_per_million",
    ] {
        let said =
            |amount: Value| check_sonometer(with_prices(&[with(price(), json!({ name: amount }))]));
        for right in [json!(0), json!(0.0), json!(3), json!(0.01)] {
            assert_eq!(said(right), []);
        }
        let found = said(json!(-0.01));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, format!("price.1.{name}"));
        assert!(
            found[0]
                .1
                .starts_with(&format!("`{name}` is less than 0. Write the US dollars"))
        );
    }
}

#[test]
fn problems_come_out_in_the_order_of_the_fields_and_prices_are_named_by_position() {
    let fault = json!({ "colour": 1, "id": "p", "slug": "p", "source": "", "provider": 1 });
    let changes = json!({
        "aside": 1, "zoo": 1, "format": 2, "slug": "A", "name": "", "results": "..",
        "price": [price(), with(price(), fault), with(price(), json!({ "read_on": 1 }))],
    });
    let expected = [
        "format",
        "slug",
        "name",
        "results",
        "price.2.provider",
        "price.2.source",
        "price.2.colour",
        "price.2.id",
        "price.2.slug",
        "price.3.read_on",
        "aside",
        "zoo",
    ];
    let said = check_sonometer(with(valid(), changes));
    assert_eq!(
        said.iter().map(|(field, _)| field).collect::<Vec<_>>(),
        expected
    );
    assert!(said.contains(&("price.2.colour".to_string(), UNKNOWN.to_string())));
}

#[test]
fn prices_that_are_not_a_list_of_tables_are_one_problem() {
    for value in [json!(3), price(), json!([price(), 3])] {
        let said =
            "`price` is not a list of tables. Start each one with [[price]] on a line of its own.";
        let file = with(valid(), json!({ "price": value }));
        assert_eq!(
            check_sonometer(file.clone()),
            [("price".to_string(), said.to_string())]
        );
        assert_eq!(
            repository(file).prices.price_for("example", "model-a"),
            None
        );
    }
}

#[test]
fn a_sonometer_file_that_cannot_be_read_is_one_problem_before_those_of_other_files() {
    for (sonometer, said) in unreadable(SONOMETER) {
        let root = Folder::Open(Definitions {
            sonometer,
            requirements: parsed(
                json!({ "colour": 1, "requirement": [super::valid_requirement("R1")] }),
            ),
            ..valid_files()
        });
        let repository = super::repository(&root);
        assert_eq!(repository.results, None);
        assert_eq!(repository.prices.price_for("example", "model-a"), None);
        let findings = check(root);
        let expected = [
            (SONOMETER, None, said),
            (super::REQUIREMENTS, Some("colour"), UNKNOWN.to_string()),
        ];
        assert_eq!(places(&findings), expected);
    }
}

#[test]
fn the_results_folder_has_a_default_and_is_not_known_when_it_has_a_fault() {
    let results = |value: Value| repository(with(valid(), json!({ "results": value }))).results;
    assert_eq!(results(Value::Null).as_deref(), Some(".sonometer/results"));
    assert_eq!(results(json!("out/evals")).as_deref(), Some("out/evals"));
    assert_eq!(results(json!("../out")), None);
    assert_eq!(results(json!(7)), None);
}

/// A price told apart by its input amount.
fn dated(read_on: &str, input: f64) -> Value {
    with(
        price(),
        json!({ "read_on": read_on, "input_per_million": input }),
    )
}

/// The input amount of the price chosen for `model-a` of `example`.
fn chosen(prices: &[Value]) -> Option<f64> {
    let price = repository(with_prices(prices))
        .prices
        .price_for("example", "model-a")?;
    assert_eq!(price.output_per_million, 2.0);
    Some(price.input_per_million)
}

#[test]
fn a_price_is_found_by_its_provider_and_model() {
    let prices = [
        with(
            price(),
            json!({ "model": "model-b", "input_per_million": 5 }),
        ),
        price(),
        with(
            price(),
            json!({ "provider": "other", "input_per_million": 7 }),
        ),
    ];
    let prices = repository(with_prices(&prices)).prices;
    let found = |provider, model| prices.price_for(provider, model);
    let price = |input_per_million| {
        Some(Price {
            input_per_million,
            output_per_million: 2.0,
            cached_input: CachedInput::OrdinaryPrice,
        })
    };
    assert_eq!(found("example", "model-a"), price(0.3));
    assert_eq!(found("example", "model-b"), price(5.0));
    assert_eq!(found("other", "model-a"), price(7.0));
    assert_eq!(found("other", "model-b"), None);
    assert_eq!(chosen(&[]), None);
}

#[test]
fn a_price_for_cached_input_is_there_or_missing_or_has_a_fault() {
    let cached = |value: Value| {
        let price = with(price(), json!({ "cached_input_per_million": value }));
        let found = repository(with_prices(&[price])).prices;
        found.price_for("example", "model-a").unwrap().cached_input
    };
    assert_eq!(cached(Value::Null), CachedInput::OrdinaryPrice);
    assert_eq!(cached(json!(0.03)), CachedInput::PerMillion(0.03));
    assert_eq!(cached(json!(0)), CachedInput::PerMillion(0.0));
    for faulty in [json!(-1), json!("0.03"), json!([])] {
        assert_eq!(cached(faulty), CachedInput::Unknown);
    }
}

#[test]
fn the_price_read_last_is_used_and_the_lower_one_when_the_days_match() {
    let (old, new) = (dated("2025-12-31", 1.0), dated("2026-01-01", 2.0));
    assert_eq!(chosen(&[old.clone(), new.clone()]), Some(2.0));
    assert_eq!(chosen(&[new, old]), Some(2.0));
    let (first, second) = (dated("2026-01-01", 1.0), dated("2026-01-01", 2.0));
    assert_eq!(chosen(&[first.clone(), second.clone()]), Some(2.0));
    assert_eq!(chosen(&[second, first]), Some(1.0));
}

#[test]
fn a_fault_in_the_price_that_might_be_used_leaves_no_price() {
    let sound = dated("2026-01-01", 1.0);
    for fault in [
        json!({ "provider": "" }),
        json!({ "model": 7 }),
        json!({ "input_per_million": -1 }),
        json!({ "output_per_million": "2" }),
        json!({ "read_on": "today" }),
    ] {
        let faulty = with(dated("2026-01-02", 2.0), fault);
        assert_eq!(chosen(&[sound.clone(), faulty.clone()]), None, "{faulty}");
        assert_eq!(chosen(&[faulty.clone(), sound.clone()]), None, "{faulty}");
        if faulty["read_on"] != "today" {
            // Read on the same day, the lower one is the one to use.
            let same_day = with(faulty, json!({ "read_on": "2026-01-01" }));
            assert_eq!(chosen(&[sound.clone(), same_day.clone()]), None);
            assert_eq!(chosen(&[same_day, sound.clone()]), Some(1.0));
        }
    }
}

#[test]
fn a_fault_that_cannot_change_the_price_leaves_it_as_it_is() {
    let sound = dated("2026-01-01", 1.0);
    let newer = dated("2026-01-02", 2.0);
    for (faulty, expected) in [
        (
            with(
                dated("2025-01-01", 2.0),
                json!({ "output_per_million": -1 }),
            ),
            1.0,
        ),
        (with(dated("2025-01-01", 2.0), json!({ "model": "" })), 1.0),
        (
            with(
                newer.clone(),
                json!({ "model": "model-b", "read_on": "today" }),
            ),
            1.0,
        ),
        (
            with(
                newer.clone(),
                json!({ "provider": "other", "input_per_million": -1 }),
            ),
            1.0,
        ),
        (with(newer.clone(), json!({ "source": "" })), 2.0),
        (
            with(newer.clone(), json!({ "cached_input_per_million": -1 })),
            2.0,
        ),
        (with(newer, json!({ "colour": 1 })), 2.0),
    ] {
        assert_eq!(fields(with_prices(std::slice::from_ref(&faulty))).len(), 1);
        assert_eq!(
            chosen(&[sound.clone(), faulty.clone()]),
            Some(expected),
            "{faulty}"
        );
    }
}
