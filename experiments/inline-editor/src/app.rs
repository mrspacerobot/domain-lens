//! Application state: routes events to the editor or the view, and saves.

use std::path::Path;

use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

use crate::editor::{Controls, Editor};
use crate::fixture::Fixture;
use crate::projection::Projection;
use crate::view::View;

const WHEEL_ROWS: isize = 3;

pub struct App {
    pub editor: Editor,
    pub view: View,
    pub baseline: String,
    pub fixture: Fixture,
    /// The source as last written to the copy.
    saved: String,
    pub message: String,
    pub quit: bool,
    /// The unsaved source the quit warning was about.
    quit_warned: Option<String>,
    /// Whether the held mouse button went down on the source.
    dragging: bool,
    /// Scroll to the cursor at the next draw.
    pub follow: bool,
}

impl App {
    pub fn new(parent: &Path, baseline: &str, current: &str) -> std::io::Result<Self> {
        Ok(Self {
            editor: Editor::new(current),
            view: View::default(),
            baseline: baseline.to_owned(),
            fixture: Fixture::create(parent, current.as_bytes())?,
            saved: current.to_owned(),
            message: String::new(),
            quit: false,
            quit_warned: None,
            dragging: false,
            follow: true,
        })
    }

    pub fn projection(&self) -> Projection {
        Projection::new(&self.baseline, self.editor.buffer.text())
    }

    pub fn dirty(&self) -> bool {
        self.editor.buffer.text() != self.saved
    }

    pub fn on_event(&mut self, event: Event) {
        if is_report(&event) {
            return;
        }
        // Only a key that reaches the editor may complete a two-key Vim
        // command; every other event drops it here.
        let pending = self.editor.pending.take();
        match event {
            Event::Key(key) => self.on_key(key, pending),
            Event::Paste(text) => {
                self.editor.paste_text(&text);
                self.follow = true;
            }
            Event::Mouse(mouse) => self.on_mouse(mouse),
            Event::Resize(..) => self.follow = true,
            _ => {}
        }
        self.editor.settle();
    }

    fn on_key(&mut self, key: KeyEvent, pending: Option<char>) {
        let warned = std::mem::take(&mut self.quit_warned);
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        self.message.clear();
        match key.code {
            KeyCode::Char('q') if control => self.request_quit(warned),
            KeyCode::Char('s') if control => self.save(),
            KeyCode::F(2) => self.editor.toggle_vim(),
            KeyCode::Up if control => self.scroll(-1),
            KeyCode::Down if control => self.scroll(1),
            _ => self.editing_key(key, pending),
        }
    }

    fn editing_key(&mut self, key: KeyEvent, pending: Option<char>) {
        // Vim selects in visual mode only, whatever Shift says.
        let extend = match self.editor.controls {
            Controls::Standard => key.modifiers.contains(KeyModifiers::SHIFT),
            Controls::Vim(_) => self.editor.selecting(),
        };
        match key.code {
            KeyCode::PageUp => self.page(-1, extend),
            KeyCode::PageDown => self.page(1, extend),
            _ => {
                self.editor.pending = pending;
                self.editor.handle_key(key);
                self.follow = true;
            }
        }
    }

    fn request_quit(&mut self, warned: Option<String>) {
        let text = self.editor.buffer.text();
        self.quit = !self.dirty() || warned.as_deref() == Some(text);
        if !self.quit {
            self.quit_warned = Some(text.to_owned());
            self.message = "Unsaved edits: Ctrl+S saves, Ctrl+Q again discards".into();
        }
    }

    fn save(&mut self) {
        let text = self.editor.buffer.text();
        match self.fixture.save(text.as_bytes()) {
            Ok(()) => {
                self.saved = text.to_owned();
                self.message = "Saved the disposable copy".into();
            }
            Err(error) => self.message = format!("Could not save: {error}"),
        }
    }

    fn scroll(&mut self, rows: isize) {
        let projection = self.projection();
        self.view.scroll(rows, &projection);
        self.follow = false;
    }

    /// Pages by display rows and puts the cursor on the first source row now
    /// shown, or on the last one when paging down reaches the end. The cursor
    /// never moves against the key; a page of only deleted rows leaves it, so
    /// any block can be read through. Without `extend` a selection ends.
    fn page(&mut self, direction: isize, extend: bool) {
        let projection = self.projection();
        let rows = self.view.height().saturating_sub(1).max(1);
        let before = self.view.top;
        self.view.scroll(direction * rows as isize, &projection);
        self.follow = false;
        let at_end = direction > 0 && self.view.top.abs_diff(before) < rows;
        let row = self.view.source_row(&projection, at_end);
        let source = self.editor.buffer.text();
        let cursor = self.editor.buffer.cursor();
        let onward = |target: &usize| match direction > 0 {
            true => *target > cursor,
            false => *target < cursor,
        };
        let target = row.map(|row| projection.boundary(source, row));
        let target = target.filter(onward).unwrap_or(cursor);
        self.editor.buffer.move_to(target, extend);
    }

    fn on_mouse(&mut self, mouse: MouseEvent) {
        match mouse.kind {
            MouseEventKind::Down(MouseButton::Left) => self.dragging = self.click(mouse, false),
            MouseEventKind::Drag(MouseButton::Left) if self.dragging => {
                self.click(mouse, true);
            }
            MouseEventKind::ScrollUp => self.scroll(-WHEEL_ROWS),
            MouseEventKind::ScrollDown => self.scroll(WHEEL_ROWS),
            _ => {}
        }
    }

    /// Returns whether the pointer was on the source.
    fn click(&mut self, mouse: MouseEvent, extend: bool) -> bool {
        let projection = self.projection();
        let source = self.editor.buffer.text();
        let hit = self.view.hit(&projection, source, mouse.column, mouse.row);
        if let Some(position) = hit {
            let extend = extend || mouse.modifiers.contains(KeyModifiers::SHIFT);
            self.editor.click(position, extend);
            // The view stays put: after a click on a deleted row the cursor's
            // line may be below the screen, and the row must not jump away.
            self.follow = false;
        }
        hit.is_some()
    }
}

// Key releases and pointer movement arrive without anyone asking for anything.
fn is_report(event: &Event) -> bool {
    match event {
        Event::Key(key) => key.kind == KeyEventKind::Release,
        Event::Mouse(mouse) => mouse.kind == MouseEventKind::Moved,
        _ => false,
    }
}
