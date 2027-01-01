//! What ratatui-code-editor 0.0.6 does, observed. Like edtui_findings.rs these
//! assert behaviour as found, including behaviour that would alter source.
//!
//! It links the system clipboard unconditionally, so nothing here may call
//! `Copy`, `Cut`, `Paste`, `get_clipboard` or `set_clipboard`.

use inline_editor::projection::{Projection, Row};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use ratatui::widgets::Widget;
use ratatui_code_editor::actions::{Delete, InsertNewline, InsertText, MoveDown, MoveRight};
use ratatui_code_editor::actions::{MoveLeft, SelectAll};
use ratatui_code_editor::actions::{Redo, Undo};
use ratatui_code_editor::editor::Editor;

const AREA: Rect = Rect::new(0, 0, 40, 8);

fn editor(current: &str) -> Editor {
    Editor::new("text", current, vec![]).expect("editor")
}

fn diffing(baseline: &str, current: &str) -> Editor {
    let mut editor = editor(current);
    editor.set_original_code(baseline).expect("baseline");
    editor.set_diff_enabled(true);
    editor
}

fn screen(editor: &Editor) -> Vec<String> {
    let mut buffer = Buffer::empty(AREA);
    editor.render(AREA, &mut buffer);
    let rows = buffer.content.chunks(usize::from(AREA.width));
    let text = rows.map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>());
    text.map(|row| row.trim_end().to_owned()).collect()
}

fn insert(editor: &mut Editor, text: &str) {
    editor.apply(InsertText {
        text: text.to_owned(),
    });
}

fn press(editor: &mut Editor, code: KeyCode, modifiers: KeyModifiers) {
    let key = KeyEvent::new(code, modifiers);
    editor.input(key, &AREA).expect("input");
}

#[test]
fn it_draws_deleted_lines_between_editable_lines() {
    let editor = diffing("one\ngone\ntwo", "one\ntwo");
    assert_eq!(
        screen(&editor)[..3],
        ["    1    one", "         gone", "    2    two"]
    );
    assert_eq!(editor.get_content(), "one\ntwo");
}

#[test]
fn a_selection_across_a_deleted_line_holds_only_current_text() {
    let mut editor = diffing("one\ngone\ntwo", "one\ntwo");
    editor.apply(MoveDown { shift: true });
    editor.apply(MoveRight { shift: true });
    assert_eq!(editor.get_selection_text().as_deref(), Some("one\nt"));
}

/// The gutter has one number column and no marker, and neither can be changed.
/// Hiding it and padding leaves room to paint our own from our own projection,
/// which only works while both put the rows in the same order.
#[test]
fn our_gutter_can_be_painted_over_its_padding() {
    let (baseline, current) = ("one\ngone\ntwo\nold\n", "one\ntwo\nnew\n");
    let mut editor = diffing(baseline, current);
    editor.show_line_numbers(false);
    editor.set_code_folding_enabled(false);
    editor.set_left_code_padding(8);
    let rows = Projection::new(baseline, current).rows;
    let painted: Vec<String> = rows.iter().zip(screen(&editor)).map(paint).collect();
    let expected = [
        "1 1   one",
        "2   - gone",
        "3 2   two",
        "4   - old",
        "  3 + new",
    ];
    assert_eq!(painted[..5], expected);
}

fn paint((row, drawn): (&Row, String)) -> String {
    let number = |line: Option<usize>| line.map_or(" ".to_owned(), |n| (n + 1).to_string());
    let (old, new, marker) = match *row {
        Row::Current { line, old } => (old, Some(line), if old.is_some() { ' ' } else { '+' }),
        Row::Deleted { old, .. } => (Some(old), None, '-'),
        Row::End => (None, None, ' '),
    };
    let text = drawn.get(8..).unwrap_or("");
    format!("{} {} {marker} {text}", number(old), number(new))
}

#[test]
fn a_click_on_a_deleted_line_keeps_the_column_on_the_following_line() {
    let editor = diffing("one\ngone\ntwo", "one\ntwo");
    // The gutter is 9 cells wide, so this is column 2 of the deleted row.
    let position = editor.cursor_from_mouse(11, 1, &AREA);
    assert_eq!(
        position,
        Some(6),
        "line two, column 2: not the line's start"
    );
}

#[test]
fn inserting_and_deleting_keep_other_bytes_exactly() {
    let mut editor = diffing("x\n", "a\r\ne\u{301}\tz");
    insert(&mut editor, "1\r\n2");
    assert_eq!(editor.get_content(), "1\r\n2a\r\ne\u{301}\tz");
    editor.apply(Delete {});
    editor.apply(Undo {});
    editor.apply(Undo {});
    assert_eq!(editor.get_content(), "a\r\ne\u{301}\tz");
}

#[test]
fn a_new_edit_discards_redo() {
    let mut editor = editor("abc");
    insert(&mut editor, "1");
    editor.apply(Undo {});
    insert(&mut editor, "2");
    editor.apply(Redo {});
    assert_eq!(editor.get_content(), "2abc");
}

#[test]
fn every_key_is_an_undo_step_and_only_a_thousand_are_kept() {
    let mut editor = editor("");
    (0..1100).for_each(|_| insert(&mut editor, "q"));
    (0..1100).for_each(|_| editor.apply(Undo {}));
    assert_eq!(editor.get_content().len(), 100);
}

/// An adapter can group edits itself through the public transaction calls.
#[test]
fn edits_between_tx_and_commit_are_one_undo_step() {
    let mut editor = editor("ab");
    let code = editor.code_mut();
    code.tx();
    code.remove(0, 1);
    code.insert(0, "XY");
    code.commit();
    editor.apply(Undo {});
    assert_eq!(editor.get_content(), "ab");
}

/// `Paste` passes the clipboard to `smart_paste`, called here directly.
#[test]
fn paste_reindents_and_drops_the_final_newline() {
    let mut editor = editor("");
    let code = editor.code_mut();
    code.tx();
    code.smart_paste(0, "    a\n        b\n");
    code.commit();
    assert_eq!(editor.get_content(), "a\n  b");
}

#[test]
fn its_key_handler_types_the_letter_of_unbound_ctrl_keys() {
    let mut editor = editor("");
    press(&mut editor, KeyCode::Char('s'), KeyModifiers::CONTROL);
    press(&mut editor, KeyCode::Char('q'), KeyModifiers::CONTROL);
    assert_eq!(editor.get_content(), "sq");
}

#[test]
fn its_key_handler_ignores_delete_home_end_and_paging() {
    let mut editor = editor("abc");
    editor.set_cursor(1);
    for code in [
        KeyCode::Delete,
        KeyCode::Home,
        KeyCode::End,
        KeyCode::PageDown,
    ] {
        press(&mut editor, code, KeyModifiers::NONE);
    }
    assert_eq!(
        (editor.get_content().as_str(), editor.get_cursor()),
        ("abc", 1)
    );
}

#[test]
fn a_click_past_a_crlf_line_lands_inside_the_line_ending() {
    let mut editor = editor("ab\r\ncd\r\n");
    let past_end = editor.cursor_from_mouse(30, 0, &AREA).expect("position");
    editor.set_cursor(past_end);
    insert(&mut editor, "X");
    assert_eq!(editor.get_content(), "ab\rX\ncd\r\n");
}

#[test]
fn enter_writes_a_bare_newline_into_a_crlf_file() {
    let mut editor = editor("ab\r\n");
    editor.apply(InsertNewline {});
    assert_eq!(editor.get_content(), "\nab\r\n");
}

/// A form feed or a lone "\r" starts a new row here but not in our projection,
/// so a painted gutter would number every following row wrongly.
#[test]
fn other_characters_than_newline_also_break_lines() {
    for separator in ['\u{c}', '\r', '\u{2028}'] {
        let source = format!("a{separator}b\n");
        let editor = editor(&source);
        assert_eq!(editor.code_ref().len_lines(), 3, "{separator:?}");
        assert_eq!(Projection::new("", &source).rows.len(), 2);
    }
}

// The scenarios below are findings from the review of our own editor, run
// here so that both sides are judged by the same cases.

/// Review finding 1. Its `Paste` action returns early on an empty clipboard,
/// but the insertion an adapter would use for bracketed paste does not.
#[test]
fn review_1_inserting_nothing_erases_the_selection() {
    let mut editor = editor("abc");
    editor.apply(SelectAll {});
    insert(&mut editor, "");
    assert_eq!(editor.get_content(), "");
}

/// Review finding 8. It handles a selection collapsed to nothing correctly.
#[test]
fn review_8_a_collapsed_selection_does_not_block_backspace() {
    let mut editor = editor("abc");
    editor.apply(MoveRight { shift: true });
    editor.apply(MoveLeft { shift: true });
    editor.set_cursor(1);
    editor.apply(Delete {});
    assert_eq!(editor.get_content(), "bc");
}

/// Review finding 12. Its mouse handler has the same fault ours had.
#[test]
fn review_12_a_drag_from_outside_selects_from_the_old_cursor() {
    let mut editor = editor("abcdef\nghij\n");
    // A press left of the text, as in a neighbouring pane.
    mouse(&mut editor, MouseEventKind::Down(MouseButton::Left), (0, 1));
    mouse(
        &mut editor,
        MouseEventKind::Drag(MouseButton::Left),
        (11, 1),
    );
    assert_eq!(editor.get_selection_text().as_deref(), Some("abcdef\ngh"));
}

fn mouse(editor: &mut Editor, kind: MouseEventKind, (column, row): (u16, u16)) {
    let modifiers = KeyModifiers::NONE;
    let event = MouseEvent {
        kind,
        column,
        row,
        modifiers,
    };
    editor.mouse(event, &AREA).expect("mouse");
}
