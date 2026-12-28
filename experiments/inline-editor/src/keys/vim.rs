//! A deliberately small Vim subset. DL-06 decides the real coverage.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::editor::{Controls, Editor, VimMode};
use crate::text;

impl Editor {
    pub(super) fn vim_key(&mut self, mode: VimMode, key: KeyEvent) {
        match mode {
            VimMode::Insert => self.vim_insert(key),
            VimMode::Normal => self.vim_normal(key),
            VimMode::Visual => self.vim_visual(key),
        }
    }

    fn vim_insert(&mut self, key: KeyEvent) {
        if key.code == KeyCode::Esc {
            return self.leave_insert();
        }
        if !self.motion_key(key, false) {
            self.text_key(key);
            // The whole insert session is one undo step, as in Vim.
            self.buffer.keep_group_open();
        }
    }

    fn leave_insert(&mut self) {
        let (source, at) = (self.buffer.text(), self.buffer.cursor());
        let start = text::line_start(source, at);
        let back = text::previous(source, at).max(start);
        self.buffer.move_to(back, false);
        self.controls = Controls::Vim(VimMode::Normal);
        self.stay_on_character();
    }

    fn vim_normal(&mut self, key: KeyEvent) {
        if modified_letter(key) {
            self.cancel_pending();
            if key.code == KeyCode::Char('r') && key.modifiers == KeyModifiers::CONTROL {
                self.buffer.redo();
            }
        } else if let Some(first) = self.pending.take() {
            self.vim_pair(first, key.code);
        } else if !self.vim_motion(key, false) {
            self.vim_command(key.code);
        }
        self.stay_on_character();
    }

    fn vim_pair(&mut self, first: char, second: KeyCode) {
        match (first, second) {
            ('d', KeyCode::Char('d')) => self.delete_line(),
            ('y', KeyCode::Char('y')) => self.yank_line(),
            ('g', KeyCode::Char('g')) => self.buffer.move_to(0, false),
            _ => {}
        }
    }

    fn vim_command(&mut self, code: KeyCode) {
        let KeyCode::Char(command) = code else { return };
        match command {
            'i' | 'a' | 'I' | 'A' | 'o' | 'O' => self.enter_insert(command),
            'd' | 'y' | 'g' => self.pending = Some(command),
            'v' => self.enter_visual(),
            'x' => self.delete_under_cursor(),
            'p' => self.put(true),
            'P' => self.put(false),
            'u' => self.buffer.undo(),
            _ => {}
        }
    }

    fn enter_insert(&mut self, command: char) {
        let (source, at) = (self.buffer.text(), self.buffer.cursor());
        let (start, end) = (text::line_start(source, at), text::line_end(source, at));
        let target = match command {
            'a' => text::next(source, at).min(end),
            'A' | 'o' => end,
            'I' | 'O' => start,
            _ => at,
        };
        self.buffer.move_to(target, false);
        self.controls = Controls::Vim(VimMode::Insert);
        self.open_line(command);
    }

    fn open_line(&mut self, command: char) {
        if !matches!(command, 'o' | 'O') {
            return;
        }
        let newline = self.buffer.newline();
        self.buffer.insert(newline);
        self.buffer.keep_group_open();
        // Stepping back, not moving, keeps the newline in this undo step.
        if command == 'O' {
            self.buffer.step_back();
        }
    }

    fn enter_visual(&mut self) {
        let at = self.buffer.cursor();
        self.buffer.move_to(at, true);
        self.controls = Controls::Vim(VimMode::Visual);
    }

    fn delete_under_cursor(&mut self) {
        let (source, at) = (self.buffer.text(), self.buffer.cursor());
        if at < text::line_end(source, at) {
            self.buffer.end_group();
            self.buffer.delete_forward();
        }
    }

    fn put(&mut self, after: bool) {
        if self.clipboard.linewise {
            return self.put_lines(after);
        }
        let (source, at) = (self.buffer.text(), self.buffer.cursor());
        if after && at < text::line_end(source, at) {
            self.buffer.move_to(text::next(source, at), false);
        }
        self.put_characters();
    }

    /// As in Vim, the cursor ends on the last character put, or at the start
    /// when the text has several lines.
    fn put_characters(&mut self) {
        if self.clipboard.text.is_empty() {
            return;
        }
        let selected = self.highlighted().filter(|_| self.selecting());
        let start = selected.map_or(self.buffer.cursor(), |range| range.start);
        let several_lines = self.clipboard.text.contains('\n');
        self.paste();
        let target = match several_lines {
            true => start,
            false => text::previous(self.buffer.text(), self.buffer.cursor()),
        };
        self.buffer.move_to(target, false);
    }

    fn vim_motion(&mut self, key: KeyEvent, extend: bool) -> bool {
        let (source, at) = (self.buffer.text(), self.buffer.cursor());
        let start = text::line_start(source, at);
        let target = match key.code {
            KeyCode::Char('j') => return self.vim_vertical(1, extend),
            KeyCode::Char('k') => return self.vim_vertical(-1, extend),
            KeyCode::Char('h') => text::previous(source, at).max(start),
            KeyCode::Char('l') => text::next(source, at).min(text::line_end(source, at)),
            KeyCode::Char('w') => text::word_right(source, at),
            KeyCode::Char('b') => text::word_left(source, at),
            KeyCode::Char('0') => start,
            KeyCode::Char('$') => text::line_end(source, at),
            KeyCode::Char('G') => text::line_start(source, source.len()),
            _ => return self.motion_key(key, extend),
        };
        self.buffer.move_to(target, extend);
        true
    }

    fn vim_vertical(&mut self, lines: isize, extend: bool) -> bool {
        self.buffer.move_vertically(lines, extend);
        true
    }

    /// Normal mode's cursor sits on a character, not after the last one.
    pub(crate) fn stay_on_character(&mut self) {
        if self.controls != Controls::Vim(VimMode::Normal) {
            return;
        }
        self.leave_end_row(false);
        let (source, at) = (self.buffer.text(), self.buffer.cursor());
        let start = text::line_start(source, at);
        if at > start && at == text::line_end(source, at) {
            self.buffer.step_back();
        }
    }

    // The row after a final newline is not a line in Vim.
    fn leave_end_row(&mut self, extend: bool) {
        let source = self.buffer.text();
        if self.buffer.cursor() == source.len() && source.ends_with('\n') {
            self.buffer.move_vertically(-1, extend);
        }
    }

    fn vim_visual(&mut self, key: KeyEvent) {
        if modified_letter(key) {
            return;
        }
        match key.code {
            KeyCode::Esc | KeyCode::Char('v') => self.leave_visual(),
            KeyCode::Char(command @ ('y' | 'd' | 'x' | 'p')) => self.on_selection(command),
            _ => {
                self.vim_motion(key, true);
                self.leave_end_row(true);
            }
        }
    }

    /// Vim's selection includes the character under the cursor.
    fn on_selection(&mut self, command: char) {
        // Pasting widens the selection to the highlight itself.
        if command != 'p' {
            self.select_under_cursor();
        }
        match command {
            'y' => self.yank_selection(),
            'p' => self.put_characters(),
            _ => self.cut(),
        }
        self.leave_visual();
    }

    /// Yanking leaves the cursor at the start of the selection.
    fn yank_selection(&mut self) {
        let start = self.buffer.selection().map(|range| range.start);
        self.copy();
        if let Some(start) = start {
            self.buffer.move_to(start, false);
        }
    }

    fn leave_visual(&mut self) {
        let at = self.buffer.cursor();
        self.buffer.move_to(at, false);
        self.controls = Controls::Vim(VimMode::Normal);
        self.stay_on_character();
    }
}

// Ctrl+D or Alt+X must not run the command of the bare letter.
fn modified_letter(key: KeyEvent) -> bool {
    let modifiers = KeyModifiers::CONTROL | KeyModifiers::ALT;
    matches!(key.code, KeyCode::Char(_)) && key.modifiers.intersects(modifiers)
}
