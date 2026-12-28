//! Key bindings. Standard controls are the default; Vim is opt-in (F2).

mod standard;
mod vim;

use ratatui::crossterm::event::KeyEvent;

use crate::editor::{Controls, Editor};

impl Editor {
    /// Handles an editing key. Application keys (save, quit, paging) are
    /// taken by the app before this.
    pub fn handle_key(&mut self, key: KeyEvent) {
        match self.controls {
            Controls::Standard => self.standard_key(key),
            Controls::Vim(mode) => self.vim_key(mode, key),
        }
    }
}
