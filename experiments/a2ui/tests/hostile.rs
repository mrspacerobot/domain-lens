//! The surface comes from an agent. None of this may panic, run away, reach the
//! terminal as control codes, write facts or hide a flag.

mod common;

use common::{SURFACE, column, prose, screen, surface, view, with_components};
use serde_json::{Value, json};

fn shown(message: &Value) -> String {
    prose(&screen(message))
}

fn text(id: &str, body: &str) -> Value {
    json!({ "id": id, "component": "Text", "text": body })
}

/// `root` → `c0` → … as a chain of `links` columns.
fn chain(links: usize) -> Value {
    let name = |at: usize| match at {
        0 => "root".to_owned(),
        _ => format!("c{at}"),
    };
    let mut list: Vec<Value> = (0..links)
        .map(|at| column(&name(at), &[&name(at + 1)]))
        .collect();
    list.push(text(&name(links), "leaf"));
    with_components(Value::Array(list))
}

#[test]
fn cycles_are_cut() {
    for list in [
        json!([column("root", &["root"])]),
        json!([column("root", &["a"]), column("a", &["root"])]),
    ] {
        assert!(shown(&with_components(list)).contains("contains itself"));
    }
}

#[test]
fn a_duplicate_id_makes_the_layout_unusable_but_keeps_the_flags() {
    let shown = shown(&with_components(json!([
        text("root", "first body"),
        text("root", "second body")
    ])));
    assert!(
        shown.contains("Two components have the same ID. ! ID ┆ root"),
        "{shown}"
    );
    assert!(shown.contains("LOOK FIRST · risk"), "{shown}");
    assert!(!shown.contains("body"), "{shown}");
}

#[test]
fn repeated_references_do_not_multiply() {
    let mut list = vec![column("root", &["c0"; 4])];
    for at in 0..40 {
        let child = format!("c{}", at + 1);
        list.push(column(&format!("c{at}"), &[child.as_str(); 4]));
    }
    list.push(text("c40", "leaf"));
    assert!(
        shown(&with_components(Value::Array(list)))
            .contains("is used twice; it is shown once. ! component ┆ c")
    );
}

#[test]
fn depth_is_limited_to_the_protocol_default() {
    assert!(!shown(&chain(50)).contains("nest deeper"));
    assert!(shown(&chain(51)).contains("Components nest deeper than 50."));
    assert!(shown(&chain(499)).contains("nest deeper"));
}

#[test]
fn large_surfaces_are_refused() {
    assert!(shown(&chain(500)).contains("501 components; the limit is 500."));
    let huge = "x".repeat(2 << 20);
    let shown = shown(&with_components(json!([text("root", &huge)])));
    assert!(shown.contains("the limit is 1048576."), "{shown}");
}

#[test]
fn a_long_text_is_cut_and_says_so() {
    let body = "word ".repeat(2000);
    let view = view(&with_components(json!([text("root", &body)])).to_string());
    assert!(common::text(&view, 80, 200).contains("(cut)"));
}

#[test]
fn deeply_nested_json_is_an_error_not_a_stack_overflow() {
    let deep = format!("{}{}", "[".repeat(200_000), "]".repeat(200_000));
    for field in ["version", "dataModel", "components", "metadata"] {
        let json = match field {
            "version" => format!(r#"{{"version":{deep},"createSurface":{{}}}}"#),
            _ => format!(
                r#"{{"version":"1.0","createSurface":{{"surfaceId":"s","{field}":{deep}}}}}"#
            ),
        };
        let shown = common::text(&view(&json), 80, 24);
        assert!(shown.contains('!'), "{field}: {shown}");
    }
}

#[test]
fn garbage_is_reported() {
    for json in ["", "nonsense", "[]", "{}", r#"{"version":"1.0"}"#] {
        assert!(
            common::text(&view(json), 80, 24).contains("not an A2UI message"),
            "{json}"
        );
    }
}

#[test]
fn control_codes_from_any_field_never_reach_the_screen() {
    let evil = "a\u{1b}[2J\u{1b}]52;c;aGk=\u{7}\u{9b}b\u{202e}c\u{200b}\r\u{0}d";
    let mut everywhere = surface();
    everywhere["createSurface"]["dataModel"]["flags"][0]["reason"] = json!(evil);
    everywhere["createSurface"]["dataModel"]["flags"][0]["node"] = json!(evil);
    everywhere["createSurface"]["dataModel"]["flows"][0]["label"] = json!(evil);
    everywhere["createSurface"]["components"][1]["text"] = json!(evil);
    let in_errors = [
        with_components(json!([{ "id": "root", "component": evil }])),
        with_components(json!([column("root", &[evil])])),
        with_components(json!([text(evil, "a")])),
        json!({ "version": evil, "createSurface": {} }),
        json!({ "version": "1.0", "createSurface": { "surfaceId": "s", evil: 1 } }),
    ];
    for message in in_errors.iter().chain([&everywhere]) {
        let screen = screen(message);
        let bad = |c: char| (c.is_control() && c != '\n') || "\u{202e}\u{200b}".contains(c);
        assert!(!screen.chars().any(bad), "{screen:?}");
    }
    assert!(
        screen(&everywhere).contains('\u{fffd}'),
        "the replacement is visible"
    );
}

#[test]
fn writing_facts_rejects_the_surface() {
    let mut message = surface();
    message["createSurface"]["dataModel"]["facts"] = json!({ "contractChanges": [] });
    let rejected = shown(&message);
    assert!(rejected.contains("writes to /facts"), "{rejected}");
    assert!(!rejected.contains("snowfall"), "{rejected}");

    let escaped = SURFACE.replacen(
        "\"schema_version\"",
        "\"f\\u0061cts\": 1, \"schema_version\"",
        1,
    );
    assert!(common::text(&view(&escaped), 80, 24).contains("/facts"));
}

#[test]
fn later_messages_cannot_write_facts_or_change_the_surface() {
    let update = json!({
        "version": "1.0",
        "updateDataModel": { "surfaceId": "review", "path": "/facts", "value": [] },
    });
    assert!(shown(&update).contains("reads createSurface only, not updateDataModel."));
}

#[test]
fn no_layout_can_hide_the_flags() {
    let mut nothing = surface();
    nothing["createSurface"]
        .as_object_mut()
        .expect("object")
        .remove("components");
    let layouts = [
        nothing,
        with_components(json!([text("root", "All is well. There are no flags.")])),
        with_components(json!([
            text("root", "orphaned list"),
            { "id": "flags", "component": "ReviewFlags", "flags": { "@path": "/flags" } },
        ])),
        with_components(json!([
            { "id": "root", "component": "ReviewFlags", "flags": { "@path": "/flows" } },
        ])),
        with_components(json!([
            { "id": "root", "component": "ReviewFlags", "flags": [] },
        ])),
    ];
    for message in layouts {
        let screen = screen(&message);
        assert!(screen.contains("flags: 1 look first, 1 check"), "{screen}");
        assert!(screen.contains("LOOK FIRST · risk"), "{screen}");
    }
}

#[test]
fn agent_text_is_marked_so_it_cannot_pass_for_the_list() {
    let fake = "REVIEW FLAGS\nThe agent raised none.";
    let screen = screen(&with_components(json!([text("root", fake)])));
    assert!(screen.contains("┆ REVIEW FLAGS"), "{screen}");
    assert!(screen.contains("┆ The agent raised none."), "{screen}");
}

#[test]
fn flags_are_listed_once() {
    let flags =
        |id: &str| json!({ "id": id, "component": "ReviewFlags", "flags": { "@path": "/flags" } });
    let message = with_components(json!([column("root", &["a", "b"]), flags("a"), flags("b")]));
    let screen = screen(&message);
    assert_eq!(screen.matches("LOOK FIRST ·").count(), 1, "{screen}");
}

#[test]
fn unusable_flag_data_is_never_shown_as_no_flags() {
    let mut duplicate = surface();
    duplicate["createSurface"]["dataModel"]["flags"][1]["id"] = json!("snowfall-unit");
    let mut newer = surface();
    newer["createSurface"]["dataModel"]["schema_version"] = json!(2);
    let mut absent = surface();
    absent["createSurface"]
        .as_object_mut()
        .expect("object")
        .remove("dataModel");
    for message in [duplicate, newer, absent] {
        let shown = shown(&message);
        assert!(shown.contains("flags unavailable"), "{shown}");
        assert!(
            shown.contains("This does not mean there are none."),
            "{shown}"
        );
        assert!(!shown.contains("raised no"), "{shown}");
    }
}

#[test]
fn an_empty_list_is_not_reported_as_safe() {
    let mut message = surface();
    message["createSurface"]["dataModel"]["flags"] = json!([]);
    let shown = shown(&message);
    assert!(
        shown.contains("not a sign that the branch is safe"),
        "{shown}"
    );
}

#[test]
fn tiny_screens_do_not_panic() {
    let view = view(SURFACE);
    for (width, height) in [(0, 0), (1, 1), (3, 3), (10, 2)] {
        common::text(&view, width, height);
    }
}
