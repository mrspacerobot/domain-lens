//! Bindings applied: exactly what will be shown, with no terminal involved.

use domain_lens::model::flow::{
    Flag, FlagId, FlagKind, FlagLevel, FlagOrigin, FlagTarget, FlowDocument,
};
use serde_json::Value;

use crate::decode::{Item, Surface, TextSource};
use crate::problem::Problem;
use crate::safe_text::SafeText;

#[derive(Debug)]
pub struct View {
    pub blocks: Vec<Block>,
    pub flags: Flags,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Block {
    Text(SafeText),
    Notice(Problem),
    /// Where the flag list goes. There is exactly one, whatever the layout says.
    Flags {
        added_by_host: bool,
    },
}

#[derive(Debug)]
pub enum Flags {
    /// Look first before check.
    Listed(Vec<FlagRow>),
    /// Nothing is known. This is not the same as no flags.
    Unavailable,
}

#[derive(Debug)]
pub struct FlagRow {
    pub id: FlagId,
    pub level: FlagLevel,
    pub kind: FlagKind,
    pub origin: FlagOrigin,
    pub target: SafeText,
    pub source: Option<SafeText>,
    pub reason: SafeText,
}

/// The view of a rejected surface: the reason, and nothing from the surface.
pub fn rejected(problem: Problem) -> View {
    View {
        blocks: vec![Block::Notice(problem)],
        flags: Flags::Unavailable,
    }
}

pub fn resolve(surface: &Surface) -> View {
    let data = surface.data.as_ref();
    let tree = data.ok().and_then(|flow| serde_json::to_value(flow).ok());
    let mut blocks: Vec<Block> = data.err().cloned().map(Block::Notice).into_iter().collect();
    for item in &surface.items {
        blocks.push(block(item, tree.as_ref(), &blocks));
    }
    let flags = data.map_or(Flags::Unavailable, listed);
    keep_flags_visible(&mut blocks, &flags);
    View { blocks, flags }
}

/// A layout that leaves the flags out does not hide them: they go first.
fn keep_flags_visible(blocks: &mut Vec<Block>, flags: &Flags) {
    let shown = blocks.iter().any(is_flags);
    if !shown && matches!(flags, Flags::Listed(_)) {
        blocks.insert(
            0,
            Block::Flags {
                added_by_host: true,
            },
        );
    }
}

fn is_flags(block: &Block) -> bool {
    matches!(block, Block::Flags { .. })
}

fn block(item: &Item, data: Option<&Value>, earlier: &[Block]) -> Block {
    match item {
        Item::Problem(problem) => Block::Notice(problem.clone()),
        Item::Flags { id } if earlier.iter().any(is_flags) => {
            Block::Notice(Problem::FlagsShownTwice { id: id.clone() })
        }
        Item::Flags { .. } => Block::Flags {
            added_by_host: false,
        },
        Item::Text { id, source } => match text(id, source, data) {
            Ok(text) => Block::Text(text),
            Err(problem) => Block::Notice(problem),
        },
    }
}

fn text(id: &SafeText, source: &TextSource, data: Option<&Value>) -> Result<SafeText, Problem> {
    match source {
        TextSource::Literal(text) => Ok(SafeText::block(text)),
        TextSource::Path(path) => bound(id, path, data),
    }
}

/// Scalars become text, as the protocol's `DynamicString` rules say. Lists and
/// objects are refused here although the protocol would print them as JSON.
fn bound(id: &SafeText, path: &str, data: Option<&Value>) -> Result<SafeText, Problem> {
    let (id, shown) = (id.clone(), SafeText::name(path));
    if !path.starts_with('/') {
        return Err(Problem::RelativePath { id, path: shown });
    }
    match data.and_then(|data| data.pointer(path)) {
        None | Some(Value::Null) => Err(Problem::BindingMissing { id, path: shown }),
        Some(Value::String(text)) => Ok(SafeText::block(text)),
        Some(Value::Bool(value)) => Ok(SafeText::name(&value.to_string())),
        Some(Value::Number(value)) => Ok(SafeText::name(&value.to_string())),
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
        SafeText::name(&format!("{}:{start}-{end}", range.repo_path().as_str()))
    });
    FlagRow {
        id: flag.id.clone(),
        level: flag.level,
        kind: flag.kind,
        origin: flag.origin,
        target: target(&flag.target),
        source,
        reason: SafeText::block(flag.reason.as_str()),
    }
}

fn target(target: &FlagTarget) -> SafeText {
    SafeText::name(&match target {
        FlagTarget::Node { node, .. } => format!("component {}", node.as_str()),
        FlagTarget::Path(path) => format!("file {}", path.as_str()),
        FlagTarget::NodeAndPath { node, path, .. } => {
            format!("component {} in {}", node.as_str(), path.as_str())
        }
    })
}
