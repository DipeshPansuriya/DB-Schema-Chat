//! Model output is untrusted: it is checked here, whatever the engine promises.

use std::fmt;

use dbsc_core::LlmError;
use serde::de::{DeserializeSeed, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

/// Model output is untrusted: it is checked against the schema, whatever the engine promises.
pub fn parse_reply(content: &str, schema: &Value) -> Result<Value, LlmError> {
    let mut text = content.trim();
    if text.starts_with("```") && text.ends_with("```") && text.len() > 6 {
        let start = text.find('\n').map_or(0, |end| end + 1);
        text = text[start.min(text.len() - 3)..text.len() - 3].trim();
    }
    let mut reader = serde_json::Deserializer::from_str(text);
    Strict
        .deserialize(&mut reader)
        .and_then(|value| reader.end().map(|()| value))
        .ok()
        .filter(|value| matches(value, schema))
        .ok_or_else(|| LlmError::BadReply("The model reply did not have the expected form.".into()))
}

/// Characters of a "cannot" reason that are kept.
const MAX_REASON: usize = 300;

/// What a short reply says (PLAN.md 11.3, step 1). The SQL is untrusted: it still goes to the guard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortReply {
    Sql(String),
    Cannot(String),
}

/// The `sql-block` form: the first fenced block, or the whole reply when it starts with SELECT or WITH; else a
/// `CANNOT:` line. `None` is unreadable. A reply cut at the length limit counts only with a closed block.
pub fn parse_sql_block(content: &str, cut_off: bool) -> Option<ShortReply> {
    let content = content.trim();
    let mut lines = content.lines();
    let fenced = lines.any(|line| line.starts_with("```"));
    let mut block = Vec::new();
    let mut closed = false;
    for line in lines {
        closed = line.starts_with("```");
        if closed {
            break;
        }
        block.push(line);
    }
    let found = if closed {
        block.join("\n")
    } else if cut_off {
        return None;
    } else {
        let first = content.split(|c: char| c.is_whitespace() || c == '(').next().unwrap_or_default();
        let bare = !fenced && (first.eq_ignore_ascii_case("select") || first.eq_ignore_ascii_case("with"));
        if bare { content.to_string() } else { String::new() }
    };
    let found = found.trim();
    let found = found.strip_suffix(';').unwrap_or(found).trim_end();
    if !found.is_empty() && !found.starts_with("CANNOT:") {
        return Some(ShortReply::Sql(found.to_string()));
    }
    content.lines().find_map(|line| line.strip_prefix("CANNOT:")).map(cannot)
}

/// The `json` form: `sql` when not blank, else `cannot` when not blank, else unreadable.
pub fn parse_json_reply(content: &str, schema: &Value) -> Option<ShortReply> {
    let reply = parse_reply(content, schema).ok()?;
    let text = |name: &str| reply[name].as_str().map(str::trim).filter(|text| !text.is_empty());
    text("sql").map(|sql| ShortReply::Sql(sql.to_string())).or_else(|| text("cannot").map(cannot))
}

fn cannot(reason: &str) -> ShortReply {
    ShortReply::Cannot(reason.trim().chars().take(MAX_REASON).collect())
}

// Covers only the keywords our own schemas use; an unknown "type" fails.
fn matches(value: &Value, schema: &Value) -> bool {
    if value.is_null() || schema["enum"].as_array().is_some_and(|allowed| !allowed.contains(value)) {
        return false;
    }
    match schema["type"].as_str() {
        Some("string") => value.is_string(),
        Some("number") => value.is_number(),
        Some("boolean") => value.is_boolean(),
        Some("array") => {
            let items = &schema["items"];
            value.as_array().is_some_and(|all| items.is_null() || all.iter().all(|i| matches(i, items)))
        }
        Some("object") => value.as_object().is_some_and(|object| matches_object(object, schema)),
        _ => false,
    }
}

fn matches_object(object: &Map<String, Value>, schema: &Value) -> bool {
    let required = schema["required"].as_array().into_iter().flatten();
    required.filter_map(Value::as_str).all(|name| object.contains_key(name))
        && object.iter().all(|(name, value)| match schema["properties"].get(name) {
            Some(property) => matches(value, property),
            None => schema["additionalProperties"] != false,
        })
}

/// JSON as `Value`, but a name given twice in one object is an error, not a silent choice of the last one.
#[derive(Clone, Copy)]
struct Strict;

impl<'de> DeserializeSeed<'de> for Strict {
    type Value = Value;

    fn deserialize<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<Value, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Strict {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("JSON")
    }

    fn visit_unit<E>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E>(self, v: bool) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_i64<E>(self, v: i64) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_u64<E>(self, v: u64) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_f64<E>(self, v: f64) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_str<E>(self, v: &str) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut all = Vec::new();
        while let Some(value) = seq.next_element_seed(Strict)? {
            all.push(value);
        }
        Ok(Value::Array(all))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut object = Map::new();
        while let Some(name) = map.next_key::<String>()? {
            let value = map.next_value_seed(Strict)?;
            if object.insert(name, value).is_some() {
                return Err(A::Error::custom("a name is given twice"));
            }
        }
        Ok(Value::Object(object))
    }
}
