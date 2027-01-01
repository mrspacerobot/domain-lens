//! One test or more for each finding of the DL-03 code review, numbered as in
//! the review. Finding 7, the terminal hangup, is in pty/pty_pass.py.

mod common;

use common::Harness;
use inline_editor::fixture::Fixture;
use ratatui::crossterm::event::{Event, KeyCode, KeyModifiers};
use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

fn vim(name: &str, current: &str) -> Harness {
    let mut h = Harness::new(name, "", current);
    h.press(KeyCode::F(2));
    h
}

fn numbered(count: usize) -> String {
    let lines: Vec<String> = (0..count).map(|n| format!("line {n}")).collect();
    lines.join("\n")
}

#[test]
fn r1_an_empty_paste_keeps_the_selection() {
    let mut h = Harness::new("r1", "", "abc\n");
    h.ctrl('a');
    h.ctrl('v');
    h.paste("");
    assert_eq!(h.saved_bytes(), b"abc\n");
}

#[test]
fn r1_vim_visual_p_with_nothing_to_put_keeps_the_text() {
    let mut h = vim("r1-vim", "abc\n");
    h.typed("vlp");
    assert_eq!(h.saved_bytes(), b"abc\n");
}

#[test]
fn r2_a_paste_after_the_quit_warning_needs_a_new_warning() {
    let mut h = Harness::new("r2", "", "a\n");
    h.typed("b");
    h.ctrl('q');
    h.paste("pasted");
    h.ctrl('q');
    assert!(!h.app.quit, "the pasted text was never warned about");
    h.ctrl('q');
    assert!(h.app.quit);
}

#[test]
fn r3_ctrl_and_alt_letters_are_not_vim_commands() {
    let mut h = vim("r3", "one\ntwo\n");
    h.typed("v");
    h.ctrl('d');
    h.ctrl('x');
    h.key(KeyCode::Char('d'), KeyModifiers::ALT);
    h.press(KeyCode::Esc);
    h.typed("d");
    h.ctrl('d');
    h.ctrl('p');
    h.ctrl('o');
    assert_eq!(h.saved_bytes(), b"one\ntwo\n");
    assert!(h.screen().contains("[VIM NORMAL]"));
}

#[test]
fn r4_a_pending_command_is_dropped_by_anything_else() {
    let text = numbered(60);
    let interruptions: [fn(&mut Harness); 5] = [
        |h| h.press(KeyCode::PageDown),
        |h| h.key(KeyCode::Down, KeyModifiers::CONTROL),
        |h| h.ctrl('s'),
        |h| h.paste(""),
        |h| h.mouse(MouseEventKind::ScrollDown, (40, 5)),
    ];
    for (index, interrupt) in interruptions.into_iter().enumerate() {
        let mut h = vim(&format!("r4-{index}"), &text);
        h.typed("d");
        interrupt(&mut h);
        h.typed("d");
        assert_eq!(h.text(), text, "interruption {index}");
    }
}

#[test]
fn r5_shift_paging_in_vim_normal_mode_does_not_select() {
    let text = numbered(60);
    let mut h = vim("r5", &text);
    h.shift(KeyCode::PageDown);
    assert_eq!(h.app.editor.buffer.selection(), None);
    h.typed("x");
    assert_eq!(h.text().len(), text.len() - 1);
}

#[test]
fn r6_capital_g_goes_to_the_last_line() {
    let mut h = vim("r6", "a\n");
    h.typed("Gob");
    h.press(KeyCode::Esc);
    assert_eq!(h.saved_bytes(), b"a\nb\n");
    let mut h = vim("r6-dd", "a\r\nb\r\n");
    h.typed("Gdd");
    assert_eq!(h.saved_bytes(), b"a\r\n");
}

/// The same place, reached without G.
#[test]
fn r6_normal_mode_never_rests_after_the_last_newline() {
    let ways: [fn(&mut Harness); 3] = [
        |h| h.typed("j"),
        |h| h.press(KeyCode::Down),
        |h| h.press(KeyCode::PageDown),
    ];
    for (index, go) in ways.into_iter().enumerate() {
        let mut h = vim(&format!("r6-way{index}"), "a\n");
        go(&mut h);
        h.typed("ob");
        assert_eq!(h.text(), "a\nb\n", "way {index}");
    }
}

#[test]
fn r8_a_selection_collapsed_to_nothing_does_not_block_deleting() {
    let mut h = Harness::new("r8", "", "abc");
    h.shift(KeyCode::Right);
    h.shift(KeyCode::Left);
    h.press(KeyCode::Delete);
    assert_eq!(h.text(), "bc");
    h.press(KeyCode::Right);
    h.shift(KeyCode::Right);
    h.shift(KeyCode::Left);
    h.press(KeyCode::Backspace);
    assert_eq!(h.text(), "c");
}

#[test]
fn r9_page_down_never_moves_the_cursor_up() {
    let text = numbered(45);
    let mut h = Harness::sized("r9", ("", &text), (140, 40));
    (0..37).for_each(|_| h.press(KeyCode::Down));
    h.press(KeyCode::PageDown);
    assert_eq!(&h.text()[h.app.editor.buffer.cursor()..], "line 44");
}

#[test]
fn r9_page_keys_never_move_against_their_direction() {
    let text = numbered(100);
    let mut h = Harness::sized("r9-wheel", ("", &text), (140, 40));
    (0..50).for_each(|_| h.press(KeyCode::Down));
    let cursor = h.app.editor.buffer.cursor();
    (0..40).for_each(|_| h.mouse(MouseEventKind::ScrollUp, (40, 5)));
    h.press(KeyCode::PageDown);
    assert!(h.app.editor.buffer.cursor() >= cursor);
}

#[test]
fn r10_dd_then_p_keeps_the_line_ending() {
    for (index, text) in ["x\n", "x\r\n", "x", "a\nb\r\n"].into_iter().enumerate() {
        let mut h = vim(&format!("r10-{index}"), text);
        h.typed("ddp");
        if text.starts_with('a') {
            h.typed("ggddp");
            assert_eq!(h.text(), "a\nb\r\n", "each line keeps its own ending");
        } else {
            assert_eq!(h.saved_bytes(), text.as_bytes());
        }
    }
}

#[test]
fn r10_an_emptied_crlf_file_still_uses_crlf() {
    let mut h = Harness::new("r10-crlf", "", "x\r\n");
    h.ctrl('a');
    h.press(KeyCode::Delete);
    h.typed("y");
    h.press(KeyCode::Enter);
    assert_eq!(h.saved_bytes(), b"y\r\n");
}

#[test]
fn r11_repeated_characterwise_put_matches_vim() {
    let mut h = vim("r11", "abc");
    h.typed("vypp");
    assert_eq!(h.text(), "aaabc");
    let mut h = vim("r11-before", "abc");
    h.typed("vlyPP");
    assert_eq!(h.text(), "aabbabc");
    let mut h = vim("r11-lines", "ab\ncd");
    h.typed("vjypp");
    // Over more than one line, Vim leaves the cursor where the put began.
    assert_eq!(h.text(), "aaab\ncb\ncb\ncd");
}

#[test]
fn r12_a_drag_that_starts_outside_the_source_selects_nothing() {
    for (index, start) in [(2, 3), (40, 0)].into_iter().enumerate() {
        let mut h = Harness::new(&format!("r12-{index}"), "", "abcdef\nghij\n");
        h.click(start);
        let inside = h.cell(2, 1);
        h.drag(inside);
        assert_eq!(h.app.editor.buffer.selection(), None, "from {start:?}");
    }
}

/// Not in the review; found while fixing finding 1.
#[test]
fn r13_vim_visual_p_replaces_only_what_is_highlighted() {
    let mut h = vim("r13", "abcd");
    h.typed("vylvp");
    assert_eq!(h.text(), "aacd");
}

// The second review, of the fixes for the first.

#[test]
fn s1_a_motion_past_the_last_line_stays_on_its_last_character() {
    let mut h = vim("s1-w", "foo bar\n");
    h.typed("wwx");
    assert_eq!(h.text(), "foo ba\n");
    let ways: [fn(&mut Harness); 4] = [
        |h| h.typed("w"),
        |h| h.ctrl_key(KeyCode::Right),
        |h| h.ctrl_key(KeyCode::End),
        |h| (0..4).for_each(|_| h.press(KeyCode::Right)),
    ];
    for (index, go) in ways.into_iter().enumerate() {
        let mut h = vim(&format!("s1-{index}"), "foo bar\n");
        h.typed("wv");
        go(&mut h);
        h.typed("d");
        assert_eq!(h.text(), "foo \n", "visual, way {index}");
    }
}

#[test]
fn s2_paging_without_shift_always_drops_the_selection() {
    let mut h = Harness::new("s2", "", "one\ntwo\n");
    h.ctrl('a');
    h.press(KeyCode::PageDown);
    assert_eq!(h.app.editor.buffer.selection(), None);
    h.typed("x");
    assert_eq!(h.text(), "one\ntwo\nx");
}

#[test]
fn s2_paging_ends_the_typing_step() {
    let mut h = Harness::new("s2-undo", "", "");
    h.typed("a");
    h.press(KeyCode::PageDown);
    h.typed("b");
    h.ctrl('z');
    assert_eq!(h.text(), "a");
}

#[test]
fn s3_a_terminal_paste_never_leaves_vim_after_the_last_newline() {
    for (name, keys) in [("s3-normal", ""), ("s3-visual", "v")] {
        let mut h = vim(name, "a\n");
        h.typed(keys);
        h.press(KeyCode::End);
        h.paste("b\n");
        let length = h.text().len();
        assert!(h.app.editor.buffer.cursor() < length, "{name}");
    }
}

#[test]
fn s4_a_pending_command_is_dropped_by_every_other_event() {
    let interruptions: [fn(&mut Harness); 4] = [
        |h| h.click((2, 3)),
        |h| h.mouse(MouseEventKind::Down(MouseButton::Right), (40, 5)),
        |h| h.mouse(MouseEventKind::Down(MouseButton::Middle), (2, 3)),
        |h| h.send(Event::Resize(80, 24)),
    ];
    for (index, interrupt) in interruptions.into_iter().enumerate() {
        let mut h = vim(&format!("s4-{index}"), "one\ntwo\n");
        h.typed("d");
        interrupt(&mut h);
        h.typed("d");
        assert_eq!(h.text(), "one\ntwo\n", "interruption {index}");
    }
}

/// Mouse capture reports every pointer movement; that is not an interruption.
#[test]
fn s4_moving_the_pointer_keeps_the_pending_command() {
    let mut h = vim("s4-moved", "one\ntwo\n");
    h.typed("d");
    h.mouse(MouseEventKind::Moved, (2, 3));
    h.typed("d");
    assert_eq!(h.text(), "two\n");
}

/// A save that was interrupted leaves its staging file behind.
#[test]
fn s6_cleanup_removes_a_half_saved_file() {
    let scratch = common::Scratch::new("s6-staged");
    let copy = Fixture::create(&scratch.0, b"old").expect("fixture");
    std::fs::write(copy.path().with_file_name("save.tmp"), "new").expect("staged");
    copy.cleanup().remove();
    assert_eq!(scratch.entries(), 0);
}

#[test]
fn s6_a_running_save_puts_nothing_back_after_cleanup() {
    let scratch = common::Scratch::new("s6-running");
    let copy = Fixture::create(&scratch.0, b"old").expect("fixture");
    let cleanup = copy.cleanup();
    let staged = copy.path().with_file_name("save.tmp");
    let contents = vec![b'x'; 32 << 20];
    std::thread::scope(|scope| {
        let save = scope.spawn(|| copy.save(&contents));
        while !staged.exists() && !save.is_finished() {}
        cleanup.remove();
        let _ = save.join().expect("save thread");
    });
    assert_eq!(scratch.entries(), 0);
    assert!(copy.save(b"later").is_err());
}

// Found by tests/random.rs, beyond what the second review listed.

#[test]
fn t1_a_paste_on_an_empty_line_leaves_normal_mode_on_the_pasted_text() {
    let mut h = vim("t1", "\nb\n");
    h.paste("x");
    h.typed("x");
    assert_eq!(h.text(), "\nb\n");
}

#[test]
fn t2_shift_click_and_visual_paging_stay_off_the_end_row() {
    let ways: [fn(&mut Harness); 2] = [
        |h| {
            let end_row = h.cell(0, 1);
            h.send(shift_click(end_row));
        },
        |h| {
            h.typed("v");
            h.press(KeyCode::PageDown);
        },
    ];
    for (index, go) in ways.into_iter().enumerate() {
        let mut h = vim(&format!("t2-{index}"), "a\n");
        go(&mut h);
        assert_eq!(h.app.editor.buffer.cursor(), 0, "way {index}");
    }
}

fn shift_click((column, row): (u16, u16)) -> Event {
    Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::SHIFT,
    })
}
