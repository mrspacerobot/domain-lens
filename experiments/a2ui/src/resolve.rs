//! Bindings applied: exactly what will be shown, with no terminal involved.

use domain_lens::model::flow::{
    Flag, FlagId, FlagKind, FlagLevel, FlagOrigin, FlagTarget, FlowDocument, FlowId, NodeId,
};
use domain_lens::source::RepoPath;
use serde_json::Value;

use crate::decode::{Item, Surface, TextSource};
use crate::problem::Problem;
use crate::safe_text::AgentText;

#[derive(Debug)]
pub struct View {
    pub blocks: Vec<Block>,
    pub flags: Flags,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Block {
    Text(AgentText),
    Notice(Problem),
    /// The flag list. The host puts it first, above anything the agent
    /// composed, so there is exactly one.
    Flags,
    /// Where the layout asked for flags: a pointer to the list above.
    FlagsAbove,
}

#[derive(Debug)]
pub enum Flags {
    /// Look first before check.
    Listed(Vec<FlagRow>),
    /// Nothing is known. This is not the same as no flags.
    Unavailable,
}

/// A flag's identity, for the host's own state. It is never drawn.
#[derive(Debug)]
pub struct FlagKey(pub FlagId);

/// Every word of the agent's in a row is an [`AgentText`], each bounded on its
/// own so that a long one cannot push another out.
#[derive(Debug)]
pub struct FlagRow {
    pub id: FlagKey,
    pub level: FlagLevel,
    pub kind: FlagKind,
    pub origin: FlagOrigin,
    pub node: Option<AgentText>,
    pub flow: Option<AgentText>,
    pub file: Option<AgentText>,
    pub source: Option<AgentText>,
    pub reason: AgentText,
}

/// The view of a rejected surface: the reason, and nothing from the surface.
pub fn rejected(problem: Problem) -> View {
    View {
        blocks: vec![Block::Flags, Block::Notice(problem)],
        flags: Flags::Unavailable,
    }
}

pub fn resolve(surface: &Surface) -> View {
    let data = surface.data.as_ref();
    let tree = data.ok().and_then(|flow| serde_json::to_value(flow).ok());
    let mut blocks = vec![Block::Flags];
    blocks.extend(data.err().cloned().map(Block::Notice));
    let layout = surface.items.iter();
    blocks.extend(layout.map(|item| block(item, tree.as_ref())));
    let flags = data.map_or(Flags::Unavailable, listed);
    View { blocks, flags }
}

fn block(item: &Item, data: Option<&Value>) -> Block {
    match item {
        Item::Problem(problem) => Block::Notice(problem.clone()),
        Item::Flags { .. } => Block::FlagsAbove,
        Item::Text { id, source } => match text(id, source, data) {
            Ok(text) => Block::Text(text),
            Err(problem) => Block::Notice(problem),
        },
    }
}

fn text(id: &AgentText, source: &TextSource, data: Option<&Value>) -> Result<AgentText, Problem> {
    match source {
        TextSource::Literal(text) => Ok(AgentText::block(text)),
        TextSource::Path(path) => bound(id, path, data),
    }
}

/// Scalars become text, as the protocol's `DynamicString` rules say. Lists and
/// objects are refused here although the protocol would print them as JSON.
fn bound(id: &AgentText, path: &str, data: Option<&Value>) -> Result<AgentText, Problem> {
    let (id, shown) = (id.clone(), AgentText::name(path));
    if !path.starts_with('/') {
        return Err(Problem::RelativePath { id, path: shown });
    }
    match data.and_then(|data| data.pointer(path)) {
        None | Some(Value::Null) => Err(Problem::BindingMissing { id, path: shown }),
        Some(Value::String(text)) => Ok(AgentText::block(text)),
        Some(Value::Bool(value)) => Ok(AgentText::name(&value.to_string())),
        Some(Value::Number(value)) => Ok(AgentText::name(&value.to_string())),
        Some(_) => Err(Problem::BindingWrongType { id, path: shown }),
    }
}

fn listed(flow: &FlowDocument) -> Flags {
    let mut rows: Vec<FlagRow> = flow.flags.iter().map(row).collect();
    rows.sort_by_key(|row| row.level != FlagLevel::LookFirst);
    Flags::Listed(rows)
}

fn row(flag: &Flag) -> FlagRow {
    let source = flag.source.as_ref().map(|range| {
        let (start, end) = (range.line_start(), range.line_end());
        AgentText::path(range.repo_path().as_str(), &format!(":{start}-{end}"))
    });
    let (flow, node, file) = target(&flag.target);
    FlagRow {
        id: FlagKey(flag.id.clone()),
        level: flag.level,
        kind: flag.kind,
        origin: flag.origin,
        node: node.map(|node| AgentText::name(node.as_str())),
        flow: flow.map(|flow| AgentText::name(flow.as_str())),
        file: file.map(|file| AgentText::path(file.as_str(), "")),
        source,
        reason: AgentText::block(flag.reason.as_str()),
    }
}

/// The flow, node and file a flag points at. The flow tells apart one node ID
/// that occurs in several flows.
fn target(target: &FlagTarget) -> (Option<&FlowId>, Option<&NodeId>, Option<&RepoPath>) {
    match target {
        FlagTarget::Node { flow, node } => (flow.as_ref(), Some(node), None),
        FlagTarget::Path(path) => (None, None, Some(path)),
        FlagTarget::NodeAndPath { flow, node, path } => (flow.as_ref(), Some(node), Some(path)),
    }
}
