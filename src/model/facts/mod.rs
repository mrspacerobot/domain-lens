//! Declared facts extracted from source. Nothing here is inferred: an analyzer
//! reports what is written, and says when it cannot.

mod declaration;
mod document;
mod symbol;

pub use declaration::{
    Callable, Declaration, DeclarationDetail, DeclarationError, Field, Parameter, Supertypes,
    TypeFact, Variant,
};
pub use document::{
    Analyzer, CallSite, Coverage, FactDocument, FileFacts, Import, Package, ResolvedCall,
    SourceSide,
};
pub use symbol::{Language, SymbolId, SymbolKind, SymbolName};
