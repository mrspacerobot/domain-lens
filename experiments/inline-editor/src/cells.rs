//! How one source line is laid out in terminal cells. Used by both drawing and
//! hit testing, so a click lands where the character was drawn.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::text;

pub const TAB_STOP: usize = 4;

#[derive(Debug, PartialEq, Eq)]
pub struct Cell<'a> {
    /// Byte offset within the line.
    pub offset: usize,
    pub column: usize,
    pub width: usize,
    pub symbol: &'a str,
}

pub fn layout(line: &str) -> Vec<Cell<'_>> {
    let mut column = 0;
    let graphemes = text::content(line).grapheme_indices(true);
    let cells = graphemes.map(|(offset, grapheme)| {
        let cell = cell(offset, column, grapheme);
        column += cell.width;
        cell
    });
    cells.collect()
}

// Control and zero-width characters must neither reach the terminal as they
// are nor be invisible, so they are drawn as a replacement mark.
fn cell(offset: usize, column: usize, grapheme: &str) -> Cell<'_> {
    let (symbol, width) = match grapheme {
        "\t" => (" ", TAB_STOP - column % TAB_STOP),
        _ if grapheme.chars().any(char::is_control) => ("\u{fffd}", 1),
        _ if grapheme.width() == 0 => ("\u{fffd}", 1),
        _ => (grapheme, grapheme.width()),
    };
    Cell {
        offset,
        column,
        width,
        symbol,
    }
}

/// The column where the character at byte `offset` of the line starts.
pub fn column_at(line: &str, offset: usize) -> usize {
    let cells = layout(line);
    let found = cells.iter().find(|cell| cell.offset >= offset);
    found.map_or_else(|| width(&cells), |cell| cell.column)
}

/// The byte offset of the character covering `column`, or the line's end.
pub fn offset_at(line: &str, column: usize) -> usize {
    let cells = layout(line);
    let found = cells.iter().find(|cell| column < cell.column + cell.width);
    found.map_or(text::content(line).len(), |cell| cell.offset)
}

pub fn width(cells: &[Cell<'_>]) -> usize {
    cells.last().map_or(0, |cell| cell.column + cell.width)
}
