//! The data model: a version-2 flow document, and never `/facts`.

use std::collections::{BTreeMap, HashSet};

use domain_lens::model::flow::FlowDocument;
use serde::de::IgnoredAny;
use serde_json::value::RawValue;

use crate::problem::Problem;
use crate::safe_text::AgentText;

/// The outer error rejects the surface; the inner one only its data.
pub fn decode(raw: Option<&RawValue>) -> Result<Result<FlowDocument, Problem>, Problem> {
    let Some(raw) = raw else {
        return Ok(Err(Problem::NoData));
    };
    reject_facts(raw.get())?;
    Ok(flow(raw.get()))
}

/// `FlowDocument` already refuses a `facts` key. This says so by name, and
/// rejects the whole surface as SPEC section 6 requires. An object whose keys
/// cannot all be read may hold one, so it is rejected too.
fn reject_facts(json: &str) -> Result<(), Problem> {
    if !json.starts_with('{') {
        return Ok(());
    }
    let keys: BTreeMap<String, IgnoredAny> = serde_json::from_str(json)
        .map_err(|error| Problem::UnreadableData(AgentText::line(&error.to_string())))?;
    match keys.contains_key("facts") {
        true => Err(Problem::WritesFacts),
        false => Ok(()),
    }
}

fn flow(json: &str) -> Result<FlowDocument, Problem> {
    let flow: FlowDocument =
        domain_lens::model::decode(json).map_err(|error| invalid(&error.to_string()))?;
    // Full cross-checks are DL-22's. This one matters here: marking one flag
    // as looked at must not mark another.
    let mut seen = HashSet::new();
    match flow.flags.iter().find(|flag| !seen.insert(&flag.id)) {
        Some(flag) => Err(invalid(&format!(
            "two flags have the ID {}",
            flag.id.as_str()
        ))),
        None => Ok(flow),
    }
}

fn invalid(why: &str) -> Problem {
    Problem::InvalidData(AgentText::line(why))
}
