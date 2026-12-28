//! Draws a [`View`]. The header and footer belong to Domain Lens; only the
//! body between them holds what the agent composed.

use domain_lens::model::flow::{FlagKind, FlagLevel, FlagOrigin};
use ratatui::backend::TestBackend;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block as Border, Paragraph};
use ratatui::{Frame, Terminal};

use crate::host::ReviewState;
use crate::resolve::{Block, FlagRow, Flags, View};
use crate::safe_text::SafeText;

/// Marks text the agent wrote, so it cannot pass for the list or a notice.
const AGENT: &str = "┆ ";
const KEYS: &str = "up/down: scroll · next/previous: choose a flag · mark: looked at";
const FLAGS_ABOVE: &str = "↑ The review flags are listed at the top.";

/// The body's lines and where the selected flag sits among them.
#[derive(Default)]
struct Body {
    lines: Vec<Line<'static>>,
    selected: Option<(usize, usize)>,
    width: usize,
}

impl Body {
    fn push_agent(&mut self, indent: usize, text: &SafeText) {
        let room = self.width.saturating_sub(indent + columns(AGENT));
        for line in wrap(text.as_str(), room) {
            self.lines
                .push(Line::raw(format!("{:indent$}{AGENT}{line}", "")));
        }
    }

    /// Every line of a notice is marked: a notice quotes agent text, and a
    /// wrapped line of it must not read as part of the screen's own list.
    fn push_notice(&mut self, text: &str) {
        for line in wrap(text, self.width.saturating_sub(2)) {
            self.lines.push(Line::styled(format!("! {line}"), bold()));
        }
    }

    fn push(&mut self, indent: usize, text: &str, style: Style) {
        for line in wrap(text, self.width.saturating_sub(indent)) {
            let padded = format!("{:indent$}{line}", "");
            self.lines.push(Line::styled(padded, style));
        }
    }
}

pub fn render(frame: &mut Frame, view: &View, state: &ReviewState) {
    let [header, body, footer] = areas(frame.area());
    frame.render_widget(Line::styled(summary(view, state), bold()), header);
    let border = Border::bordered().title(" surface from the agent ");
    let inner = border.inner(body);
    let content = content(view, state, usize::from(inner.width));
    let top = top(&content, state, usize::from(inner.height));
    let visible: Vec<_> = content.lines.into_iter().skip(top).collect();
    frame.render_widget(Paragraph::new(visible).block(border), body);
    frame.render_widget(Line::raw(KEYS), footer);
}

/// Header, body and footer.
fn areas(screen: Rect) -> [Rect; 3] {
    Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(screen)
}

/// Moves the body up (negative) or down on a screen of `size`, never past
/// either end.
pub fn scroll_by(state: &mut ReviewState, view: &View, size: (u16, u16), lines: isize) {
    let [_, body, _] = areas(Rect::new(0, 0, size.0, size.1));
    let inner = Border::bordered().inner(body);
    let content = content(view, state, usize::from(inner.width));
    let height = usize::from(inner.height);
    let moved = top(&content, state, height).saturating_add_signed(lines);
    state.scroll = Some(moved.min(last_top(&content, height)));
}

/// Renders into an off-screen terminal and returns its rows as text.
pub fn to_text(view: &View, state: &ReviewState, width: u16, height: u16) -> String {
    let Ok(mut terminal) = Terminal::new(TestBackend::new(width, height));
    let Ok(_) = terminal.draw(|frame| render(frame, view, state));
    let buffer = terminal.backend().buffer();
    let rows = buffer.content.chunks(usize::from(width.max(1)));
    rows.map(|row| {
        let line: String = row.iter().map(|cell| cell.symbol()).collect();
        format!("{}\n", line.trim_end())
    })
    .collect()
}

/// Counts that stay on screen wherever the layout puts the list.
fn summary(view: &View, state: &ReviewState) -> String {
    let problems = view.blocks.iter().filter(|b| matches!(b, Block::Notice(_)));
    let flags = match &view.flags {
        Flags::Unavailable => "flags unavailable".to_owned(),
        Flags::Listed(rows) if rows.is_empty() => "the agent raised no flags".to_owned(),
        Flags::Listed(rows) => counts(rows, state),
    };
    match problems.count() {
        0 => format!("Domain Lens · {flags}"),
        n => format!("Domain Lens · {flags} · problems: {n}"),
    }
}

fn counts(rows: &[FlagRow], state: &ReviewState) -> String {
    let first = rows
        .iter()
        .filter(|r| r.level == FlagLevel::LookFirst)
        .count();
    let seen = rows.iter().filter(|r| state.is_looked_at(&r.id)).count();
    let check = rows.len() - first;
    format!("flags: {first} look first, {check} check, {seen} looked at")
}

fn content(view: &View, state: &ReviewState, width: usize) -> Body {
    let mut body = Body {
        width,
        ..Body::default()
    };
    for block in &view.blocks {
        match block {
            Block::Text(text) => body.push_agent(0, text),
            Block::Notice(problem) => body.push_notice(&problem.to_string()),
            Block::Flags => flag_list(&mut body, &view.flags, state),
            Block::FlagsAbove => body.push(0, FLAGS_ABOVE, Style::new()),
        }
        body.push(0, "", Style::new());
    }
    body
}

fn flag_list(body: &mut Body, flags: &Flags, state: &ReviewState) {
    body.push(0, "REVIEW FLAGS", bold());
    match flags {
        Flags::Unavailable => {
            body.push(2, "Unavailable. This does not mean there are none.", bold());
        }
        Flags::Listed(rows) if rows.is_empty() => {
            let text = "The agent raised none. This is not a sign that the branch is safe.";
            body.push(2, text, Style::new());
        }
        Flags::Listed(rows) => {
            for (at, row) in rows.iter().enumerate() {
                flag(body, row, state, state.selected == Some(at));
            }
        }
    }
}

fn flag(body: &mut Body, row: &FlagRow, state: &ReviewState, selected: bool) {
    let start = body.lines.len();
    let marker = if selected { ">" } else { " " };
    let seen = if state.is_looked_at(&row.id) {
        "  [looked at]"
    } else {
        ""
    };
    let (level, kind, origin) = (level(row.level), kind(row.kind), origin(row.origin));
    let head = format!("{marker} {level} · {kind} · raised by the {origin}{seen}");
    body.push(0, &head, if selected { reversed() } else { bold() });
    body.push(4, row.target.as_str(), Style::new());
    if let Some(source) = &row.source {
        body.push(4, source.as_str(), Style::new());
    }
    body.push_agent(4, &row.reason);
    if selected {
        body.selected = Some((start, body.lines.len()));
    }
}

/// The first line shown: where the developer scrolled to, or else only as far
/// down as the selected flag needs.
fn top(body: &Body, state: &ReviewState, height: usize) -> usize {
    let follow = body
        .selected
        .map_or(0, |(start, end)| end.saturating_sub(height).min(start));
    state.scroll.unwrap_or(follow).min(last_top(body, height))
}

fn last_top(body: &Body, height: usize) -> usize {
    // The last line is the space after the last block.
    body.lines.len().saturating_sub(height + 1)
}

/// Greedy word wrap by terminal columns. Long words are split.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(2);
    text.split('\n')
        .flat_map(|paragraph| wrap_paragraph(paragraph, width))
        .collect()
}

fn wrap_paragraph(paragraph: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in paragraph.split(' ') {
        add_word(&mut lines, word, width);
    }
    lines
}

fn add_word(lines: &mut Vec<String>, word: &str, width: usize) {
    let used = lines.last().map_or(0, |line| columns(line));
    let gap = usize::from(used > 0);
    if used + gap + columns(word) <= width {
        let line = lines.last_mut().expect("never empty");
        line.push_str(&" ".repeat(gap));
        line.push_str(word);
        return;
    }
    if used > 0 {
        lines.push(String::new());
    }
    for c in word.chars() {
        let line = lines.last_mut().expect("never empty");
        if columns(line) + columns(c.encode_utf8(&mut [0; 4])) > width {
            lines.push(String::new());
        }
        lines.last_mut().expect("never empty").push(c);
    }
}

fn columns(text: &str) -> usize {
    unicode_width::UnicodeWidthStr::width(text)
}

fn bold() -> Style {
    Style::new().add_modifier(Modifier::BOLD)
}

fn reversed() -> Style {
    Style::new().add_modifier(Modifier::REVERSED)
}

fn level(level: FlagLevel) -> &'static str {
    match level {
        FlagLevel::LookFirst => "LOOK FIRST",
        FlagLevel::Check => "CHECK",
    }
}

fn kind(kind: FlagKind) -> &'static str {
    match kind {
        FlagKind::Risk => "risk",
        FlagKind::Question => "question",
        FlagKind::Duplication => "duplication",
        FlagKind::Pattern => "pattern",
    }
}

fn origin(origin: FlagOrigin) -> &'static str {
    match origin {
        FlagOrigin::ImplementingAgent => "implementing agent",
        FlagOrigin::CodeReviewAgent => "code review agent",
    }
}
