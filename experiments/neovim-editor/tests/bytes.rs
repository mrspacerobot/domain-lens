//! The bytes that come out are the bytes that went in, except where edited.

mod common;

use common::Setup;
use neovim_editor::app::{App, Config, Controls};
use neovim_editor::document::{Document, Refusal};
use ratatui::crossterm::event::KeyCode::{Down, End};

const FILES: [(&str, &[u8]); 14] = [
    ("LF", b"a\nb\n"),
    ("CRLF", b"a\r\nb\r\n"),
    ("mixed", b"a\r\nb\nc\r\n"),
    ("lone CR", b"a\rb\n"),
    ("BOM", b"\xef\xbb\xbfa\n"),
    ("BOM and CRLF", b"\xef\xbb\xbfa\r\nb"),
    ("no final newline", b"a\nb"),
    ("CRLF, no final newline", b"a\r\nb\r"),
    ("empty", b""),
    ("one newline", b"\n"),
    ("one CRLF", b"\r\n"),
    ("blank lines at the end", b"a\n\n\n"),
    (
        "tabs, combining, wide",
        "\ta\t\ne\u{301} 雪 👩‍👩‍👧 \u{2028}\u{c}\n".as_bytes(),
    ),
    ("control characters", b"a\x1b[31mb\x07\x7f\n"),
];

#[test]
fn saving_without_editing_returns_the_same_bytes() {
    for (name, bytes) in FILES {
        let document = Document::decode(bytes).expect(name);
        assert_eq!(document.encode(), bytes, "{name}: host only");
        let text = std::str::from_utf8(bytes).expect("UTF-8");
        let mut h = Setup::vim(text).start();
        h.typed(":w!\n");
        assert_eq!(h.file(), bytes, "{name}: through Neovim");
        assert!(!h.app.source.dirty(), "{name}");
    }
}

#[test]
fn an_edit_and_its_undo_return_the_same_bytes() {
    for (name, bytes) in FILES {
        let text = std::str::from_utf8(bytes).expect("UTF-8");
        let mut h = Setup::standard(text).start();
        h.typed("z\n");
        assert!(h.app.source.dirty(), "{name}");
        h.ctrl('z');
        h.ctrl('z');
        h.ctrl('z');
        assert_eq!(h.saved(), bytes, "{name}");
    }
}

#[test]
fn edits_keep_the_files_newline_bom_and_missing_final_newline() {
    let cases: [(&[u8], &[u8]); 4] = [
        (b"a\r\nb\r\n", b"a!\r\nnew\r\nb?\r\n"),
        (b"\xef\xbb\xbfa\nb", b"\xef\xbb\xbfa!\nnew\nb?"),
        (b"a\r\nb", b"a!\r\nnew\r\nb?"),
        // Mixed endings: each old line keeps its own.
        (b"a\nb\r\n", b"a!\nnew\nb\r?\n"),
    ];
    for (before, after) in cases {
        let mut h = Setup::standard(std::str::from_utf8(before).expect("UTF-8")).start();
        h.press(End);
        h.typed("!\nnew");
        h.press(Down);
        h.press(End);
        h.typed("?");
        assert_eq!(h.saved(), after, "{before:?}");
    }
}

#[test]
fn text_typed_into_an_empty_file_ends_with_a_newline() {
    let mut h = Setup::standard("").start();
    h.typed("a\nb");
    assert_eq!(h.saved(), b"a\nb\n");
}

#[test]
fn emptying_a_file_in_vim_writes_no_bytes_and_one_blank_line_keeps_its_newline() {
    let mut h = Setup::vim("a\nb\n").start();
    h.typed("ggdG:w\n");
    assert_eq!(h.file(), b"");
    let mut h = Setup::vim("a\n").start();
    h.typed("x:w\n");
    assert_eq!(h.file(), b"\n");
}

/// Neovim sends a large buffer in pieces.
#[test]
fn the_hosts_copy_of_a_large_file_is_the_whole_file() {
    let text: String = (0..60_000)
        .map(|n| format!("line {n} {}\n", "x".repeat(40)))
        .collect();
    let mut h = Setup::standard(&text).start();
    assert!(!h.app.source.dirty());
    assert_eq!(h.app.source.document().encode(), text.as_bytes());
    h.typed("a");
    h.ctrl('z');
    assert!(!h.app.source.dirty());
}

#[test]
fn files_that_cannot_be_kept_exactly_are_refused_and_left_alone() {
    let cases: [(&[u8], Refusal); 3] = [
        (b"caf\xe9\n", Refusal::NotUtf8),
        (b"\xff\xfea\0", Refusal::NotUtf8),
        (b"a\0b\n", Refusal::Binary),
    ];
    for (bytes, reason) in cases {
        assert_eq!(Document::decode(bytes), Err(reason), "{bytes:?}");
        let scratch = common::Scratch::new();
        let started = App::start(config(&scratch.0, bytes));
        assert!(started.is_err(), "{bytes:?}");
        assert_eq!(scratch.entries(), 0, "nothing was created");
    }
}

fn config(scratch: &std::path::Path, current: &[u8]) -> Config {
    Config {
        program: neovim_editor::process::find().expect("nvim"),
        scratch_parent: scratch.to_path_buf(),
        name: "file.py".to_owned(),
        baseline: Vec::new(),
        current: current.to_vec(),
        flag: neovim_editor::Flag {
            row: 0,
            text: String::new(),
        },
        controls: Controls::Standard,
        pane: ratatui::layout::Rect::new(0, 0, 40, 10),
    }
}

#[test]
fn reload_restores_the_last_saved_lines_and_byte_format() {
    let mut h = Setup::vim("one\n").start();
    h.typed(":set fileformat=dos bomb noeol\n:w\n");
    let saved = b"\xef\xbb\xbfone";
    assert_eq!(h.file(), saved);
    h.typed("A!\x1b:set fileformat=unix nobomb eol\n:e!\n");

    assert_eq!(h.app.source.document().encode(), saved);
    assert!(!h.app.source.dirty());
    assert_eq!(h.saved(), saved);
}

#[test]
fn restart_preserves_edits_and_reload_still_uses_the_last_save() {
    let mut h = Setup::vim("one\r\n").start();
    h.typed(":set bomb\n:w\nAtwo\x1b:set nobomb fileformat=unix\n");
    let process = h.app.neovim_process_id();
    let exited = std::process::Command::new("kill")
        .args(["-9", &process.to_string()])
        .status()
        .unwrap();
    assert!(exited.success());
    h.until("restart", |h| h.app.neovim_process_id() != process);
    h.settle();

    assert!(h.app.source.dirty());
    assert_eq!(h.text(), "onetwo\n");
    h.typed(":e!\n");
    assert_eq!(h.saved(), b"\xef\xbb\xbfone\r\n");
    assert!(!h.app.source.dirty());
}
