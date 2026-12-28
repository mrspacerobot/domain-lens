//! Drives the app and a real Neovim with Crossterm events, and draws on a test
//! backend. Neovim runs with `--clean` in a private directory.
#![allow(dead_code)] // Each test binary uses its own part of this.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use neovim_editor::Flag;
use neovim_editor::app::{App, Config, Controls};
use neovim_editor::flow::Flow;
use neovim_editor::{process, render};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use rmpv::Value;

pub const PATIENCE: Duration = Duration::from_secs(20);

/// A directory this test owns, removed with its contents on drop.
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("dl03-{}-{number}", std::process::id());
        let directory = std::env::temp_dir().join(name);
        std::fs::create_dir(&directory).expect("a fresh test directory");
        Self(directory)
    }

    pub fn entries(&self) -> usize {
        std::fs::read_dir(&self.0).expect("test directory").count()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub struct Setup<'a> {
    pub baseline: &'a [u8],
    pub current: &'a [u8],
    pub controls: Controls,
    pub size: (u16, u16),
    pub name: &'a str,
    pub flag_row: usize,
}

impl Default for Setup<'_> {
    fn default() -> Self {
        Self {
            baseline: b"",
            current: b"",
            controls: Controls::Standard,
            size: (80, 24),
            name: "file.py",
            flag_row: 0,
        }
    }
}

impl<'a> Setup<'a> {
    pub fn standard(current: &'a str) -> Self {
        Self {
            baseline: current.as_bytes(),
            current: current.as_bytes(),
            ..Self::default()
        }
    }

    pub fn vim(current: &'a str) -> Self {
        Self {
            controls: Controls::Vim,
            ..Self::standard(current)
        }
    }

    pub fn against(mut self, baseline: &'a str) -> Self {
        self.baseline = baseline.as_bytes();
        self
    }

    pub fn sized(mut self, size: (u16, u16)) -> Self {
        self.size = size;
        self
    }

    pub fn flagged(mut self, row: usize) -> Self {
        self.flag_row = row;
        self
    }

    pub fn start(self) -> Harness {
        let scratch = Scratch::new();
        let (width, height) = self.size;
        let config = Config {
            program: process::find().expect("nvim in PATH"),
            scratch_parent: scratch.0.clone(),
            name: self.name.to_owned(),
            baseline: self.baseline.to_vec(),
            current: self.current.to_vec(),
            flag: Flag {
                row: self.flag_row,
                text: "!! look first: flag reason".to_owned(),
            },
            controls: self.controls,
            pane: render::editor_area(Rect::new(0, 0, width, height)),
        };
        let mut harness = Harness {
            app: App::start(config).expect("Neovim starts"),
            terminal: Terminal::new(TestBackend::new(width, height)).expect("test backend"),
            flow: Flow::example().expect("flow"),
            scratch,
        };
        harness.settle();
        harness
    }
}

pub struct Harness {
    pub app: App,
    pub terminal: Terminal<TestBackend>,
    flow: Flow,
    pub scratch: Scratch,
}

impl Harness {
    fn ask(&mut self, method: &str, params: Vec<Value>) -> Value {
        let id = self.app.request(method, params);
        self.app.wait_for(id, PATIENCE).expect(method)
    }

    /// Waits until Neovim has taken in all input and drawn the result. False if
    /// it is waiting for the rest of a command and can answer nothing else.
    pub fn settle(&mut self) -> bool {
        let mut ready = true;
        // Twice, for what the first round's events scheduled.
        for _ in 0..2 {
            let mode = self.ask("nvim_get_mode", Vec::new());
            let blocking = mode.as_map().is_some_and(|entries| {
                entries
                    .iter()
                    .any(|(key, value)| key.as_str() == Some("blocking") && value == &true.into())
            });
            ready = !blocking;
            if ready {
                self.ask("nvim_command", vec!["redraw".into()]);
            }
        }
        ready
    }

    /// Runs Lua inside Neovim, to set up or look at what keys cannot.
    pub fn lua(&mut self, code: &str) -> Value {
        let value = self.ask("nvim_exec_lua", vec![code.into(), Value::Array(Vec::new())]);
        self.settle();
        value
    }

    pub fn send(&mut self, event: Event) {
        self.app.on_terminal(event);
        self.settle();
    }

    pub fn key(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        self.send(Event::Key(KeyEvent::new(code, modifiers)));
    }

    pub fn press(&mut self, code: KeyCode) {
        self.key(code, KeyModifiers::NONE);
    }

    pub fn shift(&mut self, code: KeyCode) {
        self.key(code, KeyModifiers::SHIFT);
    }

    pub fn ctrl(&mut self, letter: char) {
        self.key(KeyCode::Char(letter), KeyModifiers::CONTROL);
    }

    pub fn ctrl_key(&mut self, code: KeyCode) {
        self.key(code, KeyModifiers::CONTROL);
    }

    /// Types each character; `\n` is Enter and `\x1b` is Escape.
    pub fn typed(&mut self, text: &str) {
        for character in text.chars() {
            let code = match character {
                '\n' => KeyCode::Enter,
                '\x1b' => KeyCode::Esc,
                other => KeyCode::Char(other),
            };
            self.app
                .on_terminal(Event::Key(KeyEvent::new(code, KeyModifiers::NONE)));
        }
        self.settle();
    }

    pub fn paste(&mut self, text: &str) {
        self.send(Event::Paste(text.to_owned()));
    }

    pub fn mouse(&mut self, kind: MouseEventKind, (column, row): (u16, u16)) {
        self.send(Event::Mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers: KeyModifiers::NONE,
        }));
    }

    pub fn click(&mut self, at: (u16, u16)) {
        self.mouse(MouseEventKind::Down(MouseButton::Left), at);
        self.mouse(MouseEventKind::Up(MouseButton::Left), at);
    }

    pub fn drag(&mut self, from: (u16, u16), to: (u16, u16)) {
        self.mouse(MouseEventKind::Down(MouseButton::Left), from);
        self.mouse(MouseEventKind::Drag(MouseButton::Left), to);
        self.mouse(MouseEventKind::Up(MouseButton::Left), to);
    }

    /// The whole terminal as text, one string per row.
    pub fn screen(&mut self) -> Vec<String> {
        let app = &self.app;
        let flow = &self.flow;
        self.terminal
            .draw(|frame| render::draw(frame, app, flow))
            .expect("draw");
        let buffer = self.terminal.backend().buffer();
        let width = usize::from(buffer.area.width).max(1);
        let rows = buffer.content().chunks(width);
        rows.map(|row| row.iter().map(|cell| cell.symbol()).collect())
            .collect()
    }

    /// Only the Neovim part, without the flow pane.
    pub fn editor(&mut self) -> Vec<String> {
        self.screen();
        self.app.grid.text()
    }

    pub fn shows(&mut self, wanted: &str) -> bool {
        self.editor().iter().any(|row| row.contains(wanted))
    }

    /// Where `wanted` starts on the terminal.
    pub fn position(&mut self, wanted: &str) -> (u16, u16) {
        let screen = self.screen();
        for (row, line) in screen.iter().enumerate() {
            if let Some(byte) = line.find(wanted) {
                let column = line[..byte].chars().count();
                return (column as u16, row as u16);
            }
        }
        panic!("{wanted:?} is not on screen:\n{}", screen.join("\n"));
    }

    /// The buffer as the host would save it now.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.app.source.document().encode()).into_owned()
    }

    pub fn file(&self) -> Vec<u8> {
        std::fs::read(self.app.source.fixture.path()).expect("the disposable copy")
    }

    pub fn saved(&mut self) -> Vec<u8> {
        self.ctrl('s');
        self.file()
    }

    pub fn fixture_directory(&self) -> &Path {
        self.app
            .source
            .fixture
            .path()
            .ancestors()
            .nth(2)
            .expect("directory")
    }

    /// Handles messages until `done`, for what happens without input.
    pub fn until(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let deadline = std::time::Instant::now() + PATIENCE;
        while !done(self) {
            assert!(std::time::Instant::now() < deadline, "waiting for {what}");
            self.app
                .pump(Duration::from_millis(20))
                .expect("event loop");
        }
    }
}
