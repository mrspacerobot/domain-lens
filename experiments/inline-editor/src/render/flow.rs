//! The static flow from example-flow.json: names and what is sent and returned.

use domain_lens::model::decode;
use domain_lens::model::flow::{Edge, EdgeKind, FlowDocument, NodeId, TypeText};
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
        let document: FlowDocument = decode(EXAMPLE)?;
        let flow = &document.flows[0];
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
    let (caller, label, data, style) = if edge.kind == EdgeKind::Return {
        let data = returned(edge);
        (&edge.to, "\u{2191} RETURN", data, theme::response())
    } else {
        (&edge.from, "\u{2193} SEND", sent(edge), theme::request())
    };
    (caller == node).then(|| Line::styled(format!(" {label} {data}"), style))
}

fn sent(edge: &Edge) -> String {
    let Some(inputs) = &edge.inputs else {
        return "?".to_owned();
    };
    let inputs = inputs
        .iter()
        .map(|input| format!("{}: {}", input.name, type_name(&input.type_text)));
    inputs.collect::<Vec<_>>().join(", ")
}

fn returned(edge: &Edge) -> String {
    let output = edge.output.as_ref();
    output.map_or("?".to_owned(), |output| type_name(&output.type_text))
}

fn type_name(text: &TypeText) -> String {
    text.clone().into()
}

impl Widget for &Flow {
    fn render(self, area: Rect, buffer: &mut Buffer) {
        let text = Text::from(self.lines.clone());
        let paragraph = ratatui::widgets::Paragraph::new(text);
        paragraph.wrap(Wrap { trim: false }).render(area, buffer);
    }
}
