//! Declared facts extracted from source. Nothing here is inferred: an analyzer
//! reports what is written, and says when it cannot.

mod declaration;
mod document;
mod file_facts;
mod impl_block;
mod symbol;

pub use declaration::{
    Callable, Declaration, DeclarationDetail, DeclarationError, Field, Parameter, Supertypes,
    TypeFact, Variant,
};
pub use document::{
    Analyzer, CallSite, Coverage, FactDocument, Import, Package, ResolvedCall, SourceSide,
};
pub use file_facts::{FileFacts, FileFactsError, FileFactsParts};
pub use impl_block::{ImplBlock, ImplBlocks, ImplBlocksError};
pub use symbol::{Language, SymbolError, SymbolId, SymbolKind, SymbolName, SymbolParts};
