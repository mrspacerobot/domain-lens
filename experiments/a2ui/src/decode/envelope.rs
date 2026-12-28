//! The message around the surface: version, kind and `createSurface` fields.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::Value;
use serde_json::value::RawValue;

use crate::problem::Problem;
use crate::safe_text::SafeText;

pub const VERSION: &str = "1.0";
pub const MAX_BYTES: usize = 1 << 20;

const OTHER_MESSAGES: [&str; 5] = [
    "updateComponents",
    "updateDataModel",
    "deleteSurface",
    "callRendererFunction",
    "agentFunctionResponse",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Message {
    #[serde(rename = "version")]
    _version: IgnoredAny,
    #[serde(rename = "createSurface")]
    create_surface: CreateSurface,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CreateSurface {
    pub surface_id: String,
    /// Raw, like `components`: a wrong type spoils the layout, not the data.
    pub catalog_id: Option<Box<RawValue>>,
    #[serde(rename = "sendDataModel")]
    _send_data_model: Option<bool>,
    pub components: Option<Box<RawValue>>,
    pub data_model: Option<Box<RawValue>>,
    #[serde(rename = "metadata")]
    _metadata: Option<Value>,
}

pub fn parse(json: &str) -> Result<CreateSurface, Problem> {
    if json.len() > MAX_BYTES {
        let bytes = json.len();
        return Err(Problem::TooLarge {
            bytes,
            limit: MAX_BYTES,
        });
    }
    check_kind(json)?;
    let message: Message = serde_json::from_str(json).map_err(not_a_message)?;
    Ok(message.create_surface)
}

/// Reports a wrong version or message kind before any shape problem.
fn check_kind(json: &str) -> Result<(), Problem> {
    let keys: BTreeMap<String, Box<RawValue>> =
        serde_json::from_str(json).map_err(not_a_message)?;
    check_version(keys.get("version").map(Box::as_ref))?;
    match OTHER_MESSAGES.iter().find(|&&kind| keys.contains_key(kind)) {
        Some(kind) => Err(Problem::UnsupportedMessage(SafeText::name(kind))),
        None => Ok(()),
    }
}

fn check_version(raw: Option<&RawValue>) -> Result<(), Problem> {
    let Some(raw) = raw else {
        return Err(not_a_message("it has no version"));
    };
    match serde_json::from_str::<String>(raw.get()) {
        Ok(version) if version == VERSION => Ok(()),
        _ => Err(Problem::UnsupportedVersion(SafeText::name(raw.get()))),
    }
}

fn not_a_message(why: impl std::fmt::Display) -> Problem {
    Problem::NotAMessage(SafeText::name(&why.to_string()))
}
