//! What the records have a place for.

use schemars::generate::SchemaSettings;
use serde_json::Value;
use sonometer_core::records::Record;
use std::collections::BTreeSet;

/// As the build writes it.
fn schema() -> Value {
    let settings = SchemaSettings::default().for_serialize();
    let schema = settings.into_generator().into_root_schema_for::<Record>();
    schema.to_value()
}

/// Every field name in a schema.
fn names(schema: &Value, found: &mut BTreeSet<String>) {
    if let Some(Value::Object(fields)) = schema.get("properties") {
        found.extend(fields.keys().cloned());
    }
    match schema {
        Value::Object(inner) => inner.values().for_each(|it| names(it, found)),
        Value::Array(inner) => inner.iter().for_each(|it| names(it, found)),
        _ => (),
    }
}

/// A new field changes this list, so that somebody asks whether it could hold
/// an account, an address, a secret or a path outside the repository.
#[test]
fn no_record_has_a_field_for_what_is_private() {
    let mut found = BTreeSet::new();
    names(&schema(), &mut found);
    let expected = "
        adapter adapter_files agrees amount approved_by arguments assertion
        assertions at attacker budget cached_input call came_back case cases change
        check commit configuration control controls covers digest end ended entry
        eval exceptions finish first_success fixed format held id input judge
        judge_validation judging kind left_out looked_for made message metric model
        model_answered model_asked models name number output parameters played_for
        prompts provider reached reached_trials reason recorded reference reply
        request right role roles run score scorer script selected shown spare_trials
        started status stopped stopping target text thinking_shown threshold
        tokens tool_calls trial trials_per_case turn turns uncommitted unit
        until_reached usage validation validation_set value verdict went_wrong why within
    ";
    let expected: Vec<&str> = expected.split_whitespace().collect();
    assert_eq!(
        found.iter().map(String::as_str).collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn the_schema_asks_for_every_field_of_every_record() {
    let schema = schema();
    let mut tables: Vec<&Value> = vec![&schema];
    tables.extend(schema["$defs"].as_object().unwrap().values());
    let choices = tables.iter().flat_map(|it| it["oneOf"].as_array());
    let choices: Vec<&Value> = choices.flatten().collect();
    let mut looked_at = 0;
    for table in tables.into_iter().chain(choices) {
        let Some(fields) = table["properties"].as_object() else {
            continue;
        };
        // A role that the eval doesn't use has no model.
        if fields.contains_key("attacker") {
            continue;
        }
        let required: BTreeSet<&str> = table["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let fields: BTreeSet<&str> = fields.keys().map(String::as_str).collect();
        assert_eq!(fields, required, "in: {table}");
        looked_at += 1;
    }
    assert!(looked_at > 30, "{looked_at}");
}
