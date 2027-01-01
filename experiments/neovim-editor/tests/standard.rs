//! Standard controls, built from Neovim options and mappings.

mod common;

use common::Setup;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers, MouseEventKind};

use KeyCode::{Backspace, Delete, Down, End, Home, Left, PageDown, PageUp, Right, Up};

#[test]
fn typing_inserts_at_once_and_saves() {
    let mut h = Setup::standard("one\ntwo\n").start();
    h.typed("x\n");
    h.press(End);
    h.press(Backspace);
    h.press(Delete);
    assert_eq!(h.saved(), b"x\nontwo\n");
}

#[test]
fn escape_does_not_leave_inserting() {
    let mut h = Setup::standard("ab\n").start();
    h.press(End);
    h.press(KeyCode::Esc);
    h.typed("dd");
    h.ctrl('o');
    h.typed("x");
    assert_eq!(h.text(), "abddx\n");
}

#[test]
fn shift_arrows_select_and_typing_replaces() {
    let mut h = Setup::standard("hello world\n").start();
    (0..5).for_each(|_| h.shift(Right));
    h.typed("bye");
    assert_eq!(h.text(), "bye world\n");
    h.key(Right, KeyModifiers::SHIFT);
    h.press(Backspace);
    h.typed("!");
    assert_eq!(h.text(), "bye!world\n");
}

#[test]
fn an_arrow_ends_the_selection_and_inserting_continues() {
    let mut h = Setup::standard("abcdef\n").start();
    h.shift(Right);
    h.shift(Right);
    h.press(Right);
    h.typed("x");
    assert_eq!(h.text().len(), "abcdefx\n".len());
    assert!(h.text().contains("abc"), "{:?}", h.text());
}

#[test]
fn copy_cut_and_paste() {
    let mut h = Setup::standard("abc\ndef\n").start();
    h.shift(End);
    h.ctrl('c');
    h.press(Right);
    h.press(Down);
    h.press(End);
    h.ctrl('v');
    assert_eq!(h.text(), "abc\ndefabc\n");
    h.press(Home);
    h.shift(Right);
    h.ctrl('x');
    h.press(End);
    h.ctrl('v');
    assert_eq!(h.text(), "abc\nefabcd\n");
}

#[test]
fn select_all_copy_and_paste_over_all_changes_nothing() {
    let text = "first\n\tsecond 雪\n\nlast\n";
    let mut h = Setup::standard(text).start();
    h.ctrl('a');
    h.ctrl('c');
    h.ctrl('a');
    h.ctrl('v');
    assert_eq!(h.saved(), text.as_bytes());
}

/// Unlike most editors: the final newline is not part of any selection.
#[test]
fn select_all_and_delete_keeps_the_final_newline() {
    let mut h = Setup::standard("a\nb\n").start();
    h.ctrl('a');
    h.press(Delete);
    assert_eq!(h.saved(), b"\n");
}

#[test]
fn a_paste_with_nothing_copied_keeps_the_selection() {
    let mut h = Setup::standard("abc\n").start();
    h.ctrl('a');
    h.paste("");
    assert_eq!(h.text(), "abc\n");
    h.ctrl('v');
    assert_eq!(h.saved(), b"abc\n");
}

#[test]
fn undo_returns_the_original_bytes_and_a_new_edit_discards_redo() {
    let text = "one\r\ntwo\r\n";
    let mut h = Setup::standard(text).start();
    h.typed("a");
    h.press(Down);
    h.typed("b\n");
    h.paste("c\rd");
    (0..10).for_each(|_| h.ctrl('z'));
    assert_eq!(h.saved(), text.as_bytes());
    h.ctrl('y');
    assert_ne!(h.text(), text);
    h.ctrl('z');
    h.typed("new");
    let edited = h.text();
    h.ctrl('y');
    assert_eq!(h.text(), edited);
}

#[test]
fn a_terminal_paste_lands_at_the_cursor_exactly() {
    let mut h = Setup::standard("ab\n").start();
    h.press(Right);
    h.paste("\r  x\r\n\ty");
    assert_eq!(h.text(), "a\n  x\n\tyb\n");
    h.ctrl('z');
    assert_eq!(h.text(), "ab\n");
}

#[test]
fn a_terminal_paste_replaces_the_selection() {
    let mut h = Setup::standard("abcd\n").start();
    h.shift(Right);
    h.shift(Right);
    h.paste("XY");
    assert_eq!(h.text(), "XYcd\n");
}

#[test]
fn page_keys_move_and_never_change_the_text() {
    let text: String = (0..100).map(|n| format!("line {n}\n")).collect();
    let mut h = Setup::standard(&text).start();
    h.press(PageDown);
    h.press(PageDown);
    h.typed("*");
    let marked = h.text().lines().position(|line| line.contains('*'));
    assert!(marked.expect("typed") > 20);
    h.press(PageUp);
    h.press(PageUp);
    h.press(Up);
    h.ctrl('z');
    assert_eq!(h.text(), text);
}

#[test]
fn a_click_places_the_cursor_and_a_drag_selects() {
    let mut h = Setup::standard("alpha beta\n").start();
    let (column, row) = h.position("beta");
    h.click((column, row));
    h.typed("_");
    assert_eq!(h.text(), "alpha _beta\n");
    // Not "alpha": the deleted baseline row above holds that too.
    let (column, row) = h.position("alpha _");
    h.drag((column, row), (column + 5, row));
    h.typed("A");
    assert_eq!(h.text(), "A _beta\n");
}

#[test]
fn a_drag_that_starts_outside_the_editor_selects_nothing() {
    let mut h = Setup::standard("abcdef\n").start();
    let (column, row) = h.position("abcdef");
    h.drag((2, row), (column + 3, row));
    h.drag((column, 0), (column + 3, row));
    h.typed("x");
    assert_eq!(h.text(), "xabcdef\n");
}

#[test]
fn the_wheel_scrolls() {
    let text: String = (0..100).map(|n| format!("line {n}\n")).collect();
    let mut h = Setup::standard(&text).start();
    let at = h.position("line 3");
    (0..5).for_each(|_| h.mouse(MouseEventKind::ScrollDown, at));
    assert!(!h.shows("line 3 "));
    assert!(h.shows("line 20"));
}

#[test]
fn alt_letters_do_not_run_vim_commands() {
    let mut h = Setup::standard("abc\n").start();
    for letter in ['x', 'd', 'p', 'u'] {
        h.key(KeyCode::Char(letter), KeyModifiers::ALT);
    }
    assert_eq!(h.text(), "abc\n");
}

#[test]
fn moving_left_and_right_wraps_between_lines() {
    let mut h = Setup::standard("ab\ncd\n").start();
    h.press(Down);
    h.press(Left);
    h.typed("|");
    assert_eq!(h.text(), "ab|\ncd\n");
}

#[test]
fn quit_warns_once_about_unsaved_edits() {
    let mut h = Setup::standard("a\n").start();
    h.typed("b");
    h.ctrl('q');
    h.paste("c");
    h.ctrl('q');
    assert!(!h.app.quit, "the paste was not warned about");
    h.ctrl('q');
    assert!(h.app.quit);
}

#[test]
fn quitting_checks_edits_queued_before_the_host_sees_them() {
    let edits = [
        Event::Key(KeyCode::Char('b').into()),
        Event::Paste("b".to_owned()),
    ];
    for edit in edits {
        let mut h = Setup::standard("a\n").start();
        let quit = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL);
        h.app.on_terminal(edit);
        assert!(!h.app.source.dirty(), "the edit is still in flight");
        h.app.on_terminal(Event::Key(quit));

        assert!(!h.app.quit, "the first quit must check pending input");
        h.settle();
        assert!(!h.app.quit);
        assert_eq!(h.text(), "ba\n");
        assert!(h.app.message.contains("Unsaved edits"));
        h.ctrl('q');
        assert!(h.app.quit);
    }
}

#[test]
fn quit_check_does_not_type_into_a_pending_vim_command() {
    let mut h = Setup::vim("a\n").start();
    h.typed("ib");
    let control = |name| Event::Key(KeyEvent::new(KeyCode::Char(name), KeyModifiers::CONTROL));
    h.app.on_terminal(control('v'));
    h.app.on_terminal(control('q'));

    h.settle();
    assert!(!h.app.quit);
    assert_eq!(h.text(), "ba\n");
}

#[test]
fn f2_switches_controls_with_a_visible_indicator() {
    let mut h = Setup::standard("abc\n").start();
    assert!(h.screen()[0].contains("[STANDARD]"));
    h.press(KeyCode::F(2));
    assert!(h.screen()[0].contains("[VIM NORMAL]"), "{}", h.screen()[0]);
    h.typed("x");
    h.press(KeyCode::F(2));
    h.typed("y");
    assert_eq!(h.text(), "ybc\n");
}

/// Neovim types the name of a key it has no meaning for, such as `<S-Del>`, into
/// the text. No key that an editor would not type with may change anything.
#[test]
fn no_function_or_modified_key_types_its_name() {
    use KeyCode::{BackTab, Char, Enter, Esc, F, Insert, Tab};
    let held = [
        KeyModifiers::NONE,
        KeyModifiers::SHIFT,
        KeyModifiers::CONTROL,
        KeyModifiers::ALT,
        KeyModifiers::SUPER,
        KeyModifiers::CONTROL.union(KeyModifiers::SHIFT),
    ];
    let mut keys = vec![
        Esc, Insert, BackTab, Left, Right, Up, Down, Home, End, PageUp, PageDown,
    ];
    keys.extend((1..=12).map(F));
    let mut h = Setup::standard("abc\ndef\n").start();
    for code in keys {
        for modifiers in held {
            h.key(code, modifiers);
            assert_eq!(h.text(), "abc\ndef\n", "{modifiers:?} {code:?}");
        }
    }
    for code in [Enter, Tab, Backspace, Delete, Char('x')] {
        for modifiers in held {
            h.key(code, modifiers);
            assert!(
                !h.text().contains('<'),
                "{modifiers:?} {code:?}: {:?}",
                h.text()
            );
        }
    }
}
