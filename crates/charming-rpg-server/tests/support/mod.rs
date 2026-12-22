//! What the server's tests share.

// Each test file uses its own part of this
#![allow(dead_code)]

use std::path::PathBuf;

pub mod skirmish;

/// The `content/` directory.
pub fn content() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

/// An answer's JSON, held to the API's rules, or `null` for one which is
/// not JSON.
pub fn answer(bytes: &[u8]) -> serde_json::Value {
    let value = serde_json::from_slice(bytes).unwrap_or(serde_json::Value::Null);
    holds_the_rules(&value);
    value
}

/// Holds an answer to the API's rules (see How answers look in docs/API.md): no
/// `null`, as a field with no value is left out; every number fits
/// JavaScript exactly, and none is a float, as a game's values and the
/// random generator's state are text; and a value, an area or an input is
/// in the API's form, tagged by `kind`, never as it is stored, in a
/// Timeline entry too, whose own kind is its name (see Tags in docs/API.md).
pub fn holds_the_rules(v: &serde_json::Value) {
    // A game system's rules, sent for the module in the browser, are the
    // language's own, as it is read, and only the module reads them (see
    // What is left of the API's shape in BACKLOG.md)
    let language = v.get("entity_types").is_some() && v.get("choice_process").is_some();
    held(v, "", !language);
}

/// The tags of a value and an area as they are stored, e.g. `{"Number":
/// "40.1"}`, which an answer never has.
const STORED_TAGS: [&str; 13] = [
    "Bool", "Number", "String", "List", "Entity", "Object", "Point", "Area", "Block", "Circle",
    "Square", "Line", "Cone",
];

/// An input, which is tagged by `kind`, as stored ones are not.
fn tagged_input(v: &serde_json::Value, at: &str) {
    let tagged = v.as_object().is_some_and(|o| o.contains_key("kind"));
    assert!(tagged, "the input at `{at}` is not tagged by `kind`: {v}");
}

/// `ours` says whether `v` is the API's own, and so has no enum as it is
/// stored.
fn held(v: &serde_json::Value, at: &str, ours: bool) {
    use serde_json::Value;
    if let Value::Object(fields) = v
        && fields.len() == 1
        && let Some(tag) = fields.keys().next()
    {
        assert!(
            !STORED_TAGS.contains(&tag.as_str()),
            "`{at}` is as it is stored, `{{\"{tag}\": ...}}`, not tagged by `kind`: {v}"
        );
    }
    // Any enum as it is stored, `{"Started": {...}}`, which serde writes
    // unless told otherwise, but for a draft's choices, which the module in
    // the browser reads back as they are stored, and are not the API's own
    // yet (see What is left of the API's shape in BACKLOG.md)
    if let Value::Object(fields) = v
        && ours
        && !(at.contains("/state/") && at.contains("/choices/"))
        && fields.len() == 1
        && let Some((tag, inner)) = fields.iter().next()
        && tag.len() > 1
        && tag.starts_with(|c: char| c.is_ascii_uppercase())
        && tag.chars().any(|c| c.is_ascii_lowercase())
        && !tag.contains(' ')
        && (inner.is_object() || inner.is_array())
    {
        panic!(
            "`{at}` is an enum as it is stored, `{{\"{tag}\": ...}}`, not tagged by `kind`: {v}"
        );
    }
    assert!(
        v.as_str() != Some("Null"),
        "`{at}` is nothing as it is stored, \"Null\", not `{{\"kind\": \"none\"}}`"
    );
    match v {
        Value::Number(n) => {
            let fits = n.as_u64().is_some_and(|n| n < 1 << 53)
                || n.as_i64().is_some_and(|n| n.unsigned_abs() < 1 << 53);
            assert!(fits, "{n} at `{at}` is not an exact JSON number");
        }
        // A draft's choices are as stored, where a value an `assign` step
        // hands out from a list, not given yet, is null (see What is left of
        // the API's shape in BACKLOG.md)
        Value::Null if at.contains("/state/") && at.contains("/choices/") => {}
        Value::Null if !at.is_empty() => panic!("`{at}` is null, where it should be left out"),
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                held(item, &format!("{at}/{i}"), ours);
            }
        }
        Value::Object(fields) => {
            // A Timeline entry's kind is its name, in snake_case, not
            // `{"Roll": ...}` as it is stored
            if fields.contains_key("tick") && fields.contains_key("sequence") {
                let kind = fields.get("kind").and_then(Value::as_str);
                assert!(
                    kind.is_some_and(|k| k.chars().all(|c| c.is_ascii_lowercase() || c == '_')),
                    "the Timeline entry at `{at}` is not tagged by `kind` in snake_case: {v}"
                );
            }
            for (name, field) in fields {
                let here = format!("{at}/{name}");
                // An expression of the language, sent for the module in the
                // browser, keeps its own form, `"kind": {"Call": ...}`, for
                // now (see What is left of the API's shape in BACKLOG.md),
                if name == "kind" && field.is_object() {
                    continue;
                }
                // As is a preview's plan, which only the module reads.
                if name == "plan" {
                    continue;
                }
                match (name.as_str(), field) {
                    ("inputs", Value::Object(inputs)) => {
                        for (input, value) in inputs {
                            tagged_input(value, &format!("{here}/{input}"));
                        }
                    }
                    ("input", Value::Number(_) | Value::Array(_) | Value::Object(_)) => {
                        tagged_input(field, &here);
                    }
                    _ => {}
                }
                held(field, &here, ours);
            }
        }
        _ => {}
    }
}
