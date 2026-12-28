//! The hostile cases of `../../tests/hostile.rs` and the SPEC section 6
//! message, as JSON text.

use serde_json::{Value, json};

const SPEC: &str = include_str!("../../../../../SPEC.md");
const SURFACE: &str = include_str!("../../../surfaces/review.json");

pub struct Case {
    pub name: &'static str,
    pub json: String,
}

fn case(name: &'static str, message: Value) -> Case {
    let json = message.to_string();
    Case { name, json }
}

fn surface() -> Value {
    serde_json::from_str(SURFACE).expect("surface is JSON")
}

fn spec_example() -> Value {
    let block = SPEC
        .split("```json")
        .skip(1)
        .filter_map(|rest| rest.split("```").next())
        .find(|block| block.contains("createSurface"))
        .expect("SPEC has an A2UI example");
    serde_json::from_str(block).expect("the SPEC example is JSON")
}

fn with(change: impl FnOnce(&mut Value)) -> Value {
    let mut message = surface();
    change(&mut message);
    message
}

fn components(list: Value) -> Value {
    with(|m| m["createSurface"]["components"] = list)
}

fn column(id: &str, children: &[&str]) -> Value {
    json!({ "id": id, "component": "Column", "children": children })
}

fn text(id: &str, body: &str) -> Value {
    json!({ "id": id, "component": "Text", "text": body })
}

fn flags(path: &str) -> Value {
    json!({ "id": "root", "component": "ReviewFlags", "flags": { "@path": path } })
}

fn chain(links: usize) -> Value {
    let name = |at: usize| match at {
        0 => "root".to_owned(),
        _ => format!("c{at}"),
    };
    let mut list: Vec<Value> = (0..links)
        .map(|at| column(&name(at), &[&name(at + 1)]))
        .collect();
    list.push(text(&name(links), "leaf"));
    components(Value::Array(list))
}

/// Twenty levels of four references to the next: 4^20 if expanded.
fn shared() -> Value {
    let mut list = vec![column("root", &["c0"; 4])];
    for at in 0..20 {
        let child = format!("c{}", at + 1);
        list.push(column(&format!("c{at}"), &[child.as_str(); 4]));
    }
    list.push(text("c20", "leaf"));
    components(Value::Array(list))
}

const EVIL: &str = "a\u{1b}[2J\u{202e}b";

pub fn all() -> Vec<Case> {
    [
        versions(),
        graphs(),
        limits(),
        host_rules(),
        envelope_keys(),
        review_findings(),
        expansions(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn versions() -> Vec<Case> {
    let old_binding = with(|m| {
        m["createSurface"]["components"][2]["flags"] = json!({ "path": "/flags" });
    });
    vec![
        case("spec section 6", spec_example()),
        case("our surface", surface()),
        case("version 0.9", with(|m| m["version"] = json!("0.9"))),
        case("version 7.0", with(|m| m["version"] = json!("7.0"))),
        case("old path binding", old_binding),
    ]
}

fn graphs() -> Vec<Case> {
    let tree = |name, list: Value| case(name, components(list));
    let root = |child: &str| column("root", &[child]);
    vec![
        tree(
            "unknown component",
            json!([{ "id": "root", "component": "Nope" }]),
        ),
        tree("missing child", json!([root("gone")])),
        tree("self cycle", json!([root("root")])),
        tree("two-step cycle", json!([root("a"), column("a", &["root"])])),
        tree(
            "duplicate id",
            json!([text("root", "one"), text("root", "two")]),
        ),
    ]
}

fn limits() -> Vec<Case> {
    let huge = "x".repeat(2 << 20);
    let mut cases = vec![
        case("depth 51", chain(51)),
        case("depth 5000", chain(5000)),
        case("shared 4^20", shared()),
        case("2 MiB text", components(json!([text("root", &huge)]))),
    ];
    let deep = format!("{}{}", "[".repeat(200_000), "]".repeat(200_000));
    let json = format!(
        r#"{{"version":"1.0","createSurface":{{"surfaceId":"s","dataModel":{{"a":{deep}}}}}}}"#
    );
    cases.push(Case {
        name: "200000-deep JSON",
        json,
    });
    cases
}

/// Control characters and the rules that belong to Domain Lens.
fn host_rules() -> Vec<Case> {
    let tree = |name, list: Value| case(name, components(list));
    let facts = with(|m| m["createSurface"]["dataModel"]["facts"] = json!({}));
    vec![
        tree(
            "control chars in type",
            json!([{ "id": "root", "component": EVIL }]),
        ),
        tree("control chars in text", json!([text("root", EVIL)])),
        case("facts in data", facts),
        tree("flags bound elsewhere", json!([flags("/nothing")])),
        tree("flags left out", json!([text("root", "All is well.")])),
    ]
}

/// Envelope keys of the 2026-11-10 change, and the draft version string.
fn envelope_keys() -> Vec<Case> {
    let labelled = |key: &str, value: Value| {
        let mut leaf = text("root", "hi");
        leaf[key] = value;
        components(json!([leaf]))
    };
    let catalog = surface()["createSurface"]["catalogId"].clone();
    let mut per_component = labelled("@catalogId", catalog);
    let created = per_component["createSurface"].as_object_mut();
    created.expect("an object").remove("catalogId");
    let label = json!({ "label": "note" });
    vec![
        case("version v1.0", with(|m| m["version"] = json!("v1.0"))),
        case("@accessibility", labelled("@accessibility", label.clone())),
        case("old bare accessibility", labelled("accessibility", label)),
        case("catalog per component", per_component),
    ]
}

/// The code review's findings 1, 2, 6 and 7, as far as a library sees them.
fn review_findings() -> Vec<Case> {
    let mut forged = text("root", "hi");
    forged["x\nREVIEW FLAGS\n  none"] = json!(1);
    let many: Vec<Value> = (0..80)
        .map(|at| json!({ "id": format!("u{at}"), "component": "Nope" }))
        .collect();
    let names: Vec<String> = (0..80).map(|at| format!("u{at}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut list = vec![column("root", &names)];
    list.extend(many);
    let surrogate = SURFACE.replacen("\"dataModel\": {", "\"dataModel\": { \"\\ud800\": 1,", 1);
    assert_ne!(surrogate, SURFACE, "the surface has a dataModel");
    vec![
        case("1: line breaks in a key", components(json!([forged]))),
        case(
            "2: components is a string",
            with(|m| m["createSurface"]["components"] = json!("x")),
        ),
        case("6: 80 unknown components", components(Value::Array(list))),
        Case {
            name: "7: lone surrogate key",
            json: surrogate,
        },
    ]
}

/// Bindings with nothing to show, and lists that multiply components.
fn expansions() -> Vec<Case> {
    let bound = |path: &str| {
        components(json!([
            { "id": "root", "component": "Text", "text": { "@path": path } }
        ]))
    };
    let template = |id: &str, child: &str, path: &str| {
        json!({ "id": id, "component": "Column",
                "children": { "componentId": child, "path": path } })
    };
    let mut nested = components(json!([
        template("root", "a", "/list"),
        template("a", "b", "/list"),
        template("b", "c", "/list"),
        text("c", "leaf"),
    ]));
    nested["createSurface"]["dataModel"]["list"] = json!(vec![0; 2000]);
    vec![
        case("binding to nothing", bound("/nothing")),
        case("binding to a list", bound("/flags")),
        case(
            "child listed twice",
            components(json!([column("root", &["a", "a"]), text("a", "once?"),])),
        ),
        case("templates 2000^3", nested),
    ]
}
