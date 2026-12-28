//! Editing commands over a [`SourceBuffer`]. No baseline and no screen rows
//! reach this module, so no command can copy or insert deleted text.

use std::ops::Range;

use crate::buffer::SourceBuffer;
use crate::text;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VimMode {
    #[default]
    Normal,
    Insert,
    Visual,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Controls {
    #[default]
    Standard,
    Vim(VimMode),
}

impl Controls {
    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "STANDARD",
            Self::Vim(VimMode::Normal) => "VIM NORMAL",
            Self::Vim(VimMode::Insert) => "VIM INSERT",
            Self::Vim(VimMode::Visual) => "VIM VISUAL",
        }
    }
}

/// In-process only; the system clipboard is deliberately not touched.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Clipboard {
    pub text: String,
    /// Set by Vim's `yy`/`dd`: `text` is whole lines without the last newline.
    pub linewise: bool,
    /// That newline, or empty when the line had none.
    pub ending: String,
}

#[derive(Debug)]
pub struct Editor {
    pub buffer: SourceBuffer,
    pub controls: Controls,
    pub clipboard: Clipboard,
    /// First key of a two-key Vim command.
    pub(crate) pending: Option<char>,
}

impl Editor {
    pub fn new(source: impl Into<String>) -> Self {
        Self {
            buffer: SourceBuffer::new(source),
            controls: Controls::default(),
            clipboard: Clipboard::default(),
            pending: None,
        }
    }

    pub fn toggle_vim(&mut self) {
        self.controls = match self.controls {
            Controls::Standard => Controls::Vim(VimMode::Normal),
            Controls::Vim(_) => Controls::Standard,
        };
        let cursor = self.buffer.cursor();
        self.buffer.move_to(cursor, false);
    }

    /// A mouse press (or drag, when `extend`). In Vim a drag starts visual
    /// mode, whose selection includes the character under the pointer.
    pub fn click(&mut self, position: usize, extend: bool) {
        if let Controls::Vim(mode) = self.controls {
            match (mode, extend) {
                (VimMode::Insert, _) => {}
                (_, true) => self.controls = Controls::Vim(VimMode::Visual),
                (_, false) => self.controls = Controls::Vim(VimMode::Normal),
            }
        }
        self.buffer.move_to(position, extend);
    }

    /// Puts the cursor where Vim allows it: never on the row after a final
    /// newline, and in normal mode on a character, not after a line's last.
    /// The app calls this after every event, so no command has to.
    pub fn settle(&mut self) {
        let Controls::Vim(mode @ (VimMode::Normal | VimMode::Visual)) = self.controls else {
            return;
        };
        self.leave_end_row(mode == VimMode::Visual);
        let (source, at) = (self.buffer.text(), self.buffer.cursor());
        let start = text::line_start(source, at);
        if mode == VimMode::Normal && at > start && at == text::line_end(source, at) {
            self.buffer.step_back();
        }
    }

    // Up and down keep their column; anything else that went past the last
    // line goes to its last character.
    fn leave_end_row(&mut self, extend: bool) {
        let source = self.buffer.text();
        if self.buffer.cursor() < source.len() || !source.ends_with('\n') {
            return;
        }
        if self.buffer.keeping_column() {
            return self.buffer.move_vertically(-1, extend);
        }
        let start = text::last_line_start(source);
        let end = text::line_end(source, start);
        let last = text::previous(source, end).max(start);
        self.buffer.move_to(last, extend);
    }

    /// Whether cursor movement should extend the selection by itself.
    pub fn selecting(&self) -> bool {
        self.controls == Controls::Vim(VimMode::Visual)
    }

    /// The range shown as selected. Vim's visual mode includes the character
    /// under the cursor.
    pub fn highlighted(&self) -> Option<Range<usize>> {
        let range = self.buffer.selection()?;
        let extra = self.selecting();
        let end = if extra {
            text::next(self.buffer.text(), range.end)
        } else {
            range.end
        };
        Some(range.start..end)
    }

    /// Makes the buffer's selection match what is highlighted.
    pub(crate) fn select_under_cursor(&mut self) {
        if let Some(range) = self.highlighted() {
            self.buffer.move_to(range.start, false);
            self.buffer.move_to(range.end, true);
        }
    }

    pub fn copy(&mut self) {
        if let Some(selected) = self.buffer.selected_text() {
            self.clipboard = Clipboard {
                text: selected.to_owned(),
                linewise: false,
                ending: String::new(),
            };
        }
    }

    pub fn cut(&mut self) {
        if self.buffer.selected_text().is_some() {
            self.copy();
            self.buffer.delete_forward();
        }
    }

    pub fn paste(&mut self) {
        let text = self.clipboard.text.clone();
        self.paste_text(&text);
    }

    /// Inserts pasted text at the cursor, or over a selection, as one undo
    /// step.
    pub fn paste_text(&mut self, pasted: &str) {
        if pasted.is_empty() {
            return;
        }
        let replacing_visual = self.selecting() && self.buffer.selection().is_some();
        if replacing_visual {
            self.select_under_cursor();
        }
        self.insert_as_step(&self.with_file_newlines(pasted));
        if replacing_visual {
            self.controls = Controls::Vim(VimMode::Normal);
        }
    }

    // Terminals send bracketed paste with "\r" or "\r\n" line ends.
    fn with_file_newlines(&self, pasted: &str) -> String {
        let unified = pasted.replace("\r\n", "\n").replace('\r', "\n");
        unified.replace('\n', self.buffer.newline())
    }

    // A paste is its own step, except inside a Vim insert session.
    fn insert_as_step(&mut self, text: &str) {
        let in_session = self.controls == Controls::Vim(VimMode::Insert);
        if !in_session {
            self.buffer.end_group();
        }
        self.buffer.insert(text);
        if in_session {
            self.buffer.keep_group_open();
        }
    }

    pub fn select_all(&mut self) {
        self.buffer.move_to(0, false);
        let end = self.buffer.text().len();
        self.buffer.move_to(end, true);
    }

    /// Vim's `yy` and `dd`.
    pub(crate) fn yank_line(&mut self) {
        let source = self.buffer.text();
        let start = text::line_start(source, self.buffer.cursor());
        let end = text::line_end(source, start);
        // The row after a final newline is not a line of the file.
        if start == source.len() && start > 0 {
            return;
        }
        let next = text::next_line_start(source, start);
        self.clipboard = Clipboard {
            text: source[start..end].to_owned(),
            linewise: true,
            ending: source[end..next].to_owned(),
        };
    }

    pub(crate) fn delete_line(&mut self) {
        self.yank_line();
        let source = self.buffer.text();
        let mut start = text::line_start(source, self.buffer.cursor());
        let end = text::next_line_start(source, start);
        // The last line has no terminator of its own: take the one before it,
        // so deleting it does not add or keep a stray newline.
        if end == source.len() && !source.ends_with('\n') && start > 0 {
            start = text::previous(source, start);
        }
        self.buffer.end_group();
        self.buffer.replace(start..end, "");
        let source = self.buffer.text();
        let cursor = self.buffer.cursor();
        // Deleting the last line lands on the one before it.
        let landed = text::line_start(source, cursor).min(text::last_line_start(source));
        self.buffer.move_to(landed, false);
    }

    /// Puts whole lines below (or above) the cursor's line without changing
    /// whether the file ends in a newline.
    pub(crate) fn put_lines(&mut self, below: bool) {
        if self.buffer.text().is_empty() {
            return self.put_in_empty_file();
        }
        let (at, block, landed) = self.line_insertion(below);
        self.buffer.end_group();
        self.buffer.replace(at..at, &block);
        self.buffer.move_to(landed, false);
    }

    // The lines come back as they were, with or without their newline.
    fn put_in_empty_file(&mut self) {
        let block = format!("{}{}", self.clipboard.text, self.clipboard.ending);
        self.buffer.end_group();
        self.buffer.replace(0..0, &block);
        self.buffer.move_to(0, false);
    }

    /// Where to insert, what to insert, and where the cursor lands.
    fn line_insertion(&self, below: bool) -> (usize, String, usize) {
        let (source, newline) = (self.buffer.text(), self.buffer.newline());
        let lines = &self.clipboard.text;
        let start = text::line_start(source, self.buffer.cursor());
        let after = text::next_line_start(source, start);
        let at = if below { after } else { start };
        // Below a last line that has no newline, the newline goes first.
        if below && after == source.len() && !source.ends_with('\n') {
            return (at, format!("{newline}{lines}"), at + newline.len());
        }
        let ending = match self.clipboard.ending.as_str() {
            "" => newline,
            own => own,
        };
        (at, format!("{lines}{ending}"), at)
    }
}
