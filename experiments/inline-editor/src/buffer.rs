//! The one authoritative copy of the current source, with cursor and selection.
//! It is never split into lines and rejoined, so untouched bytes stay as read.

use std::ops::Range;

use crate::history::{Edit, History, Step};
use crate::{cells, text};

#[derive(Clone, Debug)]
pub struct SourceBuffer {
    text: String,
    cursor: usize,
    anchor: Option<usize>,
    /// Column that vertical movement tries to return to.
    goal: Option<usize>,
    history: History,
    /// The newline of the file as opened, for when none is left in it.
    opened_newline: &'static str,
}

impl SourceBuffer {
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            opened_newline: first_newline(&text).unwrap_or("\n"),
            text,
            cursor: 0,
            anchor: None,
            goal: None,
            history: History::default(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// The newline that typed and pasted text should use.
    pub fn newline(&self) -> &'static str {
        first_newline(&self.text).unwrap_or(self.opened_newline)
    }

    pub fn selection(&self) -> Option<Range<usize>> {
        let anchor = self.anchor?;
        Some(anchor.min(self.cursor)..anchor.max(self.cursor))
    }

    // Shift+Right then Shift+Left leaves a selection with nothing in it.
    fn filled_selection(&self) -> Option<Range<usize>> {
        self.selection().filter(|range| !range.is_empty())
    }

    /// Selected current source. Deleted rows are not in the buffer, so a
    /// selection drawn across them cannot contain them.
    pub fn selected_text(&self) -> Option<&str> {
        let range = self.filled_selection()?;
        Some(&self.text[range])
    }

    /// Moves the cursor, starting or extending a selection when `extend`.
    pub fn move_to(&mut self, position: usize, extend: bool) {
        self.anchor = extend.then(|| self.anchor.unwrap_or(self.cursor));
        self.cursor = text::snap(&self.text, position);
        self.goal = None;
        self.history.close();
    }

    /// Whether the last movement was up or down.
    pub(crate) fn keeping_column(&self) -> bool {
        self.goal.is_some()
    }

    /// One character left for Vim's normal mode, without ending the column
    /// that vertical movement remembers.
    pub(crate) fn step_back(&mut self) {
        self.cursor = text::previous(&self.text, self.cursor);
    }

    /// Moves `lines` down (negative is up), keeping the screen column.
    pub fn move_vertically(&mut self, lines: isize, extend: bool) {
        let start = text::line_start(&self.text, self.cursor);
        let column = cells::column_at(&self.text[start..], self.cursor - start);
        let goal = self.goal.unwrap_or(column);
        let target = self.line_away(start, lines);
        let offset = cells::offset_at(first_line(&self.text[target..]), goal);
        self.move_to(target + offset, extend);
        self.goal = Some(goal);
    }

    fn line_away(&self, start: usize, lines: isize) -> usize {
        let index = text::line_index(&self.text, start);
        let last = text::line_index(&self.text, self.text.len());
        text::line_offset(&self.text, index.saturating_add_signed(lines).min(last))
    }

    /// Replaces the selection, or inserts at the cursor. One undo step.
    pub fn insert(&mut self, inserted: &str) {
        let range = self.selection().unwrap_or(self.cursor..self.cursor);
        self.replace(range, inserted);
    }

    /// Like [`SourceBuffer::insert`], but consecutive typing is one undo step.
    pub fn type_text(&mut self, typed: &str) {
        self.insert(typed);
        self.history.keep_open();
    }

    pub fn replace(&mut self, range: Range<usize>, inserted: &str) {
        let removed = self.text[range.clone()].to_owned();
        if removed.is_empty() && inserted.is_empty() {
            return;
        }
        self.text.replace_range(range.clone(), inserted);
        let after = text::snap(&self.text, range.start + inserted.len());
        let inserted = inserted.to_owned();
        self.history.record(Step {
            edits: vec![Edit {
                at: range.start,
                removed,
                inserted,
            }],
            cursor_before: self.cursor,
            cursor_after: after,
        });
        (self.cursor, self.anchor, self.goal) = (after, None, None);
    }

    pub fn delete_backward(&mut self) {
        let before = text::previous(&self.text, self.cursor);
        let range = self.filled_selection().unwrap_or(before..self.cursor);
        self.replace(range, "");
    }

    pub fn delete_forward(&mut self) {
        let after = text::next(&self.text, self.cursor);
        let range = self.filled_selection().unwrap_or(self.cursor..after);
        self.replace(range, "");
    }

    /// Joins all edits until [`SourceBuffer::end_group`] into one undo step.
    pub fn keep_group_open(&mut self) {
        self.history.keep_open();
    }

    pub fn end_group(&mut self) {
        self.history.close();
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn undo(&mut self) {
        let cursor = self.history.undo(&mut self.text);
        self.restore_cursor(cursor);
    }

    pub fn redo(&mut self) {
        let cursor = self.history.redo(&mut self.text);
        self.restore_cursor(cursor);
    }

    fn restore_cursor(&mut self, cursor: Option<usize>) {
        if let Some(cursor) = cursor {
            (self.cursor, self.anchor, self.goal) = (cursor, None, None);
        }
    }
}

fn first_newline(text: &str) -> Option<&'static str> {
    let at = text.find('\n')?;
    Some(if text[..at].ends_with('\r') {
        "\r\n"
    } else {
        "\n"
    })
}

fn first_line(text: &str) -> &str {
    text.split_inclusive('\n').next().unwrap_or("")
}
