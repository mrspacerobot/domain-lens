//! Editing through the same events the terminal sends. Every expected byte
//! string is written by hand.

mod common;

use common::Harness;
use ratatui::crossterm::event::{KeyCode, KeyModifiers, MouseEventKind};

const BASE: &str = "one\ngone\ntwo\nthree\n";
const NOW: &str = "one\ntwo\nthree\n";

#[test]
fn insert_replace_and_delete_lines_save_only_current_source() {
    let mut h = Harness::new("lines", BASE, NOW);
    h.press(KeyCode::End);
    h.press(KeyCode::Enter);
    h.typed("new");
    assert_eq!(h.text(), "one\nnew\ntwo\nthree\n");
    h.press(KeyCode::Down);
    h.press(KeyCode::Home);
    h.shift(KeyCode::End);
    h.typed("2");
    h.press(KeyCode::Down);
    h.press(KeyCode::Home);
    h.shift(KeyCode::Down);
    h.press(KeyCode::Delete);
    assert_eq!(h.saved_bytes(), b"one\nnew\n2\n");
    assert!(h.screen().contains("- gone"), "the baseline is still shown");
}

#[test]
fn copy_and_cut_across_a_deleted_row_take_only_current_source() {
    let mut h = Harness::new("copy", BASE, NOW);
    h.shift(KeyCode::Down);
    h.shift(KeyCode::End);
    h.ctrl('c');
    assert_eq!(h.clipboard(), "one\ntwo");
    h.ctrl('x');
    assert_eq!(h.clipboard(), "one\ntwo");
    assert_eq!(h.saved_bytes(), b"\nthree\n");
}

#[test]
fn select_all_copies_the_current_text_exactly() {
    let mut h = Harness::new("all", BASE, NOW);
    h.ctrl('a');
    h.ctrl('c');
    assert_eq!(h.clipboard(), "one\ntwo\nthree\n");
}

#[test]
fn paste_over_a_selection_across_a_deleted_row() {
    let mut h = Harness::new("over", BASE, NOW);
    h.press(KeyCode::Right);
    h.shift(KeyCode::Down);
    h.paste("A\r\nB\rC\nD");
    assert_eq!(h.saved_bytes(), b"oA\nB\nC\nDwo\nthree\n");
}

#[test]
fn paste_lands_exactly_at_the_cursor_including_a_leading_newline() {
    let mut h = Harness::new("at", "abcdef\n", "abcdef\n");
    h.press(KeyCode::Right);
    h.press(KeyCode::Right);
    h.paste("\rZ");
    assert_eq!(h.saved_bytes(), b"ab\nZcdef\n");
}

#[test]
fn internal_clipboard_paste_and_one_undo() {
    let mut h = Harness::new("internal", BASE, NOW);
    h.shift(KeyCode::End);
    h.ctrl('c');
    h.press(KeyCode::Down);
    h.press(KeyCode::Home);
    h.ctrl('v');
    assert_eq!(h.text(), "one\nonetwo\nthree\n");
    h.ctrl('z');
    assert_eq!(h.text(), NOW);
}

#[test]
fn clicking_a_deleted_row_goes_to_the_boundary_before_the_next_line() {
    let mut h = Harness::new("click", BASE, NOW);
    let on_deleted_row = h.cell(2, 1);
    h.click(on_deleted_row);
    h.typed(">");
    assert_eq!(h.text(), "one\n>two\nthree\n");
}

#[test]
fn a_drag_across_a_deleted_row_selects_current_source_only() {
    let mut h = Harness::new("drag", BASE, NOW);
    let (from, to) = (h.cell(1, 0), h.cell(2, 2));
    h.click(from);
    h.drag(to);
    h.ctrl('c');
    assert_eq!(h.clipboard(), "ne\ntw");
}

#[test]
fn a_click_past_the_end_of_a_line_and_in_the_gutter() {
    let mut h = Harness::new("edges", BASE, NOW);
    let past_end = h.cell(30, 2);
    h.click(past_end);
    h.typed("!");
    let gutter = (h.app.view.gutter_x, h.cell(0, 2).1);
    h.click(gutter);
    h.typed("?");
    assert_eq!(h.text(), "one\n?two!\nthree\n");
}

#[test]
fn undo_returns_the_exact_original_bytes_and_redo_returns_the_edit() {
    let original = "a\r\nb\u{301}\r\n\tc  \r\nlast without newline";
    let mut h = Harness::new("undo", "a\r\nx\r\n", original);
    h.press(KeyCode::Down);
    h.press(KeyCode::End);
    h.typed("typed words");
    h.press(KeyCode::Enter);
    h.paste("p\nq");
    h.press(KeyCode::Backspace);
    h.ctrl('a');
    h.ctrl('x');
    assert_eq!(h.text(), "");
    (0..20).for_each(|_| h.ctrl('z'));
    assert_eq!(h.saved_bytes(), original.as_bytes());
    assert!(!h.app.dirty());
    (0..20).for_each(|_| h.ctrl('y'));
    assert_eq!(h.saved_bytes(), b"");
}

#[test]
fn a_new_edit_discards_redo() {
    let mut h = Harness::new("redo", "abc\n", "abc\n");
    h.typed("1");
    h.ctrl('z');
    h.typed("2");
    h.ctrl('y');
    assert_eq!(h.text(), "2abc\n");
}

#[test]
fn typing_stays_fully_undoable_beyond_a_hundred_keys() {
    let mut h = Harness::new("long-undo", "", "");
    (0..150).for_each(|_| {
        h.typed("q");
        h.press(KeyCode::Left);
        h.press(KeyCode::Right);
    });
    (0..150).for_each(|_| h.ctrl('z'));
    assert_eq!(h.text(), "");
}

#[test]
fn crlf_files_keep_crlf_and_typed_newlines_match() {
    let mut h = Harness::new("crlf", "a\r\nb\r\n", "a\r\nb\r\n");
    h.press(KeyCode::End);
    h.press(KeyCode::Enter);
    h.paste("c\nd");
    assert_eq!(h.saved_bytes(), b"a\r\nc\r\nd\r\nb\r\n");
    h.press(KeyCode::Home);
    h.press(KeyCode::Backspace);
    assert_eq!(h.text(), "a\r\ncd\r\nb\r\n");
}

#[test]
fn a_missing_final_newline_is_neither_added_nor_hidden() {
    let mut h = Harness::new("eof", "a\nb\n", "a\nb");
    h.press(KeyCode::Down);
    h.press(KeyCode::End);
    h.typed("!");
    assert_eq!(h.saved_bytes(), b"a\nb!");
    assert!(h.screen().contains("no newline at end"));
}

#[test]
fn wide_and_combining_characters_move_and_delete_as_one() {
    let mut h = Harness::new("unicode", "", "雪e\u{301}x\n\u{1F3BF}ab\n");
    h.press(KeyCode::Right);
    h.press(KeyCode::Right);
    h.press(KeyCode::Backspace);
    assert_eq!(h.text(), "雪x\n\u{1F3BF}ab\n");
    h.press(KeyCode::Down);
    h.typed("|");
    // Column 2 is after the two-cell emoji, not after its second byte.
    assert_eq!(h.saved_bytes(), "雪x\n\u{1F3BF}|ab\n".as_bytes());
}

#[test]
fn a_click_on_either_half_of_a_wide_character_lands_before_it() {
    let mut h = Harness::new("wide-click", "", "a雪b\n");
    let second_half = h.cell(2, 0);
    h.click(second_half);
    h.typed("|");
    assert_eq!(h.text(), "a|雪b\n");
}

#[test]
fn empty_baseline_and_empty_current() {
    let mut added = Harness::new("no-base", "", "");
    added.typed("hi");
    assert_eq!(added.saved_bytes(), b"hi");
    let mut emptied = Harness::new("no-current", "old 1\nold 2\n", "");
    emptied.click(emptied.cell(0, 0));
    emptied.typed("n");
    assert_eq!(emptied.saved_bytes(), b"n");
}

fn long_block() -> (String, &'static str) {
    let block: String = (0..100).map(|n| format!("gone {n}\n")).collect();
    (format!("{block}kept\n"), "kept\n")
}

#[test]
fn the_keyboard_can_page_through_a_long_deleted_block() {
    let (base, now) = long_block();
    let mut h = Harness::new("page", &base, now);
    assert!(
        h.screen().contains("kept"),
        "the cursor's line is shown first"
    );
    (0..5).for_each(|_| h.press(KeyCode::PageUp));
    assert!(h.screen().contains("- gone 0"));
    h.press(KeyCode::PageDown);
    assert!(h.screen().contains("- gone 30"));
    (0..5).for_each(|_| h.press(KeyCode::PageDown));
    assert!(h.screen().contains("kept"));
    assert_eq!(h.saved_bytes(), b"kept\n");
}

#[test]
fn the_wheel_and_ctrl_arrows_scroll_without_moving_the_cursor() {
    let (base, now) = long_block();
    let mut h = Harness::new("wheel", &base, now);
    let cursor = h.app.editor.buffer.cursor();
    (0..40).for_each(|_| h.mouse(MouseEventKind::ScrollUp, (40, 5)));
    assert!(h.screen().contains("- gone 0"));
    h.key(KeyCode::Down, KeyModifiers::CONTROL);
    assert!(!h.screen().contains("- gone 0\n"));
    assert_eq!(h.app.editor.buffer.cursor(), cursor);
}

#[test]
fn long_lines_scroll_sideways_and_clicks_follow() {
    let line = format!("{}END\n", "x".repeat(200));
    let mut h = Harness::new("sideways", "", &line);
    h.press(KeyCode::End);
    assert!(h.screen().contains("END"));
    let left = h.app.view.left;
    let visible_x = h.cell(0, 0);
    h.click(visible_x);
    assert_eq!(h.app.editor.buffer.cursor(), left);
}

#[test]
fn control_characters_are_shown_but_not_sent_to_the_terminal() {
    let mut h = Harness::new("escape", "", "a\u{1b}[2Jb\n");
    assert!(h.screen().contains("a\u{fffd}[2Jb"));
    assert_eq!(h.saved_bytes(), b"a\x1b[2Jb\n");
}

#[test]
fn quitting_with_unsaved_edits_needs_a_second_press() {
    let mut h = Harness::new("quit", "a\n", "a\n");
    h.typed("z");
    h.ctrl('q');
    assert!(!h.app.quit);
    h.ctrl('q');
    assert!(h.app.quit);
}

#[test]
fn enter_and_delete_are_their_own_undo_steps() {
    let mut h = Harness::new("steps", "", "z\n");
    h.typed("ab");
    h.press(KeyCode::Enter);
    h.typed("cd");
    h.press(KeyCode::Delete);
    assert_eq!(h.text(), "ab\ncd\n");
    let expected = ["ab\ncdz\n", "ab\nz\n", "abz\n", "z\n"];
    for text in expected {
        h.ctrl('z');
        assert_eq!(h.text(), text);
    }
}

#[test]
fn a_click_on_a_deleted_row_does_not_move_the_view() {
    let (base, now) = long_block();
    let mut h = Harness::new("stay", &base, now);
    (0..40).for_each(|_| h.mouse(MouseEventKind::ScrollUp, (40, 5)));
    let row = h.cell(0, 3);
    h.click(row);
    assert!(h.screen().contains("- gone 0"));
    h.typed("!");
    assert_eq!(h.text(), "!kept\n");
    assert!(
        h.screen().contains("+ !kept"),
        "typing scrolls back to the cursor"
    );
}

#[test]
fn tiny_terminals_do_not_panic() {
    for (index, size) in [(1, 1), (10, 3), (24, 2), (30, 5), (36, 4)]
        .into_iter()
        .enumerate()
    {
        let name = format!("tiny{index}");
        let mut h = Harness::sized(&name, ("old\n", "a long line without newline"), size);
        h.press(KeyCode::End);
        h.press(KeyCode::PageDown);
        h.click((0, 0));
    }
}
