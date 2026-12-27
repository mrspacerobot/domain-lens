use std::fmt::{Display, Formatter};

use super::{SymbolId, SymbolKind};
use crate::source::SourceCodeRange;

/// A declared type, or why there is none to report.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum TypeFact {
    /// Written in the source, including Java `void`.
    Declared {
        text: String,
    },
    /// Fixed by the language when nothing is written, such as Rust `()`.
    LanguageImplicit {
        text: String,
    },
    Unknown {
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    /// The declared name or pattern, without the type.
    pub name: String,
    pub declared_type: TypeFact,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    /// Tuple fields are named by position, starting at `"0"`.
    pub name: String,
    pub declared_type: TypeFact,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    pub name: String,
    pub fields: Vec<Field>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Callable {
    /// Each generic parameter and `where` predicate as written.
    pub type_parameters: Vec<String>,
    /// Excludes a Rust `self` receiver.
    pub parameters: Vec<Parameter>,
    pub return_type: TypeFact,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DeclarationDetail {
    Function {
        callable: Callable,
    },
    Method {
        /// The Rust receiver as written, such as `&mut self`.
        receiver: Option<String>,
        callable: Callable,
    },
    Constructor {
        type_parameters: Vec<String>,
        parameters: Vec<Parameter>,
    },
    Struct {
        type_parameters: Vec<String>,
        fields: Vec<Field>,
    },
    Enum {
        type_parameters: Vec<String>,
        variants: Vec<Variant>,
    },
    Record {
        type_parameters: Vec<String>,
        fields: Vec<Field>,
    },
    Class {
        type_parameters: Vec<String>,
        fields: Vec<Field>,
    },
    Trait {
        type_parameters: Vec<String>,
    },
    Interface {
        type_parameters: Vec<String>,
    },
    Implementation {
        type_parameters: Vec<String>,
        trait_name: Option<String>,
    },
}

impl DeclarationDetail {
    pub fn kind(&self) -> SymbolKind {
        match self {
            Self::Function { .. } => SymbolKind::Function,
            Self::Method { .. } => SymbolKind::Method,
            Self::Constructor { .. } => SymbolKind::Constructor,
            Self::Struct { .. } => SymbolKind::Struct,
            Self::Enum { .. } => SymbolKind::Enum,
            Self::Record { .. } => SymbolKind::Record,
            Self::Class { .. } => SymbolKind::Class,
            Self::Trait { .. } => SymbolKind::Trait,
            Self::Interface { .. } => SymbolKind::Interface,
            Self::Implementation { .. } => SymbolKind::Implementation,
        }
    }
}

/// One declaration. Its symbol kind always matches its detail.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(try_from = "DeclarationWire", into = "DeclarationWire")]
pub struct Declaration {
    symbol: SymbolId,
    range: SourceCodeRange,
    detail: DeclarationDetail,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DeclarationError {
    KindMismatch,
}

impl Display for DeclarationError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::KindMismatch => write!(f, "symbol kind does not match the declaration detail"),
        }
    }
}

impl std::error::Error for DeclarationError {}

impl Declaration {
    pub fn new(
        symbol: SymbolId,
        range: SourceCodeRange,
        detail: DeclarationDetail,
    ) -> Result<Self, DeclarationError> {
        if symbol.kind != detail.kind() {
            return Err(DeclarationError::KindMismatch);
        }
        Ok(Self {
            symbol,
            range,
            detail,
        })
    }

    pub fn symbol(&self) -> &SymbolId {
        &self.symbol
    }

    pub fn range(&self) -> &SourceCodeRange {
        &self.range
    }

    pub fn detail(&self) -> &DeclarationDetail {
        &self.detail
    }
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct DeclarationWire {
    symbol: SymbolId,
    range: SourceCodeRange,
    detail: DeclarationDetail,
}

impl TryFrom<DeclarationWire> for Declaration {
    type Error = DeclarationError;

    fn try_from(wire: DeclarationWire) -> Result<Self, Self::Error> {
        Self::new(wire.symbol, wire.range, wire.detail)
    }
}

impl From<Declaration> for DeclarationWire {
    fn from(declaration: Declaration) -> Self {
        Self {
            symbol: declaration.symbol,
            range: declaration.range,
            detail: declaration.detail,
        }
    }
}
