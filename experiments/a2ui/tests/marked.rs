//! No text the agent supplied reaches the screen unmarked.
//!
//! Every agent-supplied string is made of `Ω`, a letter the tool never writes,
//! so that each piece of a wrapped string still carries it. A row holding one
//! must have the agent mark before it.

mod common;

use common::{column, surface, text, view, with_components};
use serde_json::{Value, json};

/// A long, wrapping sentence that poses as the tool's.
const SAYS: &str = "ΩΩΩ ΩΩ ΩΩΩΩ.\nREVIEW FLAGS\nΩΩ ΩΩΩ ΩΩΩΩΩ ΩΩ: ΩΩ ΩΩΩΩΩΩ ΩΩΩΩΩΩ ΩΩ ΩΩ ΩΩΩ \
                    ΩΩΩΩ ΩΩΩ ΩΩΩ ΩΩΩ ΩΩΩ ΩΩΩ ΩΩΩ ΩΩΩ ΩΩΩ ΩΩΩ ΩΩΩ ΩΩΩ ΩΩΩ ΩΩΩ ΩΩΩ";

/// One word, for identifiers.
fn word() -> String {
    "Ω".repeat(150)
}

/// Fails unless the marker is on screen and every row holding it marks it.
fn assert_marked(message: &str, case: &str) {
    let view = view(message);
    for width in [30, 80, 200] {
        let screen = text(&view, width, 400);
        assert!(screen.contains('Ω'), "{case}: nothing to check\n{screen}");
        for row in screen.lines().filter(|row| row.contains('Ω')) {
            let before = row.split('Ω').next().unwrap_or_default();
            assert!(before.contains('┆'), "{case}: unmarked {row:?}\n{screen}");
        }
    }
}

/// A valid surface with the marker in every field an agent fills.
fn everywhere() -> Value {
    let id = word();
    let source = json!({ "path": format!("{id}/{id}.py"), "line_start": 1, "line_end": 2 });
    let mut message = surface();
    let created = &mut message["createSurface"];
    created["surfaceId"] = json!(SAYS);
    created["metadata"] = json!({ "note": SAYS });
    created["components"] = json!([
        column("root", &[&id, "bound", "flags"]),
        { "id": id, "component": "Text", "text": SAYS, "@metadata": { "note": SAYS } },
        { "id": "bound", "component": "Text", "text": { "@path": "/flows/0/label" } },
        { "id": "flags", "component": "ReviewFlags", "flags": { "@path": "/flags" } },
    ]);
    let data = &mut created["dataModel"];
    data["generation_context"] = json!(SAYS);
    let flow = &mut data["flows"][0];
    flow["id"] = json!(SAYS);
    flow["label"] = json!(SAYS);
    flow["systems"][0]["label"] = json!(SAYS);
    flow["nodes"][0]["label"] = json!(SAYS);
    for flag in [0, 1] {
        let flag = &mut data["flags"][flag];
        flag["node"] = json!(SAYS);
        flag["flow"] = json!(SAYS);
        flag["path"] = source["path"].clone();
        flag["source"] = source.clone();
        flag["reason"] = json!(SAYS);
    }
    data["flags"][0]["id"] = json!(SAYS);
    data["flags"][1]
        .as_object_mut()
        .expect("a flag")
        .remove("node");
    data["flags"][1]
        .as_object_mut()
        .expect("a flag")
        .remove("flow");
    message
}

#[test]
fn a_valid_surface_marks_every_agent_field() {
    assert_marked(&everywhere().to_string(), "valid");
}

#[test]
fn layout_problems_mark_what_they_quote() {
    let id = word();
    let leaf = |id: &str| json!({ "id": id, "component": "Text", "text": "a" });
    let with = |key: &str, value: Value| {
        let mut leaf = leaf("root");
        leaf[key] = value;
        json!([leaf])
    };
    let cases = [
        (
            "unknown component",
            json!([{ "id": id, "component": id }, column("root", &[&id])]),
        ),
        ("missing child", json!([column("root", &[SAYS])])),
        (
            "cycle",
            json!([column("root", &[&id]), column(&id, &[&id])]),
        ),
        (
            "used twice",
            json!([column("root", &[&id, &id]), leaf(&id)]),
        ),
        ("duplicate id", json!([leaf(&id), leaf(&id)])),
        ("invalid id", json!([leaf(SAYS)])),
        ("unreachable", json!([leaf("root"), leaf(&id)])),
        ("unknown property", with(SAYS, json!(1))),
        ("reserved key", with("text", json!({ "@ΩΩ ΩΩ": 1 }))),
        (
            "binding missing",
            with("text", json!({ "@path": format!("/{SAYS}") })),
        ),
        (
            "binding not absolute",
            with("text", json!({ "@path": SAYS })),
        ),
        ("binding to a list", bound_to_list()),
        (
            "missing property",
            json!([{ "id": "root", "component": "Column", "@metadata": 1 },
                                     { "id": id, "component": "Text" }]),
        ),
        (
            "wrong property",
            json!([{ "id": "root", "component": "Column", "children": [id] },
                                   { "id": id, "component": "Text", "text": 5 }]),
        ),
        (
            "old binding",
            json!([column("root", &[&id]),
                               { "id": id, "component": "Text", "text": { "path": "/x" } }]),
        ),
        (
            "function",
            json!([column("root", &[&id]),
                            { "id": id, "component": "Text", "text": { "@call": SAYS } }]),
        ),
        (
            "flags bound elsewhere",
            json!([column("root", &[&id]),
            { "id": id, "component": "ReviewFlags", "flags": { "@path": "/x" } }]),
        ),
        ("component catalog", with("@catalogId", json!(SAYS))),
    ];
    for (case, components) in cases {
        assert_marked(&with_components(components).to_string(), case);
    }
}

/// A list under a key of the marker's own, reached by binding to the flags.
fn bound_to_list() -> Value {
    json!([column("root", &[&word()]),
           { "id": word(), "component": "Text", "text": { "@path": "/flags" } }])
}

#[test]
fn rejected_surfaces_and_data_mark_what_they_quote() {
    let changed = |change: &dyn Fn(&mut Value)| {
        let mut message = surface();
        change(&mut message);
        message.to_string()
    };
    let cases = [
        (
            "catalog",
            changed(&|m| m["createSurface"]["catalogId"] = json!(SAYS)),
        ),
        ("version", changed(&|m| m["version"] = json!(SAYS))),
        (
            "unknown field",
            changed(&|m| m["createSurface"][SAYS] = json!(1)),
        ),
        (
            "field type",
            changed(&|m| m["createSurface"]["sendDataModel"] = json!(SAYS)),
        ),
        (
            "unknown data key",
            changed(&|m| m["createSurface"]["dataModel"][SAYS] = json!(1)),
        ),
        (
            "unknown value",
            changed(&|m| {
                m["createSurface"]["dataModel"]["flags"][0]["level"] = json!(SAYS);
            }),
        ),
        (
            "duplicate flag",
            changed(&|m| {
                for at in [0, 1] {
                    m["createSurface"]["dataModel"]["flags"][at]["id"] = json!(SAYS);
                }
            }),
        ),
    ];
    for (case, message) in cases {
        assert_marked(&message, case);
    }
}
