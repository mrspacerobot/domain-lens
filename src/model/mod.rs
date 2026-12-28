//! Versioned data exchanged across Domain Lens boundaries.
//!
//! Decoding checks what one value can know about itself. Checks that compare
//! values with each other, with a snapshot or with the filesystem belong to the
//! import validation of DL-22. Wire shapes are described in `docs/contracts/`.

pub mod facts;
pub mod flow;
pub mod review;
pub mod revision;
mod text;
mod version;

pub use text::{InvalidText, NonBlankText};
pub use version::{DecodeError, SchemaVersion, VersionedDocument, decode};
