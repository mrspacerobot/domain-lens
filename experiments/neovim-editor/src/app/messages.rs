//! Neovim's messages: screen updates, buffer changes and requests to save.

use std::time::Instant;

use rmpv::Value;

use super::{App, PING_EVERY, Ping};
use crate::document::{Document, Format, LineEnding};
use crate::rpc::{self, Message};

impl App {
    pub(super) fn on_message(&mut self, message: Message) -> bool {
        match message {
            Message::Notification { method, params } => self.on_notification(&method, params),
            Message::Request { id, method, params } => {
                let answer = match method.as_str() {
                    "save" => self.save(params),
                    _ => Value::from("unknown request"),
                };
                self.neovim.respond(id, answer);
                true
            }
            Message::Response { id, error, .. } => self.on_response(id, &error),
        }
    }

    fn on_response(&mut self, id: u64, error: &Value) -> bool {
        if self.quit_checked(id, error.is_nil()) {
            return true;
        }
        if matches!(self.ping, Ping::Sent { id: sent, .. } if sent == id) {
            let was_hung = !self.responding;
            self.responding = true;
            self.ping = Ping::Due(Instant::now() + PING_EVERY);
            return was_hung;
        }
        if !error.is_nil() {
            self.message = format!("Neovim: {error}");
        }
        !error.is_nil()
    }

    fn on_notification(&mut self, method: &str, params: Vec<Value>) -> bool {
        match method {
            "redraw" => return self.grid.apply(params),
            "nvim_buf_lines_event" => self.lines_changed(params),
            // A reload detaches; attaching again sends the whole buffer.
            "nvim_buf_detach_event" => {
                let mut params = params;
                params.extend([true.into(), Value::Map(Vec::new())]);
                self.neovim.request("nvim_buf_attach", params);
            }
            "format" => {
                if let Some(format) = params.first().and_then(|value| self.format(value)) {
                    self.source.set_format(format);
                }
            }
            "gutter" => {
                let width = params.first().and_then(Value::as_u64);
                self.gutter = width.unwrap_or(0) as u16;
            }
            "lost" => {
                self.buffer_lost = true;
                self.neovim.stop();
            }
            _ => {}
        }
        true
    }

    fn lines_changed(&mut self, params: Vec<Value>) {
        let mut params = params.into_iter().skip(2);
        let first = params.next().and_then(|value| value.as_u64());
        let last = params.next().and_then(|value| value.as_u64());
        let lines = params.next().and_then(rpc::array);
        if let (Some(first), Some(lines)) = (first, lines) {
            let lines = lines.into_iter().map(rpc::bytes).collect();
            let last = last.map(|last| last as usize);
            self.source.replace_lines(first as usize, last, lines);
        }
    }

    /// The format Neovim's buffer options describe.
    fn format(&self, value: &Value) -> Option<Format> {
        let flag = |name| rpc::field(value, name).and_then(Value::as_bool);
        let ending = match rpc::field(value, "fileformat")?.as_str()? {
            "dos" => LineEnding::CrLf,
            "unix" => LineEnding::Lf,
            _ => return None,
        };
        Some(Format {
            ending,
            final_newline: flag("eol")?,
            bom: flag("bomb")?,
            blank_is_empty: flag("empty").unwrap_or(self.source.document().format.blank_is_empty),
        })
    }

    fn opened_empty(&self) -> bool {
        let opened = Document::decode(&self.config.current);
        opened.is_ok_and(|document| document.format.blank_is_empty)
    }

    /// Returns nil, or why nothing was saved.
    fn save(&mut self, params: Vec<Value>) -> Value {
        let mut params = params.into_iter();
        let lines = params.next().and_then(rpc::array);
        let options = params.next();
        let format = options.as_ref().and_then(|value| self.format(value));
        let (Some(lines), Some(mut format)) = (lines, format) else {
            return "unsupported file format".into();
        };
        let emptied = options
            .as_ref()
            .and_then(|value| rpc::field(value, "empty"));
        format.blank_is_empty = emptied == Some(&true.into()) || self.opened_empty();
        let lines: Vec<Vec<u8>> = lines.into_iter().map(rpc::bytes).collect();
        // Neovim can split a character, for one with `v$`, Home, `A`. The file
        // was UTF-8 when opened, so it stays that way.
        if lines.iter().any(|line| std::str::from_utf8(line).is_err()) {
            let reason = "a character is broken (not UTF-8); undo and try again";
            self.message = format!("Not saved: {reason}");
            return reason.into();
        }
        if lines
            .iter()
            .any(|line| line.contains(&b'\n') || line.contains(&0))
        {
            let reason = "the buffer contains a NUL byte; remove it and try again";
            self.message = format!("Not saved: {reason}");
            return reason.into();
        }
        match self.source.save(Document { lines, format }) {
            Ok(()) => {
                self.message = "Saved the disposable copy.".to_owned();
                Value::Nil
            }
            Err(error) => {
                self.message = format!("Not saved: {error}");
                error.to_string().into()
            }
        }
    }
}
