//! Drives the app with real crossterm events and draws on a test backend.
#![allow(dead_code)] // Each test binary uses its own part of this.

use std::path::PathBuf;

use inline_editor::app::App;
use inline_editor::render::{self, Flow};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

/// A directory this test owns, removed (when empty) on drop.
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("dl03-{name}-{}", std::process::id()));
        std::fs::create_dir(&dir).expect("a fresh test directory");
        Self(dir)
    }

    pub fn entries(&self) -> usize {
        std::fs::read_dir(&self.0).expect("test directory").count()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir(&self.0);
    }
}

pub struct Harness {
    pub app: App,
    pub terminal: Terminal<TestBackend>,
    flow: Flow,
    pub scratch: Scratch,
}

impl Harness {
    pub fn new(name: &str, baseline: &str, current: &str) -> Self {
        Self::sized(name, (baseline, current), (80, 24))
    }

    pub fn sized(name: &str, (baseline, current): (&str, &str), (w, h): (u16, u16)) -> Self {
        let scratch = Scratch::new(name);
        let app = App::new(&scratch.0, baseline, current).expect("app");
        let terminal = Terminal::new(TestBackend::new(w, h)).expect("terminal");
        let flow = Flow::example().expect("example flow");
        let mut harness = Self {
            app,
            terminal,
            flow,
            scratch,
        };
        harness.draw();
        harness
    }

    pub fn draw(&mut self) {
        let (app, flow) = (&mut self.app, &self.flow);
        self.terminal
            .draw(|frame| render::draw(frame, app, flow))
            .expect("draw");
    }

    pub fn send(&mut self, event: Event) {
        self.app.on_event(event);
        self.draw();
    }

    pub fn key(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        self.send(Event::Key(KeyEvent::new(code, modifiers)));
    }

    pub fn ctrl_key(&mut self, code: KeyCode) {
        self.key(code, KeyModifiers::CONTROL);
    }

    pub fn press(&mut self, code: KeyCode) {
        self.key(code, KeyModifiers::NONE);
    }

    pub fn shift(&mut self, code: KeyCode) {
        self.key(code, KeyModifiers::SHIFT);
    }

    pub fn ctrl(&mut self, c: char) {
        self.key(KeyCode::Char(c), KeyModifiers::CONTROL);
    }

    pub fn typed(&mut self, text: &str) {
        text.chars().for_each(|c| self.press(KeyCode::Char(c)));
    }

    pub fn paste(&mut self, text: &str) {
        self.send(Event::Paste(text.to_owned()));
    }

    pub fn mouse(&mut self, kind: MouseEventKind, (column, row): (u16, u16)) {
        let modifiers = KeyModifiers::NONE;
        self.send(Event::Mouse(MouseEvent {
            kind,
            column,
            row,
            modifiers,
        }));
    }

    pub fn click(&mut self, at: (u16, u16)) {
        self.mouse(MouseEventKind::Down(MouseButton::Left), at);
    }

    pub fn drag(&mut self, at: (u16, u16)) {
        self.mouse(MouseEventKind::Drag(MouseButton::Left), at);
    }

    /// The screen cell of the text column `column` in visible source row `row`.
    pub fn cell(&self, column: u16, row: u16) -> (u16, u16) {
        let area = self.app.view.text_area;
        (area.x + column, area.y + row)
    }

    pub fn text(&self) -> &str {
        self.app.editor.buffer.text()
    }

    pub fn clipboard(&self) -> &str {
        &self.app.editor.clipboard.text
    }

    /// Saves with Ctrl+S and reads the copy back from disk.
    pub fn saved_bytes(&mut self) -> Vec<u8> {
        self.ctrl('s');
        std::fs::read(self.app.fixture.path()).expect("saved copy")
    }

    pub fn screen(&self) -> String {
        let buffer = self.terminal.backend().buffer();
        let width = usize::from(buffer.area.width);
        let rows = buffer.content.chunks(width).map(|row| {
            let mut line = String::new();
            let mut skip = 0;
            for cell in row {
                if skip == 0 {
                    line.push_str(cell.symbol());
                    skip = unicode_width::UnicodeWidthStr::width(cell.symbol()).max(1);
                }
                skip -= 1;
            }
            line.trim_end().to_owned() + "\n"
        });
        rows.collect()
    }
}
