//! Source projection for the embedded Neovim editor.

/// Load after the editor host initializes `DomainLens` and before attaching
/// annotations. Neovim owns editing, coordinates, and virtual line scrolling.
pub const NEOVIM_PROJECTION: &str = include_str!("projection.lua");
