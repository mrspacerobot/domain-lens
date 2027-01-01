//! DL-38 prototype: an A2UI 1.0 review surface in a terminal.
//!
//! Three stages, each testable without a terminal:
//!
//! 1. [`decode`] turns agent-written bytes into a checked [`decode::Surface`].
//! 2. [`resolve`] applies data bindings and produces what will be shown.
//! 3. [`render`] draws that with Ratatui; [`host`] owns selection and actions.

pub mod decode;
pub mod host;
pub mod problem;
pub mod render;
pub mod resolve;
pub mod safe_text;
mod wrap;
