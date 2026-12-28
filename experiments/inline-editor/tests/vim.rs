//! The optional Vim subset, with hand-written expected bytes.

mod common;

use common::Harness;
use ratatui::crossterm::event::KeyCode;

fn vim(name: &str, baseline: &str, current: &str) -> Harness {
    let mut h = Harness::new(name, baseline, current);
    h.press(KeyCode::F(2));
    h
}

#[test]
fn standard_is_the_default_and_the_mode_is_shown() {
    let mut h = Harness::new("mode", "a\n", "a\n");
    assert!(h.screen().contains("[STANDARD]"));
    h.press(KeyCode::F(2));
    assert!(h.screen().contains("[VIM NORMAL]"));
    h.typed("i");
    assert!(h.screen().contains("[VIM INSERT]"));
    h.press(KeyCode::Esc);
    h.typed("v");
    assert!(h.screen().contains("[VIM VISUAL]"));
}

#[test]
fn dd_and_p_around_a_deleted_row() {
    let mut h = vim("dd", "one\ngone\ntwo\n", "one\ntwo\n");
    h.typed("ddp");
    assert_eq!(h.saved_bytes(), b"two\none\n");
    h.typed("uu");
    assert_eq!(h.saved_bytes(), b"one\ntwo\n");
}

#[test]
fn line_commands_keep_a_missing_final_newline_missing() {
    let mut h = vim("dd-eof", "", "a\nb");
    h.typed("jdd");
    assert_eq!(h.text(), "a");
    h.typed("uyyp");
    assert_eq!(h.text(), "a\nb\nb");
    h.typed("uggP");
    assert_eq!(h.saved_bytes(), b"b\na\nb");
}

#[test]
fn visual_selection_across_a_deleted_row_is_inclusive() {
    let mut h = vim("visual", "one\ngone\ntwo\n", "one\ntwo\n");
    h.typed("lvjy");
    assert_eq!(h.clipboard(), "ne\ntw");
    h.typed("vjd");
    assert_eq!(h.saved_bytes(), b"oo\n");
}

#[test]
fn an_insert_session_is_one_undo_step() {
    let mut h = vim("session", "x\n", "x\n");
    h.typed("A yz");
    h.press(KeyCode::Enter);
    h.paste("pasted");
    h.typed("!");
    h.press(KeyCode::Esc);
    assert_eq!(h.text(), "x yz\npasted!\n");
    h.typed("u");
    assert_eq!(h.text(), "x\n");
    h.ctrl('r');
    assert_eq!(h.saved_bytes(), b"x yz\npasted!\n");
}

#[test]
fn open_line_below_and_above() {
    let mut h = vim("open", "", "b\n");
    h.typed("oc");
    h.press(KeyCode::Esc);
    h.typed("ggOa");
    h.press(KeyCode::Esc);
    assert_eq!(h.saved_bytes(), b"a\nb\nc\n");
}

#[test]
fn motions_and_x_stay_on_characters() {
    let mut h = vim("motions", "", "ab cd\nef\n");
    h.typed("$x");
    assert_eq!(h.text(), "ab c\nef\n");
    h.typed("0wxG");
    assert_eq!(h.text(), "ab \nef\n");
    h.typed("kkllllx");
    assert_eq!(h.text(), "ab\nef\n");
}

#[test]
fn a_key_that_changes_nothing_does_not_merge_undo_steps() {
    let mut h = vim("noop", "", "one\ntwo\n");
    h.typed("ddi");
    h.press(KeyCode::Backspace);
    h.typed("X");
    h.press(KeyCode::Esc);
    h.typed("u");
    assert_eq!(h.saved_bytes(), b"two\n");
}

#[test]
fn visual_highlight_includes_the_cursor_and_paste_replaces_it() {
    let mut h = vim("inclusive", "", "abcd\n");
    h.typed("vl");
    assert_eq!(h.app.editor.highlighted(), Some(0..2));
    h.paste("Z");
    assert_eq!(h.saved_bytes(), b"Zcd\n");
    assert!(h.screen().contains("[VIM NORMAL]"));
}

#[test]
fn linewise_commands_on_empty_and_trailing_rows() {
    let mut h = vim("rows", "", "a\n");
    // There is no line below: j stays, so dd and p act on the one line.
    h.typed("jddp");
    assert_eq!(h.saved_bytes(), b"a\n");
    let mut empty = vim("rows-empty", "", "x");
    empty.typed("ddp");
    assert_eq!(empty.saved_bytes(), b"x");
}
