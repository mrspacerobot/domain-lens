//! DL-03 experiment: one editable view of the current source, with deleted
//! baseline lines shown read-only in between.
//!
//! Three layers, so tests can check each without a terminal:
//! [`projection`] decides which rows exist, [`editor`] changes the source, and
//! [`render`] draws. Only [`projection`] and [`render`] ever see the baseline;
//! the editing model has no way to reach deleted text.

pub mod app;
pub mod buffer;
pub mod cells;
pub mod editor;
pub mod fixture;
pub mod hangup;
mod history;
mod keys;
pub mod projection;
pub mod render;
pub mod terminal;
pub mod text;
pub mod view;
