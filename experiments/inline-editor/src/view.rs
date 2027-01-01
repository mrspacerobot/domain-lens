//! Scrolling and the mapping between screen cells and source positions.
//! Screen row numbers are never used as source line numbers.

use ratatui::layout::Rect;

use crate::projection::{Projection, Row};
use crate::{cells, text};

#[derive(Clone, Copy, Debug, Default)]
pub struct View {
    /// First visible display row.
    pub top: usize,
    /// First visible text column.
    pub left: usize,
    /// Where source text is drawn (right of the gutter), set by the renderer.
    pub text_area: Rect,
    /// Where the gutter starts; a click there goes to the line's start.
    pub gutter_x: u16,
}

impl View {
    pub fn height(&self) -> usize {
        usize::from(self.text_area.height)
    }

    /// Scrolls without moving the cursor, so long deletion blocks can be read.
    pub fn scroll(&mut self, rows: isize, projection: &Projection) {
        let last = projection.rows.len().saturating_sub(self.height().max(1));
        self.top = self.top.saturating_add_signed(rows).min(last);
    }

    /// Scrolls the least needed to show the source position.
    pub fn follow(&mut self, projection: &Projection, source: &str, cursor: usize) {
        let row = projection.row_of(source, cursor);
        let height = self.height().max(1);
        self.top = self.top.clamp((row + 1).saturating_sub(height), row);
        let start = text::line_start(source, cursor);
        let column = cells::column_at(&source[start..], cursor - start);
        let width = usize::from(self.text_area.width).max(2);
        // Two spare columns keep a wide character under the cursor whole.
        self.left = self.left.clamp((column + 2).saturating_sub(width), column);
    }

    /// The source position under a screen cell, if the cell is in the view.
    pub fn hit(&self, projection: &Projection, source: &str, x: u16, y: u16) -> Option<usize> {
        let area = self.text_area;
        let inside = x >= self.gutter_x && x < area.right() && y >= area.y && y < area.bottom();
        let row = self.top + usize::from(y.checked_sub(area.y)?);
        if !inside || row >= projection.rows.len() {
            return None;
        }
        let start = projection.boundary(source, row);
        if !matches!(projection.rows[row], Row::Current { .. }) || x < area.x {
            return Some(start);
        }
        let column = self.left + usize::from(x - area.x);
        let line = source[start..].split_inclusive('\n').next().unwrap_or("");
        Some(start + cells::offset_at(line, column))
    }

    /// The first or last visible row that holds source, for paging.
    pub fn source_row(&self, projection: &Projection, last: bool) -> Option<usize> {
        let rows = projection.rows.iter().enumerate();
        let visible = rows.skip(self.top).take(self.height());
        let mut source = visible.filter(|(_, row)| !matches!(row, Row::Deleted { .. }));
        let found = if last {
            source.next_back()
        } else {
            source.next()
        };
        found.map(|(index, _)| index)
    }
}
