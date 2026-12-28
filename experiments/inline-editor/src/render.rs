//! Drawing: header, static flow, source with annotations, footer.

mod code;
mod flow;
pub mod theme;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders};

use crate::app::App;
use crate::editor::Controls;

const WIDE: u16 = 110;

pub fn draw(frame: &mut Frame, app: &mut App, flow: &flow::Flow) {
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let whole = frame.area();
    frame.buffer_mut().set_style(whole, theme::base());
    draw_header(frame, app, header);
    draw_body(frame, app, (flow, body));
    draw_footer(frame, app.editor.controls, footer);
}

pub use flow::Flow;

fn draw_header(frame: &mut Frame, app: &App, area: Rect) {
    let dirty = if app.dirty() { "modified" } else { "saved" };
    let mode = app.editor.controls.label();
    let title = format!("DOMAIN LENS  [{mode}]  {dirty}  {}", app.message);
    frame.render_widget(Line::styled(title, theme::accent()), area);
}

fn draw_body(frame: &mut Frame, app: &mut App, (flow, area): (&flow::Flow, Rect)) {
    let flow_width = if area.width >= WIDE { 34 } else { 24 };
    let [left, right] =
        Layout::horizontal([Constraint::Length(flow_width), Constraint::Min(0)]).areas(area);
    let border = Block::new()
        .borders(Borders::RIGHT)
        .border_style(theme::border());
    frame.render_widget(flow, border.inner(left));
    frame.render_widget(border, left);
    code::draw(frame, app, right);
}

fn draw_footer(frame: &mut Frame, controls: Controls, area: Rect) {
    let wide = area.width >= WIDE;
    let keys = match (controls, wide) {
        (Controls::Standard, true) => {
            "^S save  ^Q quit  F2 vim  ^C copy  ^X cut  ^V paste  ^Z undo  ^Y redo  \
             Shift select  PgUp/PgDn page  ^Up/^Down scroll"
        }
        (Controls::Standard, false) => "^S save ^Q quit F2 vim ^C ^X ^V ^Z undo ^Y redo",
        (Controls::Vim(_), _) => "^S save ^Q quit F2 standard  i v y d p u ^R  PgUp/PgDn",
    };
    frame.render_widget(Line::styled(keys, theme::muted()), area);
}
