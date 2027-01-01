//! The file under review as the host holds it: what Neovim's buffer contains
//! now, and what was last saved. Only the host writes.

use std::io;

use crate::document::{Document, Format};
use crate::fixture::Fixture;

pub struct Source {
    pub fixture: Fixture,
    /// A copy of Neovim's buffer, so unsaved edits survive Neovim.
    document: Document,
    saved: Vec<u8>,
    dirty: bool,
}

impl Source {
    pub fn new(fixture: Fixture, bytes: &[u8], document: Document) -> Self {
        Self {
            fixture,
            document,
            saved: bytes.to_vec(),
            dirty: false,
        }
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    pub fn saved_bytes(&self) -> &[u8] {
        &self.saved
    }

    pub fn dirty(&self) -> bool {
        self.dirty
    }

    pub fn save(&mut self, document: Document) -> io::Result<()> {
        let bytes = document.encode();
        self.document = document;
        let written = self.fixture.save(&bytes);
        if written.is_ok() {
            self.saved = bytes;
        }
        self.compare();
        written
    }

    /// Applies a buffer change. `last` is `None` for the whole rest of it.
    pub fn replace_lines(&mut self, first: usize, last: Option<usize>, lines: Vec<Vec<u8>>) {
        let held = self.document.lines.len();
        let first = first.min(held);
        let last = last.unwrap_or(held).clamp(first, held);
        self.document.lines.splice(first..last, lines);
        // Neovim reports deleting every line as leaving none, but a buffer
        // always keeps one empty line.
        if self.document.lines.is_empty() {
            self.document.lines.push(Vec::new());
        }
        self.compare();
    }

    pub fn set_format(&mut self, format: Format) {
        self.document.format = format;
        self.compare();
    }

    fn compare(&mut self) {
        self.dirty = self.document.encode() != self.saved;
    }
}
