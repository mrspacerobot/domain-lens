//! Forest Night, as in prototypes/tui-color-options.html. The added and removed
//! backgrounds follow the mockups. Neovim gets the same colours.

use ratatui::style::{Color, Modifier, Style};

pub const BACKGROUND: u32 = 0x202a25;
pub const TEXT: u32 = 0xe6eae4;
pub const MUTED: u32 = 0x92a59a;
pub const MINT: u32 = 0x8ac69e;
pub const ORANGE: u32 = 0xe1b97b;
pub const BORDER: u32 = 0x526b5a;
pub const ADDED: u32 = 0x2f5040;
pub const REMOVED: u32 = 0x46332b;
pub const SELECTED: u32 = 0x5a6f94;

fn color(rgb: u32) -> Color {
    Color::from_u32(rgb)
}

pub fn base() -> Style {
    Style::new().fg(color(TEXT)).bg(color(BACKGROUND))
}

pub fn muted() -> Style {
    Style::new().fg(color(MUTED))
}

pub fn accent() -> Style {
    Style::new().fg(color(MINT)).add_modifier(Modifier::BOLD)
}

pub fn request() -> Style {
    Style::new().fg(color(ORANGE))
}

pub fn response() -> Style {
    Style::new().fg(color(MINT))
}

pub fn border() -> Style {
    Style::new().fg(color(BORDER))
}
