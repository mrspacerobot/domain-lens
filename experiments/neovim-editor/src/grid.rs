//! Neovim's screen (`ext_linegrid`) as cells, drawn into a Ratatui buffer.

use std::collections::HashMap;

use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use rmpv::Value;

use crate::rpc;

#[derive(Debug, Clone)]
struct Cell {
    text: String,
    highlight: u64,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            text: " ".to_owned(),
            highlight: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Highlight {
    foreground: Option<Color>,
    background: Option<Color>,
    modifiers: Modifier,
    reverse: bool,
}

#[derive(Debug, Default)]
pub struct Grid {
    rows: Vec<Vec<Cell>>,
    highlights: HashMap<u64, Highlight>,
    default: Highlight,
    pub cursor: Position,
    /// Neovim's name for the current mode, such as `insert` or `visual`.
    pub mode: String,
}

impl Grid {
    /// Applies the events of one `redraw` notification. True once the screen is
    /// complete and can be shown.
    pub fn apply(&mut self, events: Vec<Value>) -> bool {
        let mut complete = false;
        for event in events.into_iter().filter_map(rpc::array) {
            let mut event = event.into_iter();
            let Some(name) = event.next() else { continue };
            let name = name.as_str().unwrap_or_default().to_owned();
            complete |= name == "flush";
            for arguments in event.filter_map(rpc::array) {
                self.apply_one(&name, &arguments);
            }
        }
        complete
    }

    fn apply_one(&mut self, name: &str, arguments: &[Value]) {
        let number = |index: usize| arguments.get(index).and_then(Value::as_u64).unwrap_or(0);
        let index = |at: usize| number(at) as usize;
        match name {
            "grid_resize" => self.resize(index(1), index(2)),
            "grid_clear" => self
                .rows
                .iter_mut()
                .for_each(|row| row.fill(Cell::default())),
            "grid_line" => self.line((index(1), index(2)), arguments.get(3)),
            "grid_scroll" => {
                let rows = arguments.get(5).and_then(Value::as_i64).unwrap_or(0);
                self.scroll((index(1), index(2)), (index(3), index(4)), rows as isize);
            }
            "grid_cursor_goto" => self.cursor = Position::new(number(2) as u16, number(1) as u16),
            "hl_attr_define" => self.define(number(0), arguments.get(1)),
            "default_colors_set" => {
                self.default.foreground = color(arguments.first());
                self.default.background = color(arguments.get(1));
            }
            "mode_change" => {
                let mode = arguments.first().and_then(Value::as_str);
                self.mode = mode.unwrap_or_default().to_owned();
            }
            _ => {}
        }
    }

    fn resize(&mut self, width: usize, height: usize) {
        self.rows = vec![vec![Cell::default(); width]; height];
    }

    fn line(&mut self, (row, mut column): (usize, usize), cells: Option<&Value>) {
        let Some(line) = self.rows.get_mut(row) else {
            return;
        };
        let mut highlight = 0;
        for cell in cells.and_then(Value::as_array).into_iter().flatten() {
            let Some(parts) = cell.as_array() else {
                continue;
            };
            let text = parts.first().and_then(Value::as_str).unwrap_or(" ");
            highlight = parts.get(1).and_then(Value::as_u64).unwrap_or(highlight);
            let repeat = parts.get(2).and_then(Value::as_u64).unwrap_or(1);
            for _ in 0..repeat {
                if let Some(target) = line.get_mut(column) {
                    *target = Cell {
                        text: printable(text),
                        highlight,
                    };
                }
                column += 1;
            }
        }
    }

    /// Moves the region up by `by` rows, or down when `by` is negative.
    fn scroll(&mut self, (top, bottom): (usize, usize), (left, right): (usize, usize), by: isize) {
        let bottom = bottom.min(self.rows.len());
        let mut targets: Vec<usize> = (top..bottom).collect();
        if by < 0 {
            targets.reverse();
        }
        for target in targets {
            let source = target as isize + by;
            if source < top as isize || source >= bottom as isize {
                continue;
            }
            let right = right.min(self.rows[target].len());
            let moved = self.rows[source as usize][left..right].to_vec();
            self.rows[target][left..right].clone_from_slice(&moved);
        }
    }

    fn define(&mut self, id: u64, attributes: Option<&Value>) {
        let Some(attributes) = attributes else { return };
        let set = |name| rpc::field(attributes, name).and_then(Value::as_bool) == Some(true);
        let mut modifiers = Modifier::empty();
        for (name, modifier) in [
            ("bold", Modifier::BOLD),
            ("italic", Modifier::ITALIC),
            ("underline", Modifier::UNDERLINED),
            ("undercurl", Modifier::UNDERLINED),
            ("strikethrough", Modifier::CROSSED_OUT),
        ] {
            if set(name) {
                modifiers |= modifier;
            }
        }
        let highlight = Highlight {
            foreground: color(rpc::field(attributes, "foreground")),
            background: color(rpc::field(attributes, "background")),
            modifiers,
            reverse: set("reverse"),
        };
        self.highlights.insert(id, highlight);
    }

    fn style(&self, id: u64) -> Style {
        let highlight = self.highlights.get(&id).copied().unwrap_or_default();
        let foreground = highlight.foreground.or(self.default.foreground);
        let background = highlight.background.or(self.default.background);
        let mut style = Style::new().add_modifier(highlight.modifiers);
        style.fg = foreground;
        style.bg = background;
        if highlight.reverse {
            style = style.add_modifier(Modifier::REVERSED);
        }
        style
    }

    pub fn render(&self, area: Rect, buffer: &mut Buffer) {
        for (y, row) in (area.top()..area.bottom()).zip(&self.rows) {
            for (x, cell) in (area.left()..area.right()).zip(row) {
                if let Some(target) = buffer.cell_mut((x, y)) {
                    target.set_symbol(&cell.text);
                    target.set_style(self.style(cell.highlight));
                }
            }
        }
    }

    /// The text of each row, for tests and captures.
    pub fn text(&self) -> Vec<String> {
        let line = |row: &Vec<Cell>| row.iter().map(|cell| cell.text.as_str()).collect();
        self.rows.iter().map(line).collect()
    }
}

fn color(value: Option<&Value>) -> Option<Color> {
    let rgb = value.and_then(Value::as_u64)?;
    Some(Color::Rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8))
}

/// File content reaches these cells, so nothing in them may drive the terminal.
fn printable(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { '\u{fffd}' } else { c })
        .collect()
}
