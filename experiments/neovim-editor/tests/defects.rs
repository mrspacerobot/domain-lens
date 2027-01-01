//! The scenarios of the 21 defects found in our own editor, numbered as in its
//! reviews, run against Neovim. The terminal ones (7 and the second review's
//! watcher fault) are in pty/pty_pass.py, and the empty paste, the quit warning
//! and the outside drag (1, 2, 12) are in standard.rs.

mod common;

use common::{Harness, Setup};
use neovim_editor::app::Controls;
use neovim_editor::fixture::Fixture;
use ratatui::crossterm::event::{KeyCode, KeyModifiers, MouseEventKind};

use KeyCode::{Backspace, Delete, Down, End, PageDown, Right};

fn numbered(count: usize) -> String {
    (0..count).map(|n| format!("line {n}\n")).collect()
}

fn cursor_line(h: &mut Harness) -> String {
    let line = h.lua("return vim.api.nvim_get_current_line()");
    line.as_str().expect("a line").to_owned()
}

/// Neovim's own behaviour, unlike ours: the selection is deleted even when the
/// register is empty. `u` brings it back.
#[test]
fn d01_vim_visual_p_with_an_empty_register_deletes_the_selection() {
    let mut h = Setup::vim("abc\n").start();
    h.typed("vlp");
    assert_eq!(h.text(), "c\n");
    h.typed("u");
    assert_eq!(h.text(), "abc\n");
}

/// In Vim controls these are Vim's commands now; in standard controls they must
/// do nothing.
#[test]
fn d03_unbound_ctrl_letters_do_not_change_the_text() {
    let mut h = Setup::standard("one two\nthree\n").start();
    h.press(End);
    for letter in "bdefgklnoprtuw".chars() {
        h.ctrl(letter);
    }
    h.typed("!");
    assert_eq!(h.text(), "one two!\nthree\n");
}

#[test]
fn d04_switching_controls_drops_a_pending_command() {
    let mut h = Setup::vim("one\ntwo\n").start();
    h.typed("d");
    h.press(KeyCode::F(2));
    h.press(KeyCode::F(2));
    h.typed("d");
    assert_eq!(h.text(), "one\ntwo\n");
}

#[test]
fn d05_shift_paging_in_vim_normal_mode_does_not_select() {
    let text = numbered(60);
    let mut h = Setup::vim(&text).start();
    h.shift(PageDown);
    assert_eq!(h.app.grid.mode, "normal");
    h.typed("x");
    assert_eq!(h.text().len(), text.len() - 1);
}

#[test]
fn d06_capital_g_goes_to_the_last_line() {
    let mut h = Setup::vim("a\n").start();
    h.typed("Gob\x1b");
    assert_eq!(h.text(), "a\nb\n");
    let mut h = Setup::vim("a\r\nb\r\n").start();
    h.typed("Gdd");
    assert_eq!(h.text(), "a\r\n");
}

#[test]
fn d06_no_key_takes_normal_mode_past_the_last_line() {
    for go in [
        |h: &mut Harness| h.typed("j"),
        |h: &mut Harness| h.press(Down),
        |h: &mut Harness| h.press(PageDown),
    ] {
        let mut h = Setup::vim("a\n").start();
        go(&mut h);
        h.typed("ob\x1b");
        assert_eq!(h.text(), "a\nb\n");
    }
}

#[test]
fn d08_a_selection_collapsed_to_nothing_does_not_block_deleting() {
    let mut h = Setup::standard("abc\n").start();
    h.shift(Right);
    h.shift(KeyCode::Left);
    h.press(Delete);
    assert_eq!(h.text(), "bc\n");
    h.press(Right);
    h.shift(Right);
    h.shift(KeyCode::Left);
    h.press(Backspace);
    assert_eq!(h.text(), "c\n");
}

#[test]
fn d08_typing_after_a_selection_shrunk_to_nothing_replaces_nothing() {
    let mut h = Setup::standard("abc\n").start();
    h.shift(Right);
    h.shift(KeyCode::Left);
    h.typed("x");
    h.press(End);
    h.shift(Right);
    h.typed("y");
    assert_eq!(h.text(), "xabcy\n");
}

#[test]
fn d09_page_down_never_moves_the_cursor_up() {
    let text = numbered(100);
    let mut h = Setup::standard(&text).sized((140, 40)).start();
    (0..37).for_each(|_| h.press(Down));
    let mut last = 37;
    for _ in 0..6 {
        h.press(PageDown);
        let line = cursor_line(&mut h);
        let number: usize = line.trim_start_matches("line ").parse().expect("number");
        assert!(number >= last, "{number} after {last}");
        last = number;
    }
}

#[test]
fn d10_dd_then_p_keeps_the_line_ending() {
    for text in ["x\n", "x\r\n", "x", "a\nb\r\n"] {
        let mut h = Setup::vim(text).start();
        h.typed("ddp");
        if text == "a\nb\r\n" {
            assert_eq!(h.text(), "b\r\na\n", "each line keeps its own ending");
            h.typed("ggddp");
        } else {
            // As in Vim, the line lands below the emptied buffer's blank line.
            h.typed("ggdd");
        }
        assert_eq!(h.saved(), text.as_bytes(), "{text:?}");
    }
}

#[test]
fn d10_an_emptied_crlf_file_still_uses_crlf() {
    let mut h = Setup::standard("x\r\n").start();
    h.ctrl('a');
    h.press(Delete);
    h.typed("y\n");
    assert_eq!(h.saved(), b"y\r\n\r\n");
}

#[test]
fn d11_and_d13_put_is_vims_own() {
    let mut h = Setup::vim("abc\n").start();
    h.typed("vypp");
    assert_eq!(h.text(), "aaabc\n");
    let mut h = Setup::vim("abcd\n").start();
    h.typed("vylvp");
    assert_eq!(h.text(), "aacd\n");
}

#[test]
fn s1_a_motion_past_the_last_line_stays_on_its_last_character() {
    let mut h = Setup::vim("foo bar\n").start();
    h.typed("wwx");
    assert_eq!(h.text(), "foo ba\n");
}

#[test]
fn s2_paging_without_shift_drops_the_selection_and_ends_the_undo_step() {
    let mut h = Setup::standard("one\ntwo\n").start();
    h.ctrl('a');
    h.press(PageDown);
    h.typed("x");
    assert!(h.text().contains("one\n"), "{:?}", h.text());
    let mut h = Setup::standard("\n").start();
    h.typed("a");
    h.press(PageDown);
    h.typed("b");
    h.ctrl('z');
    assert_eq!(h.text(), "a\n");
}

#[test]
fn s3_a_terminal_paste_leaves_vim_on_a_real_line() {
    for keys in ["", "v"] {
        let mut h = Setup::vim("a\n").start();
        h.typed(keys);
        h.press(End);
        h.paste("b\n");
        h.typed("\x1b");
        let line = h.lua("return vim.fn.line('.') <= vim.fn.line('$')");
        assert_eq!(line.as_bool(), Some(true), "{keys:?}");
    }
}

#[test]
fn s4_resizing_and_pointer_movement_keep_a_pending_command() {
    let mut h = Setup::vim("one\ntwo\n").start();
    h.typed("d");
    h.send(ratatui::crossterm::event::Event::Resize(80, 24));
    h.key(KeyCode::Null, KeyModifiers::NONE);
    h.typed("d");
    assert_eq!(h.text(), "two\n");
}

#[test]
fn s6_cleanup_removes_a_half_saved_file_and_a_late_save_puts_nothing_back() {
    let scratch = common::Scratch::new();
    let copy = Fixture::create(&scratch.0, "file.py", b"old").expect("fixture");
    std::fs::write(
        copy.path().ancestors().nth(2).unwrap().join("save.tmp"),
        "new",
    )
    .expect("staged");
    copy.cleanup().remove();
    assert_eq!(scratch.entries(), 0);
    assert!(copy.save(b"later").is_err());
}

/// Not one of the 21: a fault in Neovim 0.13.0 found by tests/random.rs. The
/// buffer can end up with a split character; it must not reach the file.
#[test]
fn a_character_neovim_splits_is_never_saved() {
    let mut h = Setup::vim("é\n").start();
    h.typed("v$");
    h.press(KeyCode::Home);
    h.typed("AV\x1b:w\n");
    assert_eq!(h.file(), "é\n".as_bytes());
    assert!(h.app.message.contains("Not saved"), "{}", h.app.message);
    h.typed("u:w\n");
    assert_eq!(h.file(), "é\n".as_bytes());
    assert!(!h.app.source.dirty());
}

/// Found by tests/random.rs: typing after the cursor was moved by a mapping was
/// missing from undo.
#[test]
fn typing_after_any_cursor_movement_can_be_undone() {
    let text = numbered(60);
    let baseline = format!("{}{text}", numbered(40).replace("line", "gone"));
    let ways: [fn(&mut Harness); 5] = [
        |h| h.press(PageDown),
        |h| (0..30).for_each(|_| h.ctrl_key(Down)),
        |h| h.press(KeyCode::F(4)),
        |h| h.mouse(MouseEventKind::ScrollDown, (60, 5)),
        |h| h.click((60, 8)),
    ];
    for (number, go) in ways.into_iter().enumerate() {
        let mut h = Setup::standard(&text).against(&baseline).start();
        h.typed("a");
        go(&mut h);
        h.typed("b");
        (0..5).for_each(|_| h.ctrl('z'));
        assert_eq!(h.text(), text, "way {number}");
    }
}

/// A Neovim 0.13.0 fault that the host works around: after a click on the
/// status column, typing could not be undone.
#[test]
fn typing_after_a_click_on_the_line_numbers_can_be_undone() {
    for setup in [Setup::standard("1\n2\n3\n"), Setup::vim("1\n2\n3\n")] {
        let mut h = setup.against("1\ngone\n2\n3\n").start();
        let vim = h.app.controls == Controls::Vim;
        if vim {
            h.typed("i");
        }
        h.typed("a");
        // The gutter of a current line, then of a deleted one.
        for gutter in ["3 2", "2   -"] {
            let at = h.position(gutter);
            h.click(at);
            h.typed("b");
        }
        match vim {
            true => h.typed("\x1buuuuu"),
            false => (0..5).for_each(|_| h.ctrl('z')),
        }
        assert_eq!(h.text(), "1\n2\n3\n");
    }
}

/// Found by tests/random.rs: after every line was deleted the host's copy, which
/// decides what is unsaved and what is recovered, was a line short.
#[test]
fn the_hosts_copy_follows_the_buffer_after_every_line_is_deleted() {
    let mut h = Setup::vim("a\nb\n").start();
    h.typed("ggdGP");
    assert_eq!(h.text(), "a\nb\n\n");
    let lines = h.lua("return vim.api.nvim_buf_line_count(0)");
    assert_eq!(lines.as_u64(), Some(3));
}

#[test]
fn fixture_file_names_do_not_collide_with_editor_files() {
    let scratch = common::Scratch::new();
    for name in ["save.tmp", "nvim-home", "source", "unsaved-edits"] {
        let mut copy = Fixture::create(&scratch.0, name, b"old").expect("fixture");
        copy.save(b"new").expect("save");
        let recovered = copy.recover(b"unsaved").expect("recovery");
        assert_eq!(std::fs::read(copy.path()).unwrap(), b"new");
        assert_eq!(std::fs::read(recovered).unwrap(), b"unsaved");
    }
}
