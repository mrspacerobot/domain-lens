use std::fmt::{Display, Formatter};

use super::NodeId;
use crate::model::text::null_as_empty;
use crate::model::{InvalidText, NonBlankText};
use crate::source::SourceCodeRange;

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "EdgeWire", into = "EdgeWire")]
pub struct Edge {
    pub from: NodeId,
    pub to: NodeId,
    pub kind: EdgeKind,
    pub interface: Option<String>,
    /// `None` means the inputs are unknown; an empty list means there are none.
    pub inputs: Option<Vec<TypedInput>>,
    pub output: Option<Output>,
    pub support: Support,
    /// Free text carried over from version 1. It is never read as a type.
    pub data: Option<String>,
}

/// Direction is always `from` to `to`; the kind says what travels that way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    Request,
    Call,
    Return,
}

/// A type as the agent states it. The string `unknown` means unavailable.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "String", into = "String")]
pub enum TypeText {
    Stated(NonBlankText),
    Unknown,
}

const UNKNOWN_TYPE: &str = "unknown";

impl TryFrom<String> for TypeText {
    type Error = InvalidText;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        if text == UNKNOWN_TYPE {
            return Ok(Self::Unknown);
        }
        NonBlankText::new(text).map(Self::Stated)
    }
}

impl From<TypeText> for String {
    fn from(text: TypeText) -> Self {
        match text {
            TypeText::Stated(text) => text.into(),
            TypeText::Unknown => UNKNOWN_TYPE.to_owned(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypedInput {
    pub name: String,
    #[serde(rename = "type")]
    pub type_text: TypeText,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Output {
    #[serde(rename = "type")]
    pub type_text: TypeText,
}

/// At least one source range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub first: SourceCodeRange,
    pub more: Vec<SourceCodeRange>,
}

/// An edge's confidence together with its evidence, so that an evidenced claim
/// without evidence cannot exist. It remains the agent's claim, not proof.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Support {
    Evidenced(Evidence),
    Inferred(Vec<SourceCodeRange>),
    Unknown(Vec<SourceCodeRange>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    Evidenced,
    Inferred,
    Unknown,
}

impl Support {
    pub fn new(confidence: Confidence, ranges: Vec<SourceCodeRange>) -> Result<Self, EdgeError> {
        match confidence {
            Confidence::Inferred => Ok(Self::Inferred(ranges)),
            Confidence::Unknown => Ok(Self::Unknown(ranges)),
            Confidence::Evidenced => {
                let mut ranges = ranges.into_iter();
                let first = ranges.next().ok_or(EdgeError::EvidencedWithoutEvidence)?;
                let more = ranges.collect();
                Ok(Self::Evidenced(Evidence { first, more }))
            }
        }
    }

    pub fn confidence(&self) -> Confidence {
        match self {
            Self::Evidenced(_) => Confidence::Evidenced,
            Self::Inferred(_) => Confidence::Inferred,
            Self::Unknown(_) => Confidence::Unknown,
        }
    }

    pub fn evidence(&self) -> Vec<&SourceCodeRange> {
        match self {
            Self::Evidenced(evidence) => std::iter::once(&evidence.first)
                .chain(&evidence.more)
                .collect(),
            Self::Inferred(ranges) | Self::Unknown(ranges) => ranges.iter().collect(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum EdgeError {
    EvidencedWithoutEvidence,
}

impl Display for EdgeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EvidencedWithoutEvidence => {
                write!(f, "an evidenced edge needs at least one evidence range")
            }
        }
    }
}

impl std::error::Error for EdgeError {}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct EdgeWire {
    from: NodeId,
    to: NodeId,
    kind: EdgeKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    interface: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    inputs: Option<Vec<TypedInput>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    output: Option<Output>,
    confidence: Confidence,
    #[serde(default, deserialize_with = "null_as_empty")]
    evidence: Vec<SourceCodeRange>,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<String>,
}

impl TryFrom<EdgeWire> for Edge {
    type Error = EdgeError;

    fn try_from(wire: EdgeWire) -> Result<Self, Self::Error> {
        Ok(Self {
            support: Support::new(wire.confidence, wire.evidence)?,
            from: wire.from,
            to: wire.to,
            kind: wire.kind,
            interface: wire.interface,
            inputs: wire.inputs,
            output: wire.output,
            data: wire.data,
        })
    }
}

impl From<Edge> for EdgeWire {
    fn from(edge: Edge) -> Self {
        Self {
            confidence: edge.support.confidence(),
            evidence: edge.support.evidence().into_iter().cloned().collect(),
            from: edge.from,
            to: edge.to,
            kind: edge.kind,
            interface: edge.interface,
            inputs: edge.inputs,
            output: edge.output,
            data: edge.data,
        }
    }
}
