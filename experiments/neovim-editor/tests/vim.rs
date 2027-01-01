//! Vim controls are Neovim's own; these check that nothing gets in their way.

mod common;

use common::Setup;
use ratatui::crossterm::event::{KeyCode, KeyModifiers, MouseEventKind};

#[test]
fn commands_text_objects_counts_and_repeat_work() {
    let mut h = Setup::vim("alpha (beta) gamma\none\ntwo\n").start();
    h.typed("f(ci(X\x1bj2dd");
    assert_eq!(h.saved(), b"alpha (X) gamma\n");
    h.typed("u.");
    h.typed("yyp");
    assert_eq!(h.text().matches("alpha").count(), 2);
}

#[test]
fn undoing_everything_restores_the_original_bytes() {
    let text = "a\r\nb\r\n";
    let mut h = Setup::vim(text).start();
    h.typed("ggdGiz\x1b");
    (0..10).for_each(|_| h.typed("u"));
    assert_eq!(h.saved(), text.as_bytes());
    h.ctrl('r');
    assert_ne!(h.text(), text);
}

#[test]
fn search_block_selection_and_macros_work() {
    let mut h = Setup::vim("aa\naa\naa\n").start();
    h.typed("qqA;\x1bj0q2@q");
    assert_eq!(h.text(), "aa;\naa;\naa;\n");
    h.typed("gg0");
    h.ctrl('v');
    h.typed("jjd:%s/;/!/\n");
    assert_eq!(h.text(), "a!\na!\na!\n");
}

#[test]
fn every_save_command_goes_through_the_host() {
    for (number, save) in [":w\n", ":update\n", ":w!\n", ":wall\n"]
        .into_iter()
        .enumerate()
    {
        let mut h = Setup::vim("a\n").start();
        h.typed("x");
        h.typed(save);
        assert_eq!(h.file(), b"\n", "command {number}: one blank line");
        assert!(!h.app.source.dirty());
        assert!(h.app.message.contains("Saved"), "{}", h.app.message);
    }
}

#[test]
fn write_and_quit_commands_save_then_quit() {
    for command in [":wq\n", "ZZ", ":x\n", ":xa\n"] {
        let mut h = Setup::vim("ab\n").start();
        h.typed("x");
        for character in command.chars() {
            let code = match character {
                '\n' => KeyCode::Enter,
                other => KeyCode::Char(other),
            };
            h.app
                .on_terminal(ratatui::crossterm::event::Event::Key(code.into()));
        }
        h.until("quit", |h| h.app.quit);
        assert_eq!(h.file(), b"b\n", "{command:?}");
    }
}

#[test]
fn the_dot_command_repeats_a_terminal_paste() {
    let mut h = Setup::vim("ab\n").start();
    h.paste("x");
    h.typed(".");
    // As in Neovim's own terminal UI, a Normal-mode paste lands after the cursor.
    assert_eq!(h.text(), "axxb\n");
}

#[test]
fn ctrl_letters_reach_neovim() {
    let text: String = (0..100).map(|n| format!("line {n}\n")).collect();
    let mut h = Setup::vim(&text).start();
    h.ctrl('d');
    h.typed("dd");
    assert!(h.text().starts_with("line 0\n"));
    h.key(KeyCode::Char('u'), KeyModifiers::NONE);
    h.ctrl('f');
    h.mouse(MouseEventKind::ScrollUp, (60, 5));
    assert_eq!(h.text(), text);
}
