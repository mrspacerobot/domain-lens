#![allow(dead_code)] // Each test binary uses its own part.

use a2ui_prototype::host::ReviewState;
use a2ui_prototype::resolve::View;
use a2ui_prototype::{decode, render, resolve};
use serde_json::{Value, json};

pub const SURFACE: &str = include_str!("../../surfaces/review.json");
pub const SPEC: &str = include_str!("../../../../SPEC.md");

pub fn surface() -> Value {
    serde_json::from_str(SURFACE).expect("surface is JSON")
}

pub fn with_components(components: Value) -> Value {
    let mut message = surface();
    message["createSurface"]["components"] = components;
    message
}

pub fn column(id: &str, children: &[&str]) -> Value {
    json!({ "id": id, "component": "Column", "children": children })
}

/// The SPEC section 6 message, exactly as written there.
pub fn spec_example() -> Value {
    let block = SPEC
        .split("```json")
        .skip(1)
        .filter_map(|rest| rest.split("```").next())
        .find(|block| block.contains("createSurface"))
        .expect("SPEC has an A2UI example");
    serde_json::from_str(block).expect("the SPEC example is JSON")
}

pub fn view(json: &str) -> View {
    match decode::decode(json) {
        Ok(surface) => resolve::resolve(&surface),
        Err(problem) => resolve::rejected(problem),
    }
}

pub fn screen(message: &Value) -> String {
    text(&view(&message.to_string()), 80, 24)
}

pub fn text(view: &View, width: u16, height: u16) -> String {
    render::to_text(view, &ReviewState::default(), width, height)
}

/// The screen with borders and wrapping removed, to find whole sentences.
pub fn prose(screen: &str) -> String {
    let words = screen.split(|c: char| c.is_whitespace() || c == '│');
    words
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
