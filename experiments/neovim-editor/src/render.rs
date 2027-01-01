//! Drawing: header, static flow, Neovim's screen, footer.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders};

use crate::app::{App, Controls};
use crate::flow::Flow;
use crate::theme;

const WIDE: u16 = 110;
const WIDE_FLOW: u16 = 34;
const NARROW_FLOW: u16 = 24;

struct Areas {
    header: Rect,
    flow: Rect,
    editor: Rect,
    footer: Rect,
}

fn areas(whole: Rect) -> Areas {
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(whole);
    let flow_width = if whole.width >= WIDE {
        WIDE_FLOW
    } else {
        NARROW_FLOW
    };
    let [flow, editor] =
        Layout::horizontal([Constraint::Length(flow_width), Constraint::Min(0)]).areas(body);
    Areas {
        header,
        flow,
        editor,
        footer,
    }
}

/// The part of the terminal that shows Neovim.
pub fn editor_area(whole: Rect) -> Rect {
    areas(whole).editor
}

pub fn draw(frame: &mut Frame, app: &App, flow: &Flow) {
    let whole = frame.area();
    let areas = areas(whole);
    frame.buffer_mut().set_style(whole, theme::base());
    frame.render_widget(Line::styled(title(app), theme::accent()), areas.header);
    let border = Block::new()
        .borders(Borders::RIGHT)
        .border_style(theme::border());
    frame.render_widget(flow, border.inner(areas.flow));
    frame.render_widget(border, areas.flow);
    app.grid.render(areas.editor, frame.buffer_mut());
    let footer = keys(app.controls, whole.width >= WIDE);
    frame.render_widget(Line::styled(footer, theme::muted()), areas.footer);
    let cursor = app.grid.cursor;
    let (x, y) = (areas.editor.x + cursor.x, areas.editor.y + cursor.y);
    if areas.editor.contains((x, y).into()) {
        frame.set_cursor_position((x, y));
    }
}

fn title(app: &App) -> String {
    let mode = match app.controls {
        Controls::Standard => "STANDARD".to_owned(),
        Controls::Vim => format!("VIM {}", app.grid.mode.to_uppercase()),
    };
    let dirty = if app.source.dirty() {
        "modified"
    } else {
        "saved"
    };
    format!("DOMAIN LENS  [{mode}]  {dirty}  {}", app.message)
}

fn keys(controls: Controls, wide: bool) -> &'static str {
    match (controls, wide) {
        (Controls::Standard, true) => {
            "^S save  ^Q quit  F2 vim  ^C copy  ^X cut  ^V paste  ^Z undo  ^Y redo  \
             Shift select  F4 more deleted lines"
        }
        (Controls::Standard, false) => "^S save ^Q quit F2 vim ^C ^X ^V ^Z ^Y F4 deleted",
        (Controls::Vim, _) => "^S or :w save  ^Q quit  F2 standard  F4 more deleted",
    }
}
