use std::fmt::{Display, Formatter};

use super::{FlowId, NodeId};
use crate::model::text::{is_present, validated_text};
use crate::source::{RepoPath, SourceCodeRange};

validated_text!(
    /// Unique among the flags of one document.
    FlagId,
    is_present,
    "a non-blank flag ID"
);
validated_text!(
    /// Why the developer should look: what could go wrong or what is unsure.
    Reason,
    is_present,
    "a non-blank flag reason"
);

/// The agent's judgment, kept apart from facts Domain Lens finds itself.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "FlagWire", into = "FlagWire")]
pub struct Flag {
    pub id: FlagId,
    pub level: FlagLevel,
    pub kind: FlagKind,
    pub origin: FlagOrigin,
    pub target: FlagTarget,
    pub source: Option<SourceCodeRange>,
    pub reason: Reason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FlagLevel {
    LookFirst,
    Check,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FlagKind {
    Risk,
    Question,
    Duplication,
    Pattern,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FlagOrigin {
    ImplementingAgent,
    CodeReviewAgent,
}

/// What a flag points at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FlagTarget {
    Node {
        /// Required by import validation when the node ID occurs in several flows.
        flow: Option<FlowId>,
        node: NodeId,
    },
    Path(RepoPath),
    NodeAndPath {
        flow: Option<FlowId>,
        node: NodeId,
        path: RepoPath,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub enum FlagError {
    NoTarget,
    FlowWithoutNode,
}

impl Display for FlagError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoTarget => write!(f, "a flag needs a node or a changed path"),
            Self::FlowWithoutNode => write!(f, "a flag's flow only qualifies a node"),
        }
    }
}

impl std::error::Error for FlagError {}

impl FlagTarget {
    fn from_parts(
        flow: Option<FlowId>,
        node: Option<NodeId>,
        path: Option<RepoPath>,
    ) -> Result<Self, FlagError> {
        match (node, path) {
            (Some(node), Some(path)) => Ok(Self::NodeAndPath { flow, node, path }),
            (Some(node), None) => Ok(Self::Node { flow, node }),
            (None, _) if flow.is_some() => Err(FlagError::FlowWithoutNode),
            (None, Some(path)) => Ok(Self::Path(path)),
            (None, None) => Err(FlagError::NoTarget),
        }
    }

    fn into_parts(self) -> (Option<FlowId>, Option<NodeId>, Option<RepoPath>) {
        match self {
            Self::Node { flow, node } => (flow, Some(node), None),
            Self::Path(path) => (None, None, Some(path)),
            Self::NodeAndPath { flow, node, path } => (flow, Some(node), Some(path)),
        }
    }
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct FlagWire {
    id: FlagId,
    level: FlagLevel,
    kind: FlagKind,
    origin: FlagOrigin,
    #[serde(skip_serializing_if = "Option::is_none")]
    flow: Option<FlowId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    node: Option<NodeId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<RepoPath>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<SourceCodeRange>,
    reason: Reason,
}

impl TryFrom<FlagWire> for Flag {
    type Error = FlagError;

    fn try_from(wire: FlagWire) -> Result<Self, Self::Error> {
        Ok(Self {
            target: FlagTarget::from_parts(wire.flow, wire.node, wire.path)?,
            id: wire.id,
            level: wire.level,
            kind: wire.kind,
            origin: wire.origin,
            source: wire.source,
            reason: wire.reason,
        })
    }
}

impl From<Flag> for FlagWire {
    fn from(flag: Flag) -> Self {
        let (flow, node, path) = flag.target.into_parts();
        Self {
            id: flag.id,
            level: flag.level,
            kind: flag.kind,
            origin: flag.origin,
            flow,
            node,
            path,
            source: flag.source,
            reason: flag.reason,
        }
    }
}
