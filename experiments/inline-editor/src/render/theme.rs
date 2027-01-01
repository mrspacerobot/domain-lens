//! Forest Night, as in prototypes/tui-color-options.html. The added and
//! removed backgrounds follow the mockups.

use ratatui::style::{Color, Modifier, Style};

const BACKGROUND: Color = Color::Rgb(0x20, 0x2a, 0x25);
const TEXT: Color = Color::Rgb(0xe6, 0xea, 0xe4);
const MUTED: Color = Color::Rgb(0x92, 0xa5, 0x9a);
const MINT: Color = Color::Rgb(0x8a, 0xc6, 0x9e);
const ORANGE: Color = Color::Rgb(0xe1, 0xb9, 0x7b);
const BORDER: Color = Color::Rgb(0x52, 0x6b, 0x5a);
pub const ADDED: Color = Color::Rgb(0x2f, 0x50, 0x40);
pub const REMOVED: Color = Color::Rgb(0x46, 0x33, 0x2b);
pub const SELECTED: Color = Color::Rgb(0x5a, 0x6f, 0x94);

pub fn base() -> Style {
    Style::new().fg(TEXT).bg(BACKGROUND)
}

pub fn muted() -> Style {
    Style::new().fg(MUTED)
}

pub fn accent() -> Style {
    Style::new().fg(MINT).add_modifier(Modifier::BOLD)
}

pub fn request() -> Style {
    Style::new().fg(ORANGE)
}

pub fn response() -> Style {
    Style::new().fg(MINT)
}

pub fn border() -> Style {
    Style::new().fg(BORDER)
}
