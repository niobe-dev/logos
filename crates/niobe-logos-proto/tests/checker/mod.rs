// SPDX-License-Identifier: Apache-2.0
// Copyright (c) Viacheslav Shynkarenko

//! The part of JSON Schema the published schemas use, checked by hand so
//! that a schema naming a keyword the checker does not know fails rather
//! than passes. Shared by the tests that hold a shape to its schema: this
//! crate's, and the binary's for the answers it prints.

#![allow(
    dead_code,
    reason = "each test binary that includes the checker uses part of it"
)]

use serde_json::{Map, Value};

/// The keywords the checker reads; any other in a schema fails the test.
const KNOWN: &[&str] = &[
    "$schema",
    "$id",
    "$defs",
    "$ref",
    "title",
    "description",
    "type",
    "properties",
    "required",
    "additionalProperties",
    "items",
    "enum",
    "const",
    "oneOf",
    "minimum",
    "minLength",
];

pub fn schema(text: &str) -> Value {
    serde_json::from_str(text).expect("a published schema is JSON")
}

/// Every way `value` breaks `schema`, each as the path to it and why;
/// none where it holds.
pub fn broken(root: &Value, schema: &Value, value: &Value, at: &str) -> Vec<String> {
    let Some(rules) = schema.as_object() else {
        return vec![format!("{at}: the schema is no object")];
    };
    let mut found = Vec::new();
    for key in rules.keys() {
        if !KNOWN.contains(&key.as_str()) {
            found.push(format!("{at}: the checker does not read `{key}`"));
        }
    }
    if let Some(reference) = rules.get("$ref").and_then(Value::as_str) {
        let name = reference
            .strip_prefix("#/$defs/")
            .expect("a reference names a definition");
        let target = root
            .get("$defs")
            .and_then(|defs| defs.get(name))
            .expect("a reference names a definition that is there");
        found.extend(broken(root, target, value, at));
    }
    if let Some(kind) = rules.get("type") {
        let kinds: Vec<&str> = match kind {
            Value::String(one) => vec![one.as_str()],
            Value::Array(many) => many.iter().filter_map(Value::as_str).collect(),
            _ => panic!("{at}: a type is a name or a list of names"),
        };
        if !kinds.iter().any(|kind| is(value, kind)) {
            found.push(format!("{at}: {value} is not {kinds:?}"));
        }
    }
    if let Some(allowed) = rules.get("enum").and_then(Value::as_array)
        && !allowed.contains(value)
    {
        found.push(format!("{at}: {value} is none of {allowed:?}"));
    }
    if let Some(only) = rules.get("const")
        && only != value
    {
        found.push(format!("{at}: {value} is not {only}"));
    }
    if let Some(least) = rules.get("minimum").and_then(Value::as_f64)
        && value.as_f64().is_some_and(|number| number < least)
    {
        found.push(format!("{at}: {value} is under {least}"));
    }
    if let Some(least) = rules.get("minLength").and_then(Value::as_u64) {
        let length = value.as_str().map(|text| text.chars().count() as u64);
        if length.is_some_and(|length| length < least) {
            found.push(format!("{at}: {value} is shorter than {least}"));
        }
    }
    if let Some(choices) = rules.get("oneOf").and_then(Value::as_array) {
        let held = choices
            .iter()
            .filter(|choice| broken(root, choice, value, at).is_empty())
            .count();
        if held != 1 {
            found.push(format!("{at}: {held} of oneOf's choices hold, not one"));
        }
    }
    if let Some(object) = value.as_object() {
        found.extend(object_broken(root, rules, object, at));
    }
    if let (Some(items), Some(array)) = (rules.get("items"), value.as_array()) {
        for (index, item) in array.iter().enumerate() {
            found.extend(broken(root, items, item, &format!("{at}[{index}]")));
        }
    }
    found
}

fn object_broken(
    root: &Value,
    rules: &Map<String, Value>,
    object: &Map<String, Value>,
    at: &str,
) -> Vec<String> {
    let mut found = Vec::new();
    let properties = rules.get("properties").and_then(Value::as_object);
    for required in rules
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if !object.contains_key(required) {
            found.push(format!("{at}: `{required}` is missing"));
        }
    }
    for (key, field) in object {
        match properties.and_then(|properties| properties.get(key)) {
            Some(rule) => found.extend(broken(root, rule, field, &format!("{at}.{key}"))),
            None if rules.get("additionalProperties") == Some(&Value::Bool(false)) => {
                found.push(format!("{at}: `{key}` is not allowed"));
            }
            None => {}
        }
    }
    found
}

fn is(value: &Value, kind: &str) -> bool {
    match kind {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "integer" => value.is_u64() || value.is_i64(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        other => panic!("`{other}` is no JSON type"),
    }
}

pub fn holds(text: &str, value: &Value) {
    let root = schema(text);
    let found = broken(&root, &root, value, "$");
    assert!(
        found.is_empty(),
        "{value:#}\nbreaks its schema:\n{found:#?}"
    );
}

pub fn fails(text: &str, value: &Value) {
    let root = schema(text);
    assert!(
        !broken(&root, &root, value, "$").is_empty(),
        "{value:#} should break its schema"
    );
}
