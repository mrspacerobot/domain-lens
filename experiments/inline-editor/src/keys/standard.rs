//! Modeless bindings, and the text keys that Vim insert mode shares.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::editor::Editor;
use crate::text;

impl Editor {
    pub(super) fn standard_key(&mut self, key: KeyEvent) {
        // Only typing coalesces; any other key starts its own undo step.
        if !matches!(key.code, KeyCode::Char(_)) {
            self.buffer.end_group();
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && self.control_key(key.code) {
            return;
        }
        let extend = key.modifiers.contains(KeyModifiers::SHIFT);
        if !self.motion_key(key, extend) {
            self.text_key(key);
        }
    }

    fn control_key(&mut self, code: KeyCode) -> bool {
        match code {
            KeyCode::Char('a') => self.select_all(),
            KeyCode::Char('c') => self.copy(),
            KeyCode::Char('x') => self.cut(),
            KeyCode::Char('v') => self.paste(),
            KeyCode::Char('z') => self.buffer.undo(),
            KeyCode::Char('y') => self.buffer.redo(),
            _ => return false,
        }
        true
    }

    /// Arrows, Home and End; with Ctrl they move by word or to the file ends.
    pub(super) fn motion_key(&mut self, key: KeyEvent, extend: bool) -> bool {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Up => self.buffer.move_vertically(-1, extend),
            KeyCode::Down => self.buffer.move_vertically(1, extend),
            code => return self.horizontal_motion(code, control, extend),
        }
        true
    }

    fn horizontal_motion(&mut self, code: KeyCode, control: bool, extend: bool) -> bool {
        let (source, at) = (self.buffer.text(), self.buffer.cursor());
        let target = match (code, control) {
            (KeyCode::Left, false) => text::previous(source, at),
            (KeyCode::Right, false) => text::next(source, at),
            (KeyCode::Left, true) => text::word_left(source, at),
            (KeyCode::Right, true) => text::word_right(source, at),
            (KeyCode::Home, false) => text::line_start(source, at),
            (KeyCode::End, false) => text::line_end(source, at),
            (KeyCode::Home, true) => 0,
            (KeyCode::End, true) => source.len(),
            _ => return false,
        };
        self.buffer.move_to(target, extend);
        true
    }

    pub(super) fn text_key(&mut self, key: KeyEvent) {
        let modified = KeyModifiers::CONTROL | KeyModifiers::ALT;
        match key.code {
            KeyCode::Char(c) if !key.modifiers.intersects(modified) => {
                self.buffer.type_text(&c.to_string());
            }
            KeyCode::Tab => self.buffer.type_text("\t"),
            KeyCode::Enter => self.buffer.insert(self.buffer.newline()),
            KeyCode::Backspace => self.buffer.delete_backward(),
            KeyCode::Delete => self.buffer.delete_forward(),
            KeyCode::Esc => self.buffer.move_to(self.buffer.cursor(), false),
            _ => {}
        }
    }
}
