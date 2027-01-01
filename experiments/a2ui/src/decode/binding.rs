//! The two forms a text property may take, and the reserved `@` keys.

use serde_json::{Map, Value};

use crate::problem::Problem;
use crate::safe_text::AgentText;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextSource {
    Literal(String),
    Path(String),
}

pub fn text_source(id: &AgentText, value: &Value) -> Result<TextSource, Problem> {
    match value {
        Value::String(text) => Ok(TextSource::Literal(text.clone())),
        Value::Object(object) => path(id, object).map(TextSource::Path),
        _ => Err(wrong(id)),
    }
}

/// Reads `{"@path": "..."}` and names why anything else is not one.
pub fn path(id: &AgentText, object: &Map<String, Value>) -> Result<String, Problem> {
    let id_ = || id.clone();
    if object.contains_key("@call") {
        return Err(Problem::FunctionsUnsupported { id: id_() });
    }
    if let Some(key) = object
        .keys()
        .find(|key| is_reserved(key) && *key != "@path")
    {
        let key = AgentText::name(key);
        return Err(Problem::ReservedKey { id: id_(), key });
    }
    match (object.len(), object.get("@path")) {
        (1, Some(Value::String(path))) if escapes_are_valid(path) => Ok(path.clone()),
        _ if object.contains_key("path") => Err(Problem::OldBinding { id: id_() }),
        _ => Err(wrong(id)),
    }
}

/// RFC 6901 allows `~` only as `~0` or `~1`.
fn escapes_are_valid(path: &str) -> bool {
    let mut after = path.split('~').skip(1);
    after.all(|rest| rest.starts_with(['0', '1']))
}

/// A single leading `@` belongs to the protocol; `@@` escapes a literal one.
pub fn is_reserved(key: &str) -> bool {
    key.starts_with('@') && !key.starts_with("@@")
}

fn wrong(id: &AgentText) -> Problem {
    Problem::WrongProperty {
        id: id.clone(),
        name: "text",
        expected: "text or an @path binding with a valid JSON Pointer",
    }
}
