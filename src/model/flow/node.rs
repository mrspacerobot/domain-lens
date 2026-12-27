use std::fmt::{Display, Formatter};
use std::path::PathBuf;

use super::SystemId;
use crate::model::text::{is_present, validated_text};
use crate::source::{RepoPath, SourceCodeRange, SourceCodeRangeError};

validated_text!(
    /// Unique among the nodes of one flow, not across flows.
    NodeId,
    is_present,
    "a non-blank node ID"
);

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "NodeWire", into = "NodeWire")]
pub struct Node {
    pub id: NodeId,
    pub label: String,
    pub role: Option<NodeRole>,
    /// Absent means ungrouped.
    pub system: Option<SystemId>,
    pub location: NodeLocation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeRole {
    Component,
}

/// Where a component's code is. No source does not by itself mean external.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeLocation {
    Local {
        symbol: String,
        range: SourceCodeRange,
    },
    /// A version-1 link: a file and symbol name without lines.
    SymbolOnly {
        path: RepoPath,
        symbol: String,
    },
    External,
    Unavailable,
}

#[derive(Debug, PartialEq, Eq)]
pub enum NodeError {
    ExternalWithSource,
    HalfARange,
    Source(SourceCodeRangeError),
}

impl Display for NodeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ExternalWithSource => write!(f, "an external node cannot have local source"),
            Self::HalfARange => write!(f, "node source needs both line_start and line_end"),
            Self::Source(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for NodeError {}

impl From<SourceCodeRangeError> for NodeError {
    fn from(error: SourceCodeRangeError) -> Self {
        Self::Source(error)
    }
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct NodeWire {
    id: NodeId,
    label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<NodeRole>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<SystemId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<NodeSourceWire>,
    #[serde(skip_serializing_if = "Option::is_none")]
    external: Option<bool>,
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct NodeSourceWire {
    path: RepoPath,
    symbol: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    line_start: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    line_end: Option<usize>,
}

impl TryFrom<NodeWire> for Node {
    type Error = NodeError;

    fn try_from(wire: NodeWire) -> Result<Self, Self::Error> {
        let location = match (wire.source, wire.external.unwrap_or(false)) {
            (Some(_), true) => return Err(NodeError::ExternalWithSource),
            (Some(source), false) => NodeLocation::try_from(source)?,
            (None, true) => NodeLocation::External,
            (None, false) => NodeLocation::Unavailable,
        };
        Ok(Self {
            id: wire.id,
            label: wire.label,
            role: wire.role,
            system: wire.system,
            location,
        })
    }
}

impl TryFrom<NodeSourceWire> for NodeLocation {
    type Error = NodeError;

    fn try_from(wire: NodeSourceWire) -> Result<Self, Self::Error> {
        let NodeSourceWire { path, symbol, .. } = wire;
        match (wire.line_start, wire.line_end) {
            (Some(start), Some(end)) => {
                let range = SourceCodeRange::new(PathBuf::from(path.as_str()), start, end)?;
                Ok(Self::Local { symbol, range })
            }
            (None, None) => Ok(Self::SymbolOnly { path, symbol }),
            _ => Err(NodeError::HalfARange),
        }
    }
}

impl From<Node> for NodeWire {
    fn from(node: Node) -> Self {
        let external = (node.location == NodeLocation::External).then_some(true);
        Self {
            id: node.id,
            label: node.label,
            role: node.role,
            system: node.system,
            source: node.location.into(),
            external,
        }
    }
}

impl From<NodeLocation> for Option<NodeSourceWire> {
    fn from(location: NodeLocation) -> Self {
        match location {
            NodeLocation::Local { symbol, range } => Some(NodeSourceWire {
                path: range.repo_path(),
                symbol,
                line_start: Some(range.line_start()),
                line_end: Some(range.line_end()),
            }),
            NodeLocation::SymbolOnly { path, symbol } => Some(NodeSourceWire {
                path,
                symbol,
                line_start: None,
                line_end: None,
            }),
            NodeLocation::External | NodeLocation::Unavailable => None,
        }
    }
}
