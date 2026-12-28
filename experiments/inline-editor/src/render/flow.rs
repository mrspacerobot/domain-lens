//! The static flow from example-flow.json: names and what is sent and returned.

use domain_lens::flow::compat::adapt_v1;
use domain_lens::model::flow::{Edge, EdgeKind, NodeId};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Text};
use ratatui::widgets::{Widget, Wrap};

use super::theme;

const EXAMPLE: &str = include_str!("../../../../example-flow.json");

pub struct Flow {
    lines: Vec<Line<'static>>,
}

impl Flow {
    pub fn example() -> Result<Self, domain_lens::model::DecodeError> {
        let flow = adapt_v1(EXAMPLE)?.flow;
        let mut lines = Vec::new();
        for node in &flow.nodes {
            lines.push(Line::styled(format!("[ {} ]", node.label), theme::accent()));
            lines.extend(
                flow.edges
                    .iter()
                    .filter_map(|edge| edge_line(edge, &node.id)),
            );
        }
        Ok(Self { lines })
    }
}

/// The edges between this node and the next: its call, and the reply to it.
fn edge_line(edge: &Edge, node: &NodeId) -> Option<Line<'static>> {
    let data = edge.data.as_deref().unwrap_or("?");
    let returns = edge.kind == EdgeKind::Return;
    let (caller, label, style) = if returns {
        (&edge.to, "\u{2191} RETURN", theme::response())
    } else {
        (&edge.from, "\u{2193} SEND", theme::request())
    };
    (caller == node).then(|| Line::styled(format!(" {label} {data}"), style))
}

impl Widget for &Flow {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let text = Text::from(self.lines.clone());
        let paragraph = ratatui::widgets::Paragraph::new(text);
        paragraph.wrap(Wrap { trim: false }).render(area, buffer);
    }
}
