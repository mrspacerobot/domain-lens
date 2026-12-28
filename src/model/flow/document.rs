use super::{Edge, Flag, Node};
use crate::model::review::ContextId;
use crate::model::text::{is_present, null_as_empty, validated_text};
use crate::model::{SchemaVersion, VersionedDocument};

validated_text!(
    /// Unique among the flows of one document.
    FlowId,
    is_present,
    "a non-blank flow ID"
);
validated_text!(
    /// Names one system across the whole document: flows that share an ID mean
    /// the same system and give it the same label and kind. An ID does not
    /// repeat within one flow. Import validation checks both rules.
    SystemId,
    is_present,
    "a non-blank system ID"
);

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct FlowDocument {
    pub schema_version: SchemaVersion<FlowDocument>,
    /// The context the agent was given. Not proof that it matches the open review.
    pub generation_context: ContextId,
    pub flags: Vec<Flag>,
    pub flows: Vec<Flow>,
}

impl VersionedDocument for FlowDocument {
    const FAMILY: &'static str = "flow document";
    const VERSION: u32 = 2;
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Flow {
    pub id: FlowId,
    pub label: String,
    #[serde(default, deserialize_with = "null_as_empty")]
    pub systems: Vec<System>,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

/// A named group of components.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct System {
    pub id: SystemId,
    pub label: String,
    pub kind: SystemKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemKind {
    Internal,
    External,
}
