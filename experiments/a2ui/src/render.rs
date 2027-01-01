//! Draws a [`View`]. The header and footer belong to Domain Lens; only the
//! body between them holds what the agent composed.

use domain_lens::model::flow::{FlagKind, FlagLevel, FlagOrigin};
use ratatui::backend::TestBackend;
use ratatui::buffer::Cell;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block as Border, Paragraph};
use ratatui::{Frame, Terminal};

use crate::host::ReviewState;
use crate::problem::Problem;
use crate::resolve::{Block, FlagRow, Flags, View};
use crate::safe_text::AgentText;
use crate::wrap::{columns, wrap};

const KEYS: &str = "up/down: scroll · next/previous: choose a flag · mark: looked at";
/// The fewest columns inside the border at which a flag can be told from another:
/// the widest field label (14), the agent mark (2), and one wide character (2).
/// Narrower, the field lines are cut off before the agent's text.
const MIN_BODY_WIDTH: usize = 18;
const FLAGS_ABOVE: &str = "↑ The review flags are listed at the top.";

/// The body's lines and where the selected flag sits among them.
#[derive(Default)]
struct Body {
    lines: Vec<Line<'static>>,
    selected: Option<Selected>,
    width: usize,
}

/// Line numbers of the selected flag.
#[derive(Clone, Copy)]
struct Selected {
    start: usize,
    /// Past the lines that say which flag it is; the reason follows.
    named: usize,
    end: usize,
}

impl Body {
    /// The only way agent text gets into the body.
    fn push_agent(&mut self, label: &str, text: &AgentText) {
        let lines = text.marked(label, self.width);
        self.lines.extend(lines.into_iter().map(Line::raw));
    }

    /// Every line of a notice starts with `!`; what it quotes is marked.
    fn push_notice(&mut self, problem: &Problem) {
        let (sentence, quoted) = problem.message();
        for line in wrap(&sentence, self.width.saturating_sub(2)) {
            self.lines.push(Line::styled(format!("! {line}"), bold()));
        }
        for (label, text) in quoted {
            self.push_agent(&format!("!   {label} "), text);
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
    let (content, height) = laid_out(state, view, size);
    let moved = top(&content, state, height).saturating_add_signed(lines);
    state.scroll = Some(moved.min(last_top(&content, height)));
}

/// Whether the developer can see which flag is selected: the body is at least
/// [`MIN_BODY_WIDTH`] wide, and either the lines that name the flag are all on
/// screen or the screen holds nothing but that flag.
pub fn selected_in_view(state: &ReviewState, view: &View, size: (u16, u16)) -> bool {
    let (content, height) = laid_out(state, view, size);
    let first = top(&content, state, height);
    let past = first + height;
    content.selected.is_some_and(|flag| {
        let named = first <= flag.start && flag.named <= past;
        let inside = flag.start <= first && past <= flag.end;
        content.width >= MIN_BODY_WIDTH && height > 0 && (named || inside)
    })
}

/// The body as drawn on a screen of `size`, and how many lines of it fit.
fn laid_out(state: &ReviewState, view: &View, size: (u16, u16)) -> (Body, usize) {
    let [_, body, _] = areas(Rect::new(0, 0, size.0, size.1));
    let inner = Border::bordered().inner(body);
    let content = content(view, state, usize::from(inner.width));
    (content, usize::from(inner.height))
}

/// Renders into an off-screen terminal and returns its rows as text.
pub fn to_text(view: &View, state: &ReviewState, width: u16, height: u16) -> String {
    let Ok(mut terminal) = Terminal::new(TestBackend::new(width, height));
    let Ok(_) = terminal.draw(|frame| render(frame, view, state));
    let buffer = terminal.backend().buffer();
    let rows = buffer.content.chunks(usize::from(width.max(1)));
    rows.map(|row| format!("{}\n", row_text(row).trim_end()))
        .collect()
}

/// A wide character fills its own cell and the next; the next is skipped, so
/// the row is as wide as the screen.
fn row_text(row: &[Cell]) -> String {
    let mut text = String::new();
    let mut covered = 0;
    for cell in row {
        if covered == 0 {
            text.push_str(cell.symbol());
            covered = columns(cell.symbol()).max(1);
        }
        covered -= 1;
    }
    text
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
    let seen = rows.iter().filter(|r| state.is_looked_at(&r.id.0)).count();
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
            Block::Text(text) => body.push_agent("", text),
            Block::Notice(problem) => body.push_notice(problem),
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
    let seen = if state.is_looked_at(&row.id.0) {
        "  [looked at]"
    } else {
        ""
    };
    let (level, kind, origin) = (level(row.level), kind(row.kind), origin(row.origin));
    let head = format!("{marker} {level} · {kind} · raised by the {origin}{seen}");
    body.push(0, &head, if selected { reversed() } else { bold() });
    flag_fields(body, row);
    let named = body.lines.len();
    body.push_agent("    ", &row.reason);
    if selected {
        let end = body.lines.len();
        body.selected = Some(Selected { start, named, end });
    }
}

/// What the flag points at, one labelled field to a line.
fn flag_fields(body: &mut Body, row: &FlagRow) {
    let fields = [
        ("component", &row.node),
        ("flow", &row.flow),
        ("file", &row.file),
        ("source", &row.source),
    ];
    for (label, text) in fields {
        if let Some(text) = text {
            body.push_agent(&format!("    {label:<9} "), text);
        }
    }
}

/// The first line shown: where the developer scrolled to, or else only as far
/// down as the selected flag needs.
fn top(body: &Body, state: &ReviewState, height: usize) -> usize {
    let follow = body
        .selected
        .map_or(0, |flag| flag.end.saturating_sub(height).min(flag.start));
    state.scroll.unwrap_or(follow).min(last_top(body, height))
}

fn last_top(body: &Body, height: usize) -> usize {
    // The last line is the space after the last block.
    body.lines.len().saturating_sub(height + 1)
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
