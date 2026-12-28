use std::fmt::{Display, Formatter};

use super::{ImplBlocks, SymbolId, SymbolKind};
use crate::model::NonBlankText;
use crate::source::SourceCodeRange;

/// A declared type, or why there is none to report.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub enum TypeFact {
    /// Written in the source, including Java `void`.
    Declared {
        text: NonBlankText,
    },
    /// Fixed by the language when nothing is written, such as Rust `()`.
    LanguageImplicit {
        text: NonBlankText,
    },
    Unknown {
        reason: NonBlankText,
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

/// Types named in a declaration header, as written and unresolved.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Supertypes {
    /// A Java class's superclass, Java superinterfaces of an interface, or
    /// Rust supertraits.
    pub extends: Vec<String>,
    /// The interfaces of a Java class, record or enum.
    pub implements: Vec<String>,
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
        supertypes: Supertypes,
        /// Rust variants or Java constants.
        variants: Vec<Variant>,
        /// Fields declared beside the constants of a Java enum.
        fields: Vec<Field>,
    },
    Record {
        type_parameters: Vec<String>,
        supertypes: Supertypes,
        /// The header components, which form the canonical constructor.
        components: Vec<Field>,
        /// Other fields declared in the body.
        fields: Vec<Field>,
    },
    Class {
        type_parameters: Vec<String>,
        supertypes: Supertypes,
        fields: Vec<Field>,
    },
    Trait {
        type_parameters: Vec<String>,
        supertypes: Supertypes,
    },
    Interface {
        type_parameters: Vec<String>,
        supertypes: Supertypes,
        /// Declared constants.
        fields: Vec<Field>,
    },
    /// All `impl` blocks of one type in one file that share this identity.
    Implementation {
        blocks: ImplBlocks,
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

/// One declaration. Its symbol matches its detail's kind and its range's path,
/// and an implementation's range is that of its first block.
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
    PathMismatch,
    NotTheFirstBlock,
}

impl Display for DeclarationError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::KindMismatch => write!(f, "symbol kind does not match the declaration detail"),
            Self::PathMismatch => write!(f, "symbol path differs from the declaration range"),
            Self::NotTheFirstBlock => {
                write!(f, "an implementation's range must be its first block's")
            }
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
        check(&symbol, &range, &detail)?;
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

fn check(
    symbol: &SymbolId,
    range: &SourceCodeRange,
    detail: &DeclarationDetail,
) -> Result<(), DeclarationError> {
    if symbol.kind() != detail.kind() {
        return Err(DeclarationError::KindMismatch);
    }
    if *symbol.path() != range.repo_path() {
        return Err(DeclarationError::PathMismatch);
    }
    match detail {
        DeclarationDetail::Implementation { blocks, .. } if blocks.first().range != *range => {
            Err(DeclarationError::NotTheFirstBlock)
        }
        _ => Ok(()),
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
