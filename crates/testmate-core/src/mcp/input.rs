//! Why tool arguments don't fit (QA P7 F1, MCP 2025-11-25 SEP-1303): an
//! input that fails the tool's input schema is a tool error (`bad_input`)
//! that names the field and what it takes, so the model can fix the call.
//! The text is built from the served schema snapshot, never from the
//! value the app sent, so nothing from outside comes back in it.

use serde_json::Value;

/// The longest detail text (the whole tool error stays short).
pub const DETAIL_MAX_CHARS: usize = 200;

/// The input schema of `tool`, from the served snapshot.
fn input_schema(tool: &str) -> Option<Value> {
    let snap: Vec<Value> = serde_json::from_str(super::SCHEMAS_JSON).ok()?;
    snap.into_iter()
        .find(|s| s["name"] == tool)
        .map(|mut s| s["inputSchema"].take())
}

fn type_name(t: &str) -> &str {
    match t {
        "string" => "a string",
        "integer" => "a whole number",
        "number" => "a number",
        "boolean" => "true or false",
        "array" => "a list",
        "object" => "an object",
        other => other,
    }
}

fn type_ok(want: &str, v: &Value) -> bool {
    match want {
        "string" => v.is_string(),
        "integer" => v.is_i64() || v.is_u64(),
        "number" => v.is_number(),
        "boolean" => v.is_boolean(),
        "array" => v.is_array(),
        "object" => v.is_object(),
        _ => true,
    }
}

fn enum_list(e: &[Value]) -> String {
    e.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")
}

/// The first problem with `v` against the property schema `s`, as a
/// phrase after the field name ("must be …").
fn value_problem(s: &Value, v: &Value) -> Option<String> {
    if let Some(t) = s["type"].as_str() {
        if !type_ok(t, v) {
            return Some(format!("must be {}", type_name(t)));
        }
    }
    if let Some(e) = s["enum"].as_array() {
        if !e.contains(v) {
            return Some(format!("must be one of {}", enum_list(e)));
        }
    }
    if let Some(n) = v.as_f64() {
        let (min, max) = (s["minimum"].as_f64(), s["maximum"].as_f64());
        let out = min.is_some_and(|m| n < m) || max.is_some_and(|m| n > m);
        if out {
            return Some(match (min, max) {
                (Some(a), Some(b)) => format!("must be from {a} to {b}"),
                (Some(a), None) => format!("must be {a} or more"),
                (None, Some(b)) => format!("must be {b} or less"),
                (None, None) => unreachable!("out needs a bound"),
            });
        }
    }
    if let Some(text) = v.as_str() {
        let n = text.chars().count() as u64;
        if s["minLength"].as_u64().is_some_and(|m| n < m) {
            return Some("must not be empty".to_string());
        }
        if let Some(m) = s["maxLength"].as_u64().filter(|m| n > *m) {
            return Some(format!("is longer than {m} characters"));
        }
        // The one pattern the tools use: printable ASCII, no spaces.
        if s["pattern"] == "^[!-~]+$" && !text.bytes().all(|b| (0x21..=0x7e).contains(&b)) {
            return Some("must be printable ASCII with no spaces".to_string());
        }
    }
    if let Some(items) = v.as_array() {
        if let Some(m) = s["maxItems"].as_u64().filter(|m| items.len() as u64 > *m) {
            return Some(format!("may have at most {m} items"));
        }
        for item in items {
            if let Some(p) = value_problem(&s["items"], item) {
                return Some(format!("items {p}"));
            }
        }
    }
    None
}

fn cut(s: String) -> String {
    if s.chars().count() <= DETAIL_MAX_CHARS {
        return s;
    }
    let mut t: String = s.chars().take(DETAIL_MAX_CHARS - 1).collect();
    t.push('…');
    t
}

/// What is wrong with `args` for `tool`, e.g. "status must be one of pass,
/// fail, blocked, skip". `None` when the schema finds nothing: the caller
/// then names the tool-specific rule (a cursor we never gave, …).
pub fn input_problem(tool: &str, args: &Value) -> Option<String> {
    let schema = input_schema(tool)?;
    let Some(obj) = args.as_object() else {
        return Some("the arguments must be an object".to_string());
    };
    let props = schema["properties"].as_object();
    let names = || props.map(|p| p.keys().map(String::as_str).collect::<Vec<_>>().join(", "));
    // The unknown name itself is the app's text: it is not repeated.
    if obj.keys().any(|key| props.is_none_or(|p| !p.contains_key(key))) {
        return Some(cut(match names().filter(|n| !n.is_empty()) {
            Some(n) => format!("{tool} has an input it doesn't take; it takes only {n}"),
            None => format!("{tool} takes no inputs"),
        }));
    }
    for req in schema["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if !obj.contains_key(req) {
            return Some(format!("{req} is required"));
        }
    }
    let props = props?;
    for (key, s) in props {
        if let Some(v) = obj.get(key) {
            if let Some(p) = value_problem(s, v) {
                return Some(cut(format!("{key} {p}")));
            }
        }
    }
    None
}
