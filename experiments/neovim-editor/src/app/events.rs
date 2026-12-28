//! Terminal events: the host's own keys, everything else on to Neovim.

use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::crossterm::event::{MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use rmpv::Value;

use super::{App, Controls, Quit, grid_size};
use crate::input;

impl App {
    pub fn on_terminal(&mut self, event: Event) -> bool {
        if matches!(&event, Event::Key(key) if key.kind == KeyEventKind::Release) {
            return false;
        }
        let moves_pointer = matches!(
            &event,
            Event::Mouse(MouseEvent {
                kind: MouseEventKind::Moved,
                ..
            })
        );
        let quitting = matches!(&event, Event::Key(key) if is_quit(*key));
        if !moves_pointer && !quitting {
            self.quitting = Quit::Idle;
        }
        match event {
            Event::Key(key) => self.on_key(key),
            Event::Paste(text) => self.paste(&text),
            Event::Mouse(mouse) => self.on_mouse(mouse),
            Event::Resize(..) | Event::FocusGained | Event::FocusLost => {}
        }
        true
    }

    fn on_key(&mut self, key: KeyEvent) {
        if is_quit(key) {
            if key.kind == KeyEventKind::Press {
                self.ask_to_quit();
            }
            return;
        }
        if key.code == KeyCode::F(2) {
            return self.toggle_controls();
        }
        let key = match self.controls {
            Controls::Standard => input::standard(key),
            Controls::Vim => Some(key),
        };
        if let Some(keys) = key.and_then(input::key) {
            self.message.clear();
            self.neovim.request("nvim_input", vec![keys.into()]);
        }
    }

    fn paste(&mut self, text: &str) {
        // Neovim would replace a selection with nothing.
        if text.is_empty() {
            return;
        }
        let whole = -1_i64;
        let params = vec![input::pasted(text).into(), false.into(), whole.into()];
        self.neovim.request("nvim_paste", params);
    }

    /// A drag keeps going outside the pane only if it started inside it.
    fn reaches_editor(&mut self, mouse: MouseEvent) -> bool {
        let inside = self.pane.contains((mouse.column, mouse.row).into());
        match mouse.kind {
            MouseEventKind::Down(_) => {
                self.pointer_held = inside;
                inside
            }
            MouseEventKind::Drag(_) | MouseEventKind::Up(_) => self.pointer_held,
            _ => inside,
        }
    }

    fn on_mouse(&mut self, mouse: MouseEvent) {
        if !self.reaches_editor(mouse) {
            return;
        }
        let Some((button, action, modifiers)) = input::mouse(mouse) else {
            return;
        };
        let (row, column) = self.cell_of(mouse);
        let default_grid = 0;
        let params = vec![
            button.into(),
            action.into(),
            modifiers.into(),
            default_grid.into(),
            row.into(),
            column.into(),
        ];
        self.neovim.request("nvim_input_mouse", params);
    }

    /// The cell of Neovim's screen under the pointer, or the nearest one.
    fn cell_of(&self, mouse: MouseEvent) -> (u16, u16) {
        let within = |at: u16, start: u16, length: u16| {
            at.saturating_sub(start).min(length.saturating_sub(1))
        };
        let row = within(mouse.row, self.pane.y, self.pane.height);
        // A click on the status column moves Neovim's cursor without Insert
        // mode noticing, and what is typed next cannot be undone. So it is sent
        // as a click on the first column of text.
        let column = within(mouse.column, self.pane.x, self.pane.width);
        (row, column.max(self.gutter))
    }

    /// Where the editor is drawn; Neovim's screen follows its size.
    pub fn set_pane(&mut self, pane: Rect) {
        if pane == self.pane {
            return;
        }
        self.pane = pane;
        let (width, height) = grid_size(pane);
        self.neovim
            .request("nvim_ui_try_resize", vec![width.into(), height.into()]);
    }

    pub(super) fn set_controls(&mut self, controls: Controls) {
        self.controls = controls;
        let code = "DomainLens.set(...)";
        let arguments = Value::Array(vec![controls.name().into()]);
        self.neovim
            .request("nvim_exec_lua", vec![code.into(), arguments]);
    }

    fn toggle_controls(&mut self) {
        self.controls = match self.controls {
            Controls::Standard => Controls::Vim,
            Controls::Vim => Controls::Standard,
        };
        // One piece of input, so the switch happens after what was typed before
        // it and after a half-typed command has ended.
        let keys = format!(
            "<C-\\><C-N><Cmd>lua DomainLens.set('{}')<CR>",
            self.controls.name()
        );
        self.neovim.request("nvim_input", vec![keys.into()]);
    }

    fn ask_to_quit(&mut self) {
        if !self.responding {
            // Ends the hung process; `on_exit` then restores the edits.
            self.neovim.stop();
            return;
        }
        match self.quitting {
            Quit::Idle => self.check_quit(),
            Quit::Confirm => self.quit = true,
            Quit::Checking(_) => {
                self.quitting = Quit::Confirm;
                self.message =
                    "Neovim has not confirmed the edits. Ctrl+Q again discards them.".to_owned();
            }
        }
    }

    fn check_quit(&mut self) {
        // Input and paste can finish after the host receives Ctrl+Q. A
        // deferred RPC lets their buffer notifications reach us first.
        let args = vec!["return nil".into(), Value::Array(Vec::new())];
        let id = self.neovim.request("nvim_exec_lua", args);
        self.quitting = Quit::Checking(id);
        self.message = "Checking for unsaved edits.".to_owned();
    }

    pub(super) fn quit_checked(&mut self, id: u64, confirmed: bool) -> bool {
        if self.quitting != Quit::Checking(id) {
            return false;
        }
        if confirmed && !self.source.dirty() {
            self.quit = true;
        } else {
            self.quitting = Quit::Confirm;
            self.message = "Unsaved edits may be present. Ctrl+Q again discards them.".to_owned();
        }
        true
    }
}

fn is_quit(key: KeyEvent) -> bool {
    key.code == KeyCode::Char('q') && key.modifiers == KeyModifiers::CONTROL
}
