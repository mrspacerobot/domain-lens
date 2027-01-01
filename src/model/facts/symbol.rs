use std::fmt::{Display, Formatter};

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

/// The parts of a symbol, before the signature rule has been checked.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct SymbolParts {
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

/// Identity of a declaration, independent of the lines it occupies. It has a
/// signature exactly when it is a Java method or constructor.
///
/// The construction rules are in `docs/contracts/README.md`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "SymbolParts", into = "SymbolParts")]
pub struct SymbolId(SymbolParts);

#[derive(Debug, PartialEq, Eq)]
pub enum SymbolError {
    SignatureRule,
}

impl Display for SymbolError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SignatureRule => write!(
                f,
                "a symbol signature, in parentheses, is required for Java methods and constructors and for nothing else"
            ),
        }
    }
}

impl std::error::Error for SymbolError {}

impl SymbolId {
    pub fn new(parts: SymbolParts) -> Result<Self, SymbolError> {
        let callable = matches!(parts.kind, SymbolKind::Method | SymbolKind::Constructor);
        let needed = callable && parts.language == Language::Java;
        let valid = match &parts.signature {
            Some(signature) => needed && is_parenthesized(signature),
            None => !needed,
        };
        if !valid {
            return Err(SymbolError::SignatureRule);
        }
        Ok(Self(parts))
    }

    pub fn language(&self) -> Language {
        self.0.language
    }

    pub fn path(&self) -> &RepoPath {
        &self.0.path
    }

    pub fn scope(&self) -> &[String] {
        &self.0.scope
    }

    pub fn kind(&self) -> SymbolKind {
        self.0.kind
    }

    pub fn name(&self) -> &SymbolName {
        &self.0.name
    }

    pub fn signature(&self) -> Option<&str> {
        self.0.signature.as_deref()
    }
}

fn is_parenthesized(signature: &str) -> bool {
    signature.starts_with('(') && signature.ends_with(')')
}

impl TryFrom<SymbolParts> for SymbolId {
    type Error = SymbolError;

    fn try_from(parts: SymbolParts) -> Result<Self, Self::Error> {
        Self::new(parts)
    }
}

impl From<SymbolId> for SymbolParts {
    fn from(symbol: SymbolId) -> Self {
        symbol.0
    }
}
