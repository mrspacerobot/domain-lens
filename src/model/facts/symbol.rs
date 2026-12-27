use crate::model::text::{is_present, validated_text};
use crate::source::RepoPath;

validated_text!(SymbolName, is_present, "a non-blank symbol name");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    Rust,
    Java,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    Function,
    Method,
    Constructor,
    Struct,
    Enum,
    Record,
    Class,
    Trait,
    Interface,
    Implementation,
}

/// Identity of a declaration, independent of the lines it occupies.
///
/// The construction rules are in `docs/contracts/README.md`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct SymbolId {
    pub language: Language,
    pub path: RepoPath,
    /// Enclosing declarations, outermost first, such as `<Gauge as Measure>`.
    pub scope: Vec<String>,
    pub kind: SymbolKind,
    pub name: SymbolName,
    /// Declared parameter types of a Java method or constructor, such as
    /// `(String,int)`. `None` for everything else, whatever its siblings are.
    pub signature: Option<String>,
}

impl SymbolId {
    pub(super) fn needs_signature(&self) -> bool {
        let callable = matches!(self.kind, SymbolKind::Method | SymbolKind::Constructor);
        self.language == Language::Java && callable
    }
}
