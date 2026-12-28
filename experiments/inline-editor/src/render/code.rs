//! The source column: old number, new number, marker, text. Deleted rows are
//! drawn from the baseline and are never styled as selected.

use std::ops::Range;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::Style;

use super::theme;
use crate::app::App;
use crate::projection::{Projection, Row};
use crate::view::View;
use crate::{cells, text};

const NO_NEWLINE: &str = "  \u{2190} no newline at end";

/// What every row needs while drawing.
struct Sources<'a> {
    old: Vec<&'a str>,
    new: &'a str,
    /// Current lines with the byte offset where each starts.
    lines: Vec<(usize, &'a str)>,
    selection: Option<Range<usize>>,
    digits: usize,
}

struct RowText<'a> {
    line: &'a str,
    style: Style,
    /// Where the line starts in the current source; `None` for deleted rows.
    start: Option<usize>,
}

pub(super) fn draw(frame: &mut Frame, app: &mut App, area: Rect) {
    let projection = app.projection();
    let sources = sources(app, &projection);
    let mut view = app.view;
    place(&mut view, area, sources.digits);
    if app.follow {
        view.follow(&projection, sources.new, app.editor.buffer.cursor());
    }
    view.scroll(0, &projection);
    let visible = projection.rows.iter().skip(view.top).take(view.height());
    for (screen_row, row) in (area.y..).zip(visible) {
        draw_row(frame.buffer_mut(), (&view, screen_row), (&sources, *row));
    }
    place_cursor(
        frame,
        &view,
        (&projection, sources.new, app.editor.buffer.cursor()),
    );
    app.view = view;
}

fn sources<'a>(app: &'a App, projection: &Projection) -> Sources<'a> {
    let old: Vec<&str> = app.baseline.split_inclusive('\n').collect();
    let largest = old.len().max(projection.rows.len());
    let new = app.editor.buffer.text();
    let mut next = 0;
    let lines = new.split_inclusive('\n').map(|line| {
        next += line.len();
        (next - line.len(), line)
    });
    Sources {
        old,
        new,
        lines: lines.collect(),
        selection: app.editor.highlighted(),
        digits: largest.to_string().len().max(2),
    }
}

/// Gutter: old, space, new, space, marker, space.
fn place(view: &mut View, area: Rect, digits: usize) {
    let gutter = (2 * digits + 4) as u16;
    view.gutter_x = area.x;
    view.text_area = Rect {
        x: area.x + gutter.min(area.width),
        width: area.width.saturating_sub(gutter),
        ..area
    };
}

fn draw_row(buffer: &mut Buffer, (view, y): (&View, u16), (sources, row): (&Sources, Row)) {
    let (old, new, marker, shown) = describe(sources, row);
    let width = view.text_area.right() - view.gutter_x;
    buffer.set_style(Rect::new(view.gutter_x, y, width, 1), shown.style);
    let digits = sources.digits;
    let number = |line: Option<usize>| line.map_or(String::new(), |n| (n + 1).to_string());
    let gutter = format!(
        "{:>digits$} {:>digits$} {marker} ",
        number(old),
        number(new)
    );
    buffer.set_stringn(view.gutter_x, y, gutter, usize::from(width), shown.style);
    draw_text(buffer, (view, y), (sources, &shown));
}

type Described<'a> = (Option<usize>, Option<usize>, char, RowText<'a>);

fn describe<'a>(sources: &Sources<'a>, row: Row) -> Described<'a> {
    match row {
        Row::Deleted { old, .. } => deleted(sources, old),
        Row::Current { line, old } => current(sources, line, old),
        Row::End => {
            let start = Some(sources.new.len());
            let shown = RowText {
                line: "",
                style: theme::base(),
                start,
            };
            (None, None, ' ', shown)
        }
    }
}

fn deleted<'a>(sources: &Sources<'a>, old: usize) -> Described<'a> {
    let style = theme::base().bg(theme::REMOVED);
    let shown = RowText {
        line: sources.old[old],
        style,
        start: None,
    };
    (Some(old), None, '-', shown)
}

fn current<'a>(sources: &Sources<'a>, line: usize, old: Option<usize>) -> Described<'a> {
    let (start, source) = sources.lines[line];
    let (marker, style) = match old {
        Some(_) => (' ', theme::base()),
        None => ('+', theme::base().bg(theme::ADDED)),
    };
    let shown = RowText {
        line: source,
        style,
        start: Some(start),
    };
    (old, Some(line), marker, shown)
}

fn draw_text(buffer: &mut Buffer, (view, y): (&View, u16), (sources, shown): (&Sources, &RowText)) {
    let mut cells = cells::layout(shown.line);
    let end = text::content(shown.line).len();
    let line_width = cells::width(&cells);
    // A selected newline is shown as one highlighted blank after the line.
    if shown.line.len() > end {
        cells.push(cells::Cell {
            offset: end,
            column: line_width,
            width: 1,
            symbol: " ",
        });
    }
    for cell in &cells {
        let style = cell_style(sources, shown, cell.offset);
        draw_cell(buffer, (view, y), (cell, style));
    }
    if !shown.line.ends_with('\n') && !shown.line.is_empty() {
        draw_no_newline(buffer, (view, y), line_width);
    }
}

fn draw_no_newline(buffer: &mut Buffer, (view, y): (&View, u16), line_width: usize) {
    let column = line_width
        .saturating_sub(view.left)
        .min(usize::from(u16::MAX)) as u16;
    let x = view.text_area.x.saturating_add(column);
    let room = view.text_area.right().saturating_sub(x);
    buffer.set_stringn(x, y, NO_NEWLINE, usize::from(room), theme::muted());
}

fn cell_style(sources: &Sources, shown: &RowText, offset: usize) -> Style {
    let position = shown.start.map(|start| start + offset);
    let selected = match (&sources.selection, position) {
        (Some(selection), Some(position)) => selection.contains(&position),
        _ => false,
    };
    if selected {
        shown.style.bg(theme::SELECTED)
    } else {
        shown.style
    }
}

/// Draws one character, or blanks for the visible part of one cut by scrolling.
fn draw_cell(buffer: &mut Buffer, (view, y): (&View, u16), (cell, style): (&cells::Cell, Style)) {
    let area = view.text_area;
    let start = cell.column.max(view.left);
    let end = (cell.column + cell.width).min(view.left + usize::from(area.width));
    if start >= end {
        return;
    }
    let x = area.x + (start - view.left) as u16;
    for offset in 0..(end - start) as u16 {
        buffer[(x + offset, y)].set_symbol(" ").set_style(style);
    }
    if end - start == cell.width {
        buffer[(x, y)].set_symbol(cell.symbol);
    }
}

fn place_cursor(
    frame: &mut Frame,
    view: &View,
    (projection, source, cursor): (&Projection, &str, usize),
) {
    let row = projection.row_of(source, cursor);
    let start = text::line_start(source, cursor);
    let column = cells::column_at(&source[start..], cursor - start);
    let area = view.text_area;
    let Some(x) = column.checked_sub(view.left) else {
        return;
    };
    let Some(y) = row.checked_sub(view.top) else {
        return;
    };
    if x < usize::from(area.width) && y < usize::from(area.height) {
        frame.set_cursor_position(Position::new(area.x + x as u16, area.y + y as u16));
    }
}
