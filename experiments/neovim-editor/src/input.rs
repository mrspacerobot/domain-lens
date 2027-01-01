//! Crossterm events as Neovim input.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::crossterm::event::{MouseButton, MouseEvent, MouseEventKind};

/// The key as standard controls take it, or `None` if they give it no meaning.
/// Neovim types the name of a key it does not know into the text, and reads
/// Alt as Esc, so only these reach it.
pub fn standard(event: KeyEvent) -> Option<KeyEvent> {
    let control = event.modifiers.contains(KeyModifiers::CONTROL);
    let shift = event.modifiers.contains(KeyModifiers::SHIFT);
    if event
        .modifiers
        .intersects(KeyModifiers::ALT | KeyModifiers::SUPER)
    {
        return None;
    }
    let unmodified = KeyEvent::new(event.code, KeyModifiers::NONE);
    match event.code {
        KeyCode::Char(letter) if control => "acsvxyz".contains(letter).then_some(event),
        KeyCode::Char(_) | KeyCode::Left | KeyCode::Right | KeyCode::Home | KeyCode::End => {
            Some(event)
        }
        KeyCode::Up | KeyCode::Down => (!(control && shift)).then_some(event),
        KeyCode::PageUp | KeyCode::PageDown => (!control).then_some(event),
        KeyCode::Enter | KeyCode::Backspace | KeyCode::Delete => Some(unmodified),
        KeyCode::Tab => (!control && !shift).then_some(event),
        KeyCode::F(4) => (!control).then_some(event),
        _ => None,
    }
}

/// The key in Neovim's notation, such as `<C-S-Left>`.
pub fn key(event: KeyEvent) -> Option<String> {
    if event.kind == KeyEventKind::Release {
        return None;
    }
    let (name, shift_matters) = match event.code {
        KeyCode::Char('<') => ("lt".to_owned(), false),
        KeyCode::Char(' ') => ("Space".to_owned(), true),
        KeyCode::Char(other) => (other.to_string(), false),
        KeyCode::F(number) => (format!("F{number}"), true),
        KeyCode::BackTab => return Some("<S-Tab>".to_owned()),
        code => (named(code)?.to_owned(), true),
    };
    let modifiers = modifier_prefix(event.modifiers, shift_matters);
    let plain = modifiers.is_empty() && name.chars().count() == 1;
    Some(if plain {
        name
    } else {
        format!("<{modifiers}{name}>")
    })
}

fn named(code: KeyCode) -> Option<&'static str> {
    Some(match code {
        KeyCode::Enter => "CR",
        KeyCode::Esc => "Esc",
        KeyCode::Tab => "Tab",
        KeyCode::Backspace => "BS",
        KeyCode::Delete => "Del",
        KeyCode::Insert => "Insert",
        KeyCode::Up => "Up",
        KeyCode::Down => "Down",
        KeyCode::Left => "Left",
        KeyCode::Right => "Right",
        KeyCode::Home => "Home",
        KeyCode::End => "End",
        KeyCode::PageUp => "PageUp",
        KeyCode::PageDown => "PageDown",
        _ => return None,
    })
}

fn modifier_prefix(held: KeyModifiers, shift_matters: bool) -> String {
    let names = [
        (KeyModifiers::CONTROL, "C-"),
        (KeyModifiers::ALT, "M-"),
        (KeyModifiers::SUPER, "D-"),
        (KeyModifiers::SHIFT, "S-"),
    ];
    names
        .into_iter()
        .filter(|(modifier, _)| held.contains(*modifier))
        // A shifted character already arrives as the other character.
        .filter(|(modifier, _)| shift_matters || *modifier != KeyModifiers::SHIFT)
        .map(|(_, name)| name)
        .collect()
}

/// The arguments of `nvim_input_mouse`: button, action and modifiers.
pub fn mouse(event: MouseEvent) -> Option<(&'static str, &'static str, String)> {
    let (button, action) = match event.kind {
        MouseEventKind::Down(button) => (button_name(button), "press"),
        MouseEventKind::Drag(button) => (button_name(button), "drag"),
        MouseEventKind::Up(button) => (button_name(button), "release"),
        MouseEventKind::ScrollUp => ("wheel", "up"),
        MouseEventKind::ScrollDown => ("wheel", "down"),
        MouseEventKind::ScrollLeft => ("wheel", "left"),
        MouseEventKind::ScrollRight => ("wheel", "right"),
        MouseEventKind::Moved => return None,
    };
    let modifiers = modifier_prefix(event.modifiers, true);
    Some((button, action, modifiers))
}

fn button_name(button: MouseButton) -> &'static str {
    match button {
        MouseButton::Left => "left",
        MouseButton::Right => "right",
        MouseButton::Middle => "middle",
    }
}

/// Terminals send a pasted newline as `\r`.
pub fn pasted(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}
