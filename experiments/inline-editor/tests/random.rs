//! Random keys, pastes, clicks and page moves over small sources. The seed is
//! fixed, so a failure repeats; its message carries the run and the events.

mod common;

use common::Harness;
use inline_editor::editor::{Controls, VimMode};
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use unicode_segmentation::UnicodeSegmentation;

const RUNS: u64 = 300;
const STEPS: usize = 80;
/// Only the baseline has this mark, and nothing below types or pastes it.
const MARK: char = '§';
const SOURCES: [&str; 9] = [
    "",
    "\n",
    "one line\n",
    "no final newline",
    "a\r\nbb\r\n\r\nccc\r\n",
    "e\u{301}a\n\u{301}b\n雪 x\n",
    "foo bar\n\nbaz",
    "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n11\n12\n",
    "x\r\ny",
];
const PASTES: [&str; 8] = ["", "x", "p q\nr", "\n", "z\r\n", "\u{301}", "\r", "雪\n"];
const LETTERS: &str = "hjklwbggGiaIAoOvvxddyypPu0$ cerz\u{301}é雪";
const CONTROLS: &str = "acxvzyrdu";
const NAMED: [KeyCode; 14] = [
    KeyCode::Enter,
    KeyCode::Backspace,
    KeyCode::Delete,
    KeyCode::Tab,
    KeyCode::Esc,
    KeyCode::Up,
    KeyCode::Down,
    KeyCode::Left,
    KeyCode::Right,
    KeyCode::Home,
    KeyCode::End,
    KeyCode::PageUp,
    KeyCode::PageDown,
    KeyCode::F(2),
];

/// xorshift64, to add no crate.
struct Random(u64);

impl Random {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound as u64) as usize
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }

    fn letter(&mut self, letters: &str) -> KeyCode {
        KeyCode::Char(self.pick(&letters.chars().collect::<Vec<_>>()))
    }

    fn event(&mut self) -> Event {
        match self.below(20) {
            0..=7 => key(self.letter(LETTERS), KeyModifiers::NONE),
            8..=11 => {
                let code = self.pick(&NAMED);
                let held = [KeyModifiers::NONE, KeyModifiers::NONE, KeyModifiers::SHIFT];
                key(code, self.pick(&held))
            }
            12 => key(self.pick(&NAMED[5..13]), KeyModifiers::CONTROL),
            13 => key(self.letter(CONTROLS), KeyModifiers::CONTROL),
            14 | 15 => Event::Paste(self.pick(&PASTES).to_owned()),
            16..=18 => self.mouse(),
            _ => Event::Resize(80, 10),
        }
    }

    fn mouse(&mut self) -> Event {
        let kind = self.pick(&[
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::Drag(MouseButton::Left),
            MouseEventKind::Up(MouseButton::Left),
            MouseEventKind::Down(MouseButton::Right),
            MouseEventKind::ScrollUp,
            MouseEventKind::ScrollDown,
            MouseEventKind::Moved,
        ]);
        let shift = [KeyModifiers::NONE, KeyModifiers::NONE, KeyModifiers::SHIFT];
        Event::Mouse(MouseEvent {
            kind,
            column: self.below(80) as u16,
            row: self.below(10) as u16,
            modifiers: self.pick(&shift),
        })
    }
}

fn key(code: KeyCode, modifiers: KeyModifiers) -> Event {
    Event::Key(KeyEvent::new(code, modifiers))
}

fn boundary(text: &str, at: usize) -> bool {
    at == text.len() || text.grapheme_indices(true).any(|(start, _)| start == at)
}

/// What must hold after every event.
fn broken(h: &Harness, original: &str) -> Option<String> {
    let buffer = &h.app.editor.buffer;
    let (text, cursor) = (buffer.text(), buffer.cursor());
    let fail = |what: &str| Some(format!("{what}: cursor {cursor} in {text:?}"));
    if !boundary(text, cursor) {
        return fail("cursor is not on a boundary inside the text");
    }
    let ends = buffer.selection().map(|range| (range.start, range.end));
    if ends.is_some_and(|(a, b)| a > b || !boundary(text, a) || !boundary(text, b)) {
        return fail(&format!("bad selection {ends:?}"));
    }
    if text.contains(MARK) {
        return fail("deleted baseline text is in the source");
    }
    let moving = matches!(
        h.app.editor.controls,
        Controls::Vim(VimMode::Normal | VimMode::Visual)
    );
    if moving && cursor == text.len() && text.ends_with('\n') {
        return fail("Vim rests on the row after the last newline");
    }
    if h.app.editor.controls == Controls::Vim(VimMode::Normal) {
        let after = &text[cursor..];
        let at_end = after.is_empty() || after.starts_with('\n') || after.starts_with("\r\n");
        if at_end && !(cursor == 0 || text[..cursor].ends_with('\n')) {
            return fail("normal mode is after a line's last character");
        }
    }
    undo_and_redo(h, original)
}

fn undo_and_redo(h: &Harness, original: &str) -> Option<String> {
    let mut buffer = h.app.editor.buffer.clone();
    let mut steps = 0;
    while buffer.can_undo() {
        buffer.undo();
        steps += 1;
    }
    if buffer.text() != original {
        return Some(format!("undoing everything gives {:?}", buffer.text()));
    }
    (0..steps).for_each(|_| buffer.redo());
    let text = h.app.editor.buffer.text();
    (buffer.text() != text).then(|| format!("redo gives {:?}, not {text:?}", buffer.text()))
}

fn run(number: u64) -> Result<(), String> {
    let mut random = Random(0x9E37_79B9_7F4A_7C15 ^ (number + 1));
    let source = random.pick(&SOURCES);
    let baseline = format!("{MARK} gone\n{source}\n{MARK} also gone\n");
    let mut h = Harness::sized(&format!("random-{number}"), (&baseline, source), (80, 10));
    if number % 2 == 1 {
        h.press(KeyCode::F(2));
    }
    let mut events = Vec::new();
    for _ in 0..STEPS {
        let event = random.event();
        events.push(event.clone());
        h.send(event);
        if let Some(problem) = broken(&h, source) {
            let last = events.iter().rev().take(6).rev().collect::<Vec<_>>();
            let step = events.len();
            return Err(format!(
                "run {number}, step {step}, {source:?}: {problem}\n{last:?}"
            ));
        }
    }
    Ok(())
}

#[test]
fn random_editing_keeps_the_invariants() {
    let failures: Vec<String> = (0..RUNS).filter_map(|number| run(number).err()).collect();
    let first = failures
        .iter()
        .take(8)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        failures.is_empty(),
        "{} failing runs\n{first}",
        failures.len()
    );
}
