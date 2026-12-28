//! Feeds `../surfaces/review.json` and broken variants of it to the published
//! crates and prints what each does.

mod renderer_crate;
mod validation_crate;

use serde_json::{Value, json};

fn surface() -> Value {
    serde_json::from_str(include_str!("../../surfaces/review.json")).expect("surface is JSON")
}

/// The surface rewritten to the draft spelling that crate `a2ui` reads.
fn draft_surface() -> Value {
    let text = include_str!("../../surfaces/review.json")
        .replace("\"version\": \"1.0\"", "\"version\": \"v1.0\"")
        .replace("\"@path\"", "\"path\"");
    serde_json::from_str(&text).expect("surface is JSON")
}

fn with_components(components: Value) -> Value {
    let mut message = surface();
    message["createSurface"]["components"] = components;
    message
}

fn variants() -> Vec<(&'static str, Value)> {
    let mut old_version = surface();
    old_version["version"] = json!("0.9");
    let column =
        |children: Value| json!({"id": "root", "component": "Column", "children": children});
    vec![
        ("as written (1.0)", surface()),
        ("draft spelling (v1.0, path)", draft_surface()),
        ("version 0.9", old_version),
        (
            "unknown component",
            with_components(json!([{"id": "root", "component": "SystemMap"}])),
        ),
        (
            "missing child",
            with_components(json!([column(json!(["gone"]))])),
        ),
        ("cycle", with_components(json!([column(json!(["root"]))]))),
        (
            "control characters",
            with_components(json!([
                {"id": "root", "component": "Text", "text": "a\u{1b}[2Jb\u{202e}c"}
            ])),
        ),
    ]
}

fn main() {
    println!("== bindings");
    renderer_crate::probe_bindings();
    for (name, message) in variants() {
        println!("== {name}");
        validation_crate::probe(&message);
        validation_crate::probe_core(&message);
        renderer_crate::probe(&message);
    }
}
