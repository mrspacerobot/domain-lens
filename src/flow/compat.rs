//! Reads the version-1 demonstration format without adding claims to it.

use serde::Deserialize;

use crate::model::flow::{Edge, EdgeKind, Flow, FlowId, Node, NodeId, NodeLocation, Support};
use crate::model::revision::Freshness;
use crate::model::{DecodeError, SchemaVersion, VersionedDocument, decode};
use crate::source::RepoPath;

const LEGACY_FLOW_ID: &str = "legacy-v1";

/// A version-1 flow. It has no generation context, so it can never be accepted
/// or called current; it is only a demonstration to display.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LegacyFlow {
    pub flow: Flow,
    pub freshness: Freshness,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct V1Document {
    #[serde(rename = "schema_version")]
    _schema_version: SchemaVersion<V1Document>,
    description: String,
    nodes: Vec<V1Node>,
    edges: Vec<V1Edge>,
}

impl VersionedDocument for V1Document {
    const FAMILY: &'static str = "legacy flow";
    const VERSION: u32 = 1;
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct V1Node {
    id: NodeId,
    label: String,
    source: Option<V1Source>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct V1Source {
    path: RepoPath,
    symbol: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct V1Edge {
    from: NodeId,
    to: NodeId,
    data: String,
    kind: EdgeKind,
}

/// Converts version-1 JSON. The description becomes the flow's label.
pub fn adapt_v1(json: &str) -> Result<LegacyFlow, DecodeError> {
    let document: V1Document = decode(json)?;
    let flow = Flow {
        id: FlowId::new(LEGACY_FLOW_ID).expect("the constant ID is not blank"),
        label: document.description,
        systems: Vec::new(),
        nodes: document.nodes.into_iter().map(Node::from).collect(),
        edges: document.edges.into_iter().map(Edge::from).collect(),
    };
    Ok(LegacyFlow {
        flow,
        freshness: Freshness::Unknown,
    })
}

impl From<V1Node> for Node {
    fn from(node: V1Node) -> Self {
        let location = match node.source {
            Some(V1Source { path, symbol }) => NodeLocation::SymbolOnly { path, symbol },
            None => NodeLocation::Unavailable,
        };
        Self {
            id: node.id,
            label: node.label,
            role: None,
            system: None,
            location,
        }
    }
}

impl From<V1Edge> for Edge {
    fn from(edge: V1Edge) -> Self {
        Self {
            from: edge.from,
            to: edge.to,
            kind: edge.kind,
            interface: None,
            inputs: None,
            output: None,
            support: Support::Unknown(Vec::new()),
            data: Some(edge.data),
        }
    }
}
