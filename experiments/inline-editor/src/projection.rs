//! Which display rows exist and what each one maps to.
//!
//! Conventions, which DL-04 can rely on:
//! - A line includes its terminator when compared, so a missing final newline
//!   or a CRLF/LF difference shows as a changed line.
//! - A deletion anchors *before* a current line. At the start of the file the
//!   anchor is 0; at the end it is the number of current lines.
//! - In a replacement, deleted rows come before added rows.
//! - An empty text, or one ending in a newline, gets one unnumbered [`Row::End`]
//!   where the cursor can sit after the last newline.
//! - A deleted row is not a source position. [`Projection::boundary`] gives the
//!   nearest one: the start of the line it is anchored before.

use similar::{Algorithm, DiffOp, capture_diff_slices};

use crate::text;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// Current line `line` (zero-based). `old` is its baseline line, or `None`
    /// when the line was added.
    Current {
        line: usize,
        old: Option<usize>,
    },
    /// Baseline line `old`, removed before current line `anchor`.
    Deleted {
        old: usize,
        anchor: usize,
    },
    End,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Projection {
    pub rows: Vec<Row>,
}

impl Projection {
    pub fn new(baseline: &str, current: &str) -> Self {
        let old: Vec<&str> = baseline.split_inclusive('\n').collect();
        let new: Vec<&str> = current.split_inclusive('\n').collect();
        let ops = capture_diff_slices(Algorithm::Myers, &old, &new);
        let mut rows: Vec<Row> = ops.iter().flat_map(rows_of).collect();
        if current.is_empty() || current.ends_with('\n') {
            rows.push(Row::End);
        }
        Self { rows }
    }

    /// The row that shows the source position, never a deleted row.
    pub fn row_of(&self, current: &str, position: usize) -> usize {
        let wanted = text::line_index(current, position);
        let found = self.rows.iter().position(|row| match row {
            Row::Current { line, .. } => *line == wanted,
            Row::End => true,
            Row::Deleted { .. } => false,
        });
        found.expect("every source position has a row")
    }

    /// Where a row's source starts. For a deleted row this is the boundary
    /// that a click on it resolves to.
    pub fn boundary(&self, current: &str, row: usize) -> usize {
        match self.rows[row] {
            Row::Current { line, .. } => text::line_offset(current, line),
            Row::Deleted { anchor, .. } => text::line_offset(current, anchor),
            Row::End => current.len(),
        }
    }
}

fn rows_of(op: &DiffOp) -> Vec<Row> {
    let (old, new) = (op.old_range(), op.new_range());
    if let DiffOp::Equal { .. } = op {
        let pairs = new.zip(old);
        return pairs
            .map(|(line, old)| Row::Current {
                line,
                old: Some(old),
            })
            .collect();
    }
    let anchor = new.start;
    let deleted = old.map(|old| Row::Deleted { old, anchor });
    let added = new.map(|line| Row::Current { line, old: None });
    deleted.chain(added).collect()
}
