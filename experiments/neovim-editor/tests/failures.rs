//! Neovim missing, wrong, dead, hung or asking; the terminal small.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use common::{Scratch, Setup};
use neovim_editor::app::{App, Config, Controls};
use neovim_editor::{Flag, check_version};
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use rmpv::Value;

fn start_error(program: PathBuf) -> String {
    let scratch = Scratch::new();
    let config = Config {
        program,
        scratch_parent: scratch.0.clone(),
        name: "file.py".to_owned(),
        baseline: Vec::new(),
        current: b"a\n".to_vec(),
        flag: Flag {
            row: 0,
            text: String::new(),
        },
        controls: Controls::Standard,
        pane: Rect::new(0, 0, 40, 10),
    };
    let error = App::start(config).err().expect("must not start");
    assert_eq!(scratch.entries(), 0, "nothing is left behind");
    error.to_string()
}

#[test]
fn a_missing_or_failing_neovim_is_an_error() {
    assert!(start_error("/nonexistent/nvim".into()).contains("No such file"));
    assert!(start_error("/bin/false".into()).contains("Neovim"));
}

#[test]
fn a_neovim_that_never_answers_is_given_up_on() {
    let directory = Scratch::new();
    let program = directory.0.join("nvim");
    std::fs::write(&program, "#!/bin/sh\nexec sleep 30\n").expect("script");
    let mode = std::fs::Permissions::from_mode(0o700);
    std::fs::set_permissions(&program, mode).expect("executable");
    let started = Instant::now();
    assert!(start_error(program).contains("did not answer"));
    assert!(started.elapsed() < Duration::from_secs(15));
}

fn api_info(major: u64, minor: u64) -> Value {
    let pair = |key: &str, value: u64| (Value::from(key), Value::from(value));
    let version = Value::Map(vec![pair("major", major), pair("minor", minor)]);
    let info = Value::Map(vec![("version".into(), version)]);
    Value::Array(vec![7.into(), info])
}

#[test]
fn an_old_neovim_is_refused_by_name() {
    assert_eq!(check_version(&api_info(0, 11)).expect("accepted"), 7);
    assert!(check_version(&api_info(1, 0)).is_ok());
    let error = check_version(&api_info(0, 10)).expect_err("refused");
    assert_eq!(
        error.to_string(),
        "Domain Lens needs Neovim 0.11 or newer; found 0.10"
    );
}

#[test]
fn a_killed_neovim_is_replaced_and_unsaved_edits_survive() {
    let mut h = Setup::standard("a\n").start();
    h.typed("unsaved ");
    let before = h.app.neovim_process_id();
    let killed = Command::new("kill")
        .args(["-9", &before.to_string()])
        .status();
    assert!(killed.expect("kill").success());
    h.until("restart", |h| h.app.neovim_process_id() != before);
    h.settle();
    assert_eq!(h.text(), "unsaved a\n");
    assert!(h.app.message.contains("unsaved edits restored"));
    assert!(h.screen()[0].contains("[STANDARD]"));
    h.typed("!");
    assert_eq!(h.saved().len(), "unsaved a!\n".len());
}

#[test]
fn a_hung_neovim_is_reported_and_can_be_restarted() {
    let mut h = Setup::vim("a\n").start();
    h.typed("Ab\x1b");
    for character in ":lua while true do end".chars() {
        let key = KeyEvent::from(KeyCode::Char(character));
        h.app.on_terminal(Event::Key(key));
    }
    h.app.on_terminal(Event::Key(KeyCode::Enter.into()));
    h.until("the warning", |h| !h.app.responding);
    assert!(h.screen()[0].contains("not responding"));
    let before = h.app.neovim_process_id();
    h.app.on_terminal(Event::Key(KeyEvent::new(
        KeyCode::Char('q'),
        ratatui::crossterm::event::KeyModifiers::CONTROL,
    )));
    h.until("restart", |h| h.app.neovim_process_id() != before);
    h.settle();
    assert!(!h.app.quit);
    assert_eq!(h.text(), "ab\n");
}

#[test]
fn pasting_to_a_stopped_neovim_does_not_block_the_host() {
    let mut h = Setup::standard("a\n").start();
    h.typed("b");
    let before = h.app.neovim_process_id();
    let signal = |name: &str| {
        let status = Command::new("kill")
            .args([name, &before.to_string()])
            .status();
        assert!(status.expect("kill").success());
    };
    signal("-STOP");
    thread::scope(|scope| {
        // Release the child if the host gets stuck writing the paste.
        let (queued, watchdog) = mpsc::channel();
        let unblock = scope.spawn(move || {
            if watchdog.recv_timeout(Duration::from_secs(3)).is_ok() {
                return false;
            }
            signal("-CONT");
            true
        });
        h.app.on_terminal(Event::Paste("x".repeat(128 * 1024)));
        let _ = queued.send(());
        assert!(
            !unblock.join().expect("watchdog"),
            "the paste blocked the host"
        );
    });
    h.until("hang warning", |h| !h.app.responding);
    let quit = KeyEvent::new(KeyCode::Char('q'), KeyModifiers::CONTROL);
    h.app.on_terminal(Event::Key(quit));
    h.until("restart", |h| h.app.neovim_process_id() != before);
    h.settle();
    assert_eq!(h.text(), "ba\n");
}

#[test]
fn long_messages_never_wait_for_a_key() {
    let mut h = Setup::vim("a\n").start();
    h.typed(":echo \"1\\n2\\n3\\n4\"\n");
    h.typed(":ls!\n:set all\n:nosuchcommand\n");
    h.typed("Ab\x1b");
    assert_eq!(h.text(), "ab\n", "keys still edit");
}

#[test]
fn any_terminal_size_keeps_working() {
    let mut h = Setup::standard("line\n").against("gone\nline\n").start();
    for (width, height) in [(20, 5), (1, 1), (0, 0), (200, 60), (80, 24)] {
        h.terminal.backend_mut().resize(width, height);
        let whole = Rect::new(0, 0, width, height);
        h.app.set_pane(neovim_editor::render::editor_area(whole));
        h.settle();
        h.typed("x");
        h.screen();
    }
    assert_eq!(h.text(), "xxxxxline\n");
}

#[test]
fn unsaved_edits_are_written_beside_the_copy_when_the_program_must_end() {
    let mut h = Setup::standard("a\n").start();
    assert_eq!(h.app.recover().expect("nothing to keep"), None);
    h.typed("b");
    let path = h.app.recover().expect("written").expect("a path");
    assert_eq!(std::fs::read(&path).expect("recovered"), b"ba\n");
    assert_eq!(h.file(), b"a\n", "the copy itself is not saved");
}
