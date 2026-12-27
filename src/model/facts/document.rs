use super::{Declaration, Language, SymbolId};
use crate::model::review::{InventoryPath, SnapshotRef};
use crate::model::{SchemaVersion, VersionedDocument};
use crate::source::SourceCodeRange;

/// Facts for one side of one snapshot. Written by the analyzer only.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct FactDocument {
    pub schema_version: SchemaVersion<FactDocument>,
    pub snapshot: SnapshotRef,
    pub side: SourceSide,
    pub analyzer: Analyzer,
    pub files: Vec<FileFacts>,
}

impl VersionedDocument for FactDocument {
    const FAMILY: &'static str = "source fact document";
    const VERSION: u32 = 1;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceSide {
    Baseline,
    Current,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Analyzer {
    pub name: String,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct FileFacts {
    pub path: InventoryPath,
    pub coverage: Coverage,
    /// Absent for a language the analyzer does not support.
    pub language: Option<Language>,
    /// The Java package declaration. `None` for the unnamed package and for Rust.
    pub package: Option<Package>,
    pub declarations: Vec<Declaration>,
    pub imports: Vec<Import>,
    pub call_sites: Vec<CallSite>,
}

/// How far analysis of one path got. This is separate from whether a flow shows it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum Coverage {
    Analyzed {},
    Partial { reason: String },
    Unsupported { reason: String },
    Failed { reason: String },
    Skipped { reason: String },
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    /// The package name as written, without the keyword and semicolon.
    pub name: String,
    pub range: SourceCodeRange,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Import {
    /// The imported path as written, without the keyword and semicolon.
    pub path: String,
    pub range: SourceCodeRange,
}

/// A call as written. Candidates are name matches, not proof of a target.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct CallSite {
    pub range: SourceCodeRange,
    /// The enclosing declaration, when the call is inside one.
    pub caller: Option<SymbolId>,
    /// The called expression as written, without arguments.
    pub callee: String,
    pub candidates: Vec<SymbolId>,
    pub resolved: Option<ResolvedCall>,
}

/// A target established by something stronger than parsing.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResolvedCall {
    pub target: SymbolId,
    pub resolved_by: String,
}
