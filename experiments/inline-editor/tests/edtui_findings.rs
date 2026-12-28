//! What edtui 0.11.11 does, observed. These are characterization tests: they
//! assert edtui's behaviour as found, including the behaviour that would alter
//! source. If an upgrade makes one fail, revisit docs/decisions/editor.md.

use edtui::events::{Event, KeyInput, MouseEvent};
use edtui::{EditorEventHandler, EditorMode, EditorState, EditorTheme, EditorView};
use edtui::{Index2, LineNumbers, Lines};
use inline_editor::projection::{Projection, Row};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{self as terminal, KeyCode};
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

fn text(state: &EditorState) -> String {
    state.lines.to_string()
}

fn inserting(source: &str, column: usize) -> EditorState {
    let mut state = EditorState::new(Lines::from(source));
    state.mode = EditorMode::Insert;
    state.cursor = Index2::new(0, column);
    state
}

/// The best adapter found: draw edtui off screen at full height so it never
/// scrolls, then copy its rows out with deleted rows spliced in between.
fn composite(state: &mut EditorState, baseline: &str, width: u16) -> Vec<String> {
    let current = text(state);
    let area = Rect::new(0, 0, width, state.lines.len() as u16);
    let mut offscreen = Buffer::empty(area);
    let theme = EditorTheme::default().hide_status_line();
    let view = EditorView::new(state).theme(theme).wrap(false);
    view.line_numbers(LineNumbers::None)
        .render(area, &mut offscreen);
    let old: Vec<&str> = baseline.lines().collect();
    let rows = Projection::new(baseline, &current).rows.into_iter();
    let shown = rows.filter_map(|row| match row {
        Row::Deleted { old: line, .. } => Some(format!("- {}", old[line])),
        Row::Current { line, .. } => Some(format!("  {}", read(&offscreen, line as u16))),
        Row::End => None,
    });
    shown.collect()
}

fn read(buffer: &Buffer, y: u16) -> String {
    let cells = (0..buffer.area.width).map(|x| buffer[(x, y)].symbol());
    cells.collect::<String>().trim_end().to_owned()
}

#[test]
fn compositing_can_show_deleted_rows_around_edtui() {
    let mut state = EditorState::new(Lines::from("one\ntwo"));
    let screen = composite(&mut state, "one\ngone\ntwo", 20);
    assert_eq!(screen, ["  one", "- gone", "  two"]);
    assert_eq!(text(&state), "one\ntwo", "the deleted row stays outside");
}

#[test]
fn a_translated_click_reaches_the_right_source_line() {
    let mut state = EditorState::new(Lines::from("one\ntwo"));
    composite(&mut state, "one\ngone\ntwo", 20);
    // Screen row 2 is source line 1; the adapter would pass the source row.
    let click = terminal::MouseEvent {
        kind: terminal::MouseEventKind::Down(terminal::MouseButton::Left),
        column: 1,
        row: 1,
        modifiers: terminal::KeyModifiers::NONE,
    };
    let handler = EditorEventHandler::default();
    handler.on_mouse_event(MouseEvent::from(click), &mut state);
    assert_eq!(state.cursor, Index2::new(1, 1));
}

#[test]
fn redo_after_a_new_edit_throws_the_new_edit_away() {
    let mut handler = EditorEventHandler::vim_mode();
    let mut state = EditorState::new(Lines::from("abc"));
    handler.on_key_event(KeyInput::new('x'), &mut state);
    state.undo();
    for key in ['i', 'Z'] {
        handler.on_key_event(KeyInput::new(key), &mut state);
    }
    assert_eq!(text(&state), "Zabc");
    state.redo();
    assert_eq!(text(&state), "bc", "the typed Z is gone");
}

#[test]
fn bracketed_paste_lands_after_the_character_at_the_cursor() {
    let mut state = inserting("abcdef", 2);
    EditorEventHandler::default().on_event(Event::Paste("XY".into()), &mut state);
    assert_eq!(text(&state), "abcXYdef", "expected abXYcdef");
}

#[test]
fn a_paste_starting_with_a_newline_is_placed_on_another_line() {
    let mut state = inserting("abcdef", 2);
    EditorEventHandler::default().on_event(Event::Paste("\nZ".into()), &mut state);
    assert_eq!(text(&state), "abcdef\nZ", "expected ab\\nZcdef");
}

#[test]
fn pasted_carriage_returns_are_stored_as_text() {
    let mut state = inserting("", 0);
    EditorEventHandler::default().on_event(Event::Paste("1\r2".into()), &mut state);
    assert_eq!(text(&state), "1\r2", "terminals send \\r for newlines");
}

#[test]
fn loading_drops_crlf() {
    assert_eq!(text(&EditorState::new(Lines::from("a\r\nb\r\n"))), "a\nb\n");
}

#[test]
fn undo_history_stops_at_a_hundred_steps() {
    let mut handler = EditorEventHandler::emacs_mode();
    let mut state = inserting("", 0);
    (0..150).for_each(|_| handler.on_key_event(KeyInput::new('q'), &mut state));
    (0..150).for_each(|_| state.undo());
    assert_eq!(text(&state).len(), 50);
}

#[test]
fn the_modeless_bindings_lack_standard_selection_and_undo_keys() {
    let mut handler = EditorEventHandler::emacs_mode();
    let mut state = inserting("abc", 0);
    handler.on_key_event(KeyInput::shift(KeyCode::Right), &mut state);
    assert!(state.selection.is_none());
    handler.on_key_event(KeyInput::new('q'), &mut state);
    handler.on_key_event(KeyInput::ctrl('z'), &mut state);
    assert_eq!(text(&state), "qabc", "Ctrl+Z did nothing");
}

#[test]
fn the_cursor_can_split_a_combining_character() {
    let mut handler = EditorEventHandler::emacs_mode();
    let mut state = inserting("e\u{301}", 0);
    handler.on_key_event(KeyInput::new(KeyCode::Right), &mut state);
    handler.on_key_event(KeyInput::new('x'), &mut state);
    assert_eq!(text(&state), "ex\u{301}");
}

/// Full-height off-screen drawing makes edtui's idea of a page the whole file.
#[test]
fn compositing_turns_page_down_into_jump_to_end() {
    let source: Vec<String> = (0..300).map(|n| n.to_string()).collect();
    let mut state = EditorState::new(Lines::from(source.join("\n")));
    composite(&mut state, "", 20);
    state.execute(edtui::actions::MovePageDown());
    assert_eq!(state.cursor.row, 299);
}
