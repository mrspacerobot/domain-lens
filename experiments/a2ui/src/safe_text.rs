//! Text the agent supplied, safe to put on a terminal and always marked.
//!
//! Everything from the agent is held as an [`AgentText`]. It cannot send control
//! or escape sequences or reorder what is shown, and it has no `Display` and no
//! way to read it back: [`AgentText::marked`] is the only way to draw it, so a
//! host sentence cannot take it in and a new field cannot be drawn unmarked.

use crate::wrap::{columns, wrap};

/// Longest text block or flag reason that is shown.
const MAX_BLOCK: usize = 4000;
/// Longest ID, component name or path quoted in a message.
const MAX_NAME: usize = 80;
/// Longest one-line reason quoted from a parser.
const MAX_LINE: usize = 400;
/// Longest path shown, counted from its end. A Linux file name is at most 255.
const MAX_PATH: usize = 300;
/// Stands before agent text on every line that holds any. Host text never
/// follows it on a line.
pub const MARK: &str = "┆ ";
const CUT: &str = "… (cut)";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentText(String);

impl AgentText {
    /// A paragraph; line breaks are kept.
    pub fn block(text: &str) -> Self {
        Self(clean(text, MAX_BLOCK))
    }

    /// A short single-line value such as an ID.
    pub fn name(text: &str) -> Self {
        Self(clean(text, MAX_NAME).replace('\n', " "))
    }

    /// A sentence that may quote the agent, held to one line so that it cannot
    /// draw lines of its own.
    pub fn line(text: &str) -> Self {
        Self(clean(text, MAX_LINE).replace('\n', " "))
    }

    /// A path, with what follows it. A long path loses its start, never the
    /// file name or `after`.
    pub fn path(path: &str, after: &str) -> Self {
        let cut = path.chars().count().saturating_sub(MAX_PATH);
        let mark = if cut > 0 { "…" } else { "" };
        let tail: String = path.chars().skip(cut).collect();
        let shown = format!("{mark}{tail}{after}");
        Self(clean(&shown, MAX_BLOCK).replace('\n', " "))
    }

    /// The text as screen lines of `width` columns. The first starts with
    /// `label`, the rest with as much space, and every one then has [`MARK`].
    /// A label of a notice, starting with `!`, keeps the `!` on every line.
    pub fn marked(&self, label: &str, width: usize) -> Vec<String> {
        let indent = columns(label);
        let hang = match label.starts_with('!') {
            true => format!("!{:1$}", "", indent.saturating_sub(1)),
            false => " ".repeat(indent),
        };
        let room = width.saturating_sub(indent + columns(MARK));
        let lines = wrap(&self.0, room).into_iter().enumerate();
        lines
            .map(|(at, line)| match at {
                0 => format!("{label}{MARK}{line}"),
                _ => format!("{hang}{MARK}{line}"),
            })
            .collect()
    }
}

fn clean(text: &str, limit: usize) -> String {
    let mut chars = text.chars().filter(|&c| c != '\r');
    let mut out: String = chars.by_ref().take(limit).map(visible).collect();
    if chars.next().is_some() {
        out.push_str(CUT);
    }
    out
}

/// Replaces what a terminal would act on, visibly so that nothing hides.
fn visible(c: char) -> char {
    match c {
        '\n' => '\n',
        '\t' => ' ',
        c if c.is_control() || is_invisible_format(c) => '\u{fffd}',
        c => c,
    }
}

/// Bidirectional overrides, zero-width characters and other invisible marks.
fn is_invisible_format(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
        | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'
        | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}
