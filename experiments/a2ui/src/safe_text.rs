//! Text that is safe to put on a terminal.
//!
//! Everything from the agent reaches the screen through [`SafeText`], so a
//! surface cannot send control or escape sequences or reorder what is shown.

use std::fmt::{Display, Formatter};

/// Longest text block or flag reason that is shown.
const MAX_BLOCK: usize = 4000;
/// Longest ID, component name or path quoted in a message.
const MAX_NAME: usize = 80;
/// Longest one-line reason quoted from a parser.
const MAX_LINE: usize = 400;
/// Longest path shown, counted from its end. A Linux file name is at most 255.
const MAX_PATH: usize = 300;
const CUT: &str = "… (cut)";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SafeText(String);

impl SafeText {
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

    /// A path between two short host words. A long path loses its start, never
    /// the file name or what follows it.
    pub fn path(before: &str, path: &str, after: &str) -> Self {
        let cut = path.chars().count().saturating_sub(MAX_PATH);
        let mark = if cut > 0 { "…" } else { "" };
        let tail: String = path.chars().skip(cut).collect();
        let shown = format!("{before}{mark}{tail}{after}");
        Self(clean(&shown, MAX_BLOCK).replace('\n', " "))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for SafeText {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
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
