//! Random keys, pastes, clicks and page moves over small sources, in both kinds
//! of controls. The seed is fixed; a failure names its run and last events.

mod common;

use common::{Harness, Setup};
use neovim_editor::app::Controls;
use ratatui::crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use rmpv::Value;

const RUNS: u64 = 60;
const STEPS: usize = 60;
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
/// No `:`, `!` or `Z`: command lines and quitting are tested on their own.
const LETTERS: &str = "hjklwbggGiaIAoOvVxxddyypPu0$ cerz.nq@<>\u{301}é雪";
const CONTROLS: &str = "acxvzyrduwn";
const NAMED: [KeyCode; 13] = [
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
            12 => key(self.pick(&NAMED[5..]), KeyModifiers::CONTROL),
            13 => key(self.letter(CONTROLS), KeyModifiers::CONTROL),
            14 | 15 => Event::Paste(self.pick(&PASTES).to_owned()),
            16..=18 => self.mouse(),
            _ => key(KeyCode::F(2), KeyModifiers::NONE),
        }
    }

    fn mouse(&mut self) -> Event {
        let kind = self.pick(&[
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::Drag(MouseButton::Left),
            MouseEventKind::Up(MouseButton::Left),
            MouseEventKind::ScrollUp,
            MouseEventKind::ScrollDown,
        ]);
        let shift = [KeyModifiers::NONE, KeyModifiers::NONE, KeyModifiers::SHIFT];
        Event::Mouse(MouseEvent {
            kind,
            column: 25 + self.below(55) as u16,
            row: self.below(10) as u16,
            modifiers: self.pick(&shift),
        })
    }
}

fn key(code: KeyCode, modifiers: KeyModifiers) -> Event {
    Event::Key(KeyEvent::new(code, modifiers))
}

/// Neovim can split a character. The host must then refuse to save.
fn saves_a_broken_character(h: &mut Harness) -> Option<bool> {
    let line = |line: &Vec<u8>| std::str::from_utf8(line).is_err();
    if !h.app.source.document().lines.iter().any(line) {
        return None;
    }
    let before = h.file();
    h.lua("vim.cmd('silent! write!')");
    Some(h.file() != before)
}

/// The host's copy must be Neovim's buffer, and no baseline text may be in it.
fn broken(h: &mut Harness) -> Option<String> {
    let held = h.lua("return table.concat(vim.api.nvim_buf_get_lines(0, 0, -1, false), '\\n')");
    let copy = h.app.source.document().lines.join(&b'\n');
    let held = match held {
        Value::String(text) => text.into_bytes(),
        other => other.to_string().into_bytes(),
    };
    if held != copy {
        return Some(format!("host copy {copy:?} is not the buffer {held:?}"));
    }
    String::from_utf8_lossy(&held)
        .contains(MARK)
        .then(|| "baseline text in the buffer".to_owned())
}

/// Takes every change back with the undo key of the controls in use.
fn undo_everything(h: &mut Harness) {
    h.press(KeyCode::Esc);
    h.key(KeyCode::Char('\\'), KeyModifiers::CONTROL);
    h.ctrl('n');
    for _ in 0..STEPS * 2 {
        if h.lua("return vim.fn.undotree().seq_cur").as_u64() == Some(0) {
            break;
        }
        match h.app.controls {
            Controls::Standard => h.ctrl('z'),
            Controls::Vim => h.typed("u"),
        }
    }
}

/// Undoes everything, saves, and looks for baseline text in every register.
fn broken_at_end(h: &mut Harness, original: &str) -> Option<String> {
    undo_everything(h);
    let registers = h.lua("return vim.fn.execute('registers') .. vim.fn.getreg('+')");
    if registers.to_string().contains(MARK) {
        return Some(format!("baseline text in a register: {registers}"));
    }
    h.lua("vim.cmd('silent write!')");
    let file = h.file();
    (file != original.as_bytes())
        .then(|| format!("after undoing everything the file is {file:?}, not {original:?}"))
}

fn run(number: u64) -> Result<(), String> {
    let mut random = Random(0x9E37_79B9_7F4A_7C15 ^ (number + 1));
    let source = random.pick(&SOURCES);
    let baseline = format!("{MARK} gone\n{source}\n{MARK} also gone\n");
    let setup = match number % 2 {
        0 => Setup::standard(source),
        _ => Setup::vim(source),
    };
    let mut h = setup.against(&baseline).sized((80, 10)).start();
    let mut events = Vec::new();
    let fail = |problem: String, events: &[Event]| {
        let last = events.iter().rev().take(6).rev().collect::<Vec<_>>();
        let step = events.len();
        Err(format!(
            "run {number}, step {step}, {source:?}: {problem}\n{last:?}"
        ))
    };
    for _ in 0..STEPS {
        let event = random.event();
        events.push(event.clone());
        h.app.on_terminal(event);
        if !h.settle() {
            continue;
        }
        if let Some(problem) = broken(&mut h) {
            return fail(problem, &events);
        }
        match saves_a_broken_character(&mut h) {
            Some(true) => return fail("saved a broken character".to_owned(), &events),
            Some(false) => return Ok(()),
            None => {}
        }
    }
    match broken_at_end(&mut h, source) {
        Some(problem) => fail(problem, &events),
        None => Ok(()),
    }
}

#[test]
fn random_editing_keeps_the_invariants() {
    let failures: Vec<String> = (0..RUNS).filter_map(|number| run(number).err()).collect();
    let first = failures.iter().take(5).cloned().collect::<Vec<_>>();
    assert!(
        failures.is_empty(),
        "{} failing runs\n{}",
        failures.len(),
        first.join("\n")
    );
}
