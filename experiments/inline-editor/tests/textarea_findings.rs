//! What ratatui-textarea 0.9.5 does as a possible edit model, observed. It
//! cannot draw rows that are not in its buffer, so only editing is tested.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui_textarea::{CursorMove, TextArea};

/// Split on "\n" only, so a final newline survives and "\r" stays in its line.
fn load(source: &str) -> TextArea<'static> {
    TextArea::new(source.split('\n').map(str::to_owned).collect())
}

fn save(area: &TextArea) -> String {
    area.lines().join("\n")
}

fn press(area: &mut TextArea, code: KeyCode, modifiers: KeyModifiers) {
    area.input(KeyEvent::new(code, modifiers));
}

#[test]
fn loading_and_joining_keeps_bytes_if_the_app_splits_itself() {
    for source in ["", "a", "a\n", "a\r\nb\r\n", "e\u{301}\t雪"] {
        assert_eq!(save(&load(source)), source);
    }
}

#[test]
fn the_end_of_a_crlf_line_is_after_the_carriage_return() {
    let mut area = load("ab\r\ncd");
    area.move_cursor(CursorMove::End);
    area.insert_str("X");
    assert_eq!(save(&area), "ab\rX\ncd");
}

#[test]
fn inserted_text_lands_at_the_cursor_but_a_lone_cr_stays() {
    let mut area = load("abcdef");
    area.move_cursor(CursorMove::Jump(0, 2));
    area.insert_str("1\r2\n");
    assert_eq!(save(&area), "ab1\r2\ncdef");
}

#[test]
fn a_new_edit_discards_redo() {
    let mut area = load("abc");
    area.insert_str("1");
    area.undo();
    area.insert_str("2");
    area.redo();
    assert_eq!(save(&area), "2abc");
}

#[test]
fn history_is_fifty_steps_unless_raised() {
    let mut area = load("");
    (0..60).for_each(|_| area.insert_char('q'));
    while area.undo() {}
    assert_eq!(save(&area).len(), 10);
}

#[test]
fn replacing_a_selection_takes_two_undo_steps() {
    let mut area = load("abc");
    press(&mut area, KeyCode::Right, KeyModifiers::SHIFT);
    area.insert_str("Z");
    assert_eq!(save(&area), "Zbc");
    area.undo();
    assert_eq!(save(&area), "bc");
}

#[test]
fn ctrl_z_is_not_bound() {
    let mut area = load("");
    area.insert_char('a');
    press(&mut area, KeyCode::Char('z'), KeyModifiers::CONTROL);
    assert_eq!(save(&area), "a");
}

#[test]
fn the_cursor_can_split_a_combining_character() {
    let mut area = load("e\u{301}");
    area.move_cursor(CursorMove::Forward);
    area.insert_char('x');
    assert_eq!(save(&area), "ex\u{301}");
}
