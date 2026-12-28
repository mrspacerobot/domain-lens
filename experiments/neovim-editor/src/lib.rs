//! DL-03 experiment: Neovim as the code editor beside the flow.

pub mod app;
pub mod document;
pub mod fixture;
pub mod flow;
pub mod grid;
pub mod hangup;
pub mod input;
pub mod neovim;
pub mod process;
pub mod render;
pub mod rpc;
mod session;
pub mod source;
pub mod terminal;
pub mod theme;

pub use session::{Flag, check_version};
