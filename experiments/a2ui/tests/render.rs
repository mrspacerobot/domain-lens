//! What the developer sees, through Ratatui's test backend.

mod common;

use a2ui_prototype::host::{Action, Input, ReviewState};
use a2ui_prototype::render::to_text;
use common::{SURFACE, column, prose, screen, spec_example, surface, view, with_components};
use domain_lens::model::flow::FlagId;
use serde_json::json;

const PROBLEMS: &str = include_str!("../surfaces/problems.json");
const OLD_VERSION: &str = include_str!("../surfaces/unsupported-version.json");

/// Compares with `captures/`; set `UPDATE_CAPTURES=1` to rewrite them.
fn assert_capture(name: &str, json: &str, width: u16, height: u16) {
    let actual = to_text(&view(json), &ReviewState::default(), width, height);
    let path = format!(
        "{}/captures/{name}-{width}x{height}.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("UPDATE_CAPTURES").is_some() {
        std::fs::write(&path, &actual).expect("capture is writable");
    }
    let expected = std::fs::read_to_string(&path).expect("capture exists");
    assert_eq!(actual, expected, "{path}");
}

#[test]
fn the_screens_match_their_captures() {
    for (width, height) in [(80, 24), (140, 40)] {
        assert_capture("review", SURFACE, width, height);
        assert_capture("problems", PROBLEMS, width, height);
        assert_capture("unsupported-version", OLD_VERSION, width, height);
    }
}

#[test]
fn an_unknown_component_is_named() {
    let shown = prose(&screen(&with_components(json!([
        { "id": "root", "component": "SystemMap" }
    ]))));
    assert!(
        shown.contains("Unknown component, not shown. ! type ┆ SystemMap ! component ┆ root"),
        "{shown}"
    );
}

#[test]
fn a_missing_child_is_named() {
    let shown = prose(&screen(&with_components(json!([column(
        "root",
        &["gone"]
    )]))));
    assert!(
        shown.contains("child that does not exist. ! component ┆ root ! child ┆ gone"),
        "{shown}"
    );
}

#[test]
fn an_unsupported_version_is_named_and_nothing_else_is_shown() {
    let shown = prose(&to_text(
        &view(OLD_VERSION),
        &ReviewState::default(),
        80,
        24,
    ));
    assert!(
        shown.contains("Domain Lens reads 1.0 only. ! version ┆ \"0.9\""),
        "{shown}"
    );
    assert!(shown.contains("flags unavailable"), "{shown}");
    assert!(!shown.contains("snowfall"), "{shown}");
}

#[test]
fn the_spec_example_renders_with_one_unknown_component() {
    let shown = prose(&screen(&spec_example()));
    assert!(shown.contains("! type ┆ SystemMap"), "{shown}");
    assert!(shown.contains("CHECK · question"), "{shown}");
}

#[test]
fn a_bound_text_shows_the_data() {
    assert!(screen(&surface()).contains("Ski report request"));
}

#[test]
fn bindings_that_resolve_to_nothing_or_a_list_say_so() {
    let bound = |path: &str| {
        let text = json!({ "id": "root", "component": "Text", "text": { "@path": path } });
        prose(&screen(&with_components(json!([text]))))
    };
    assert!(
        bound("/nope").contains("Nothing is at a bound path. ! component ┆ root ! path ┆ /nope")
    );
    assert!(bound("/facts/changes").contains("Nothing is at"));
    assert!(bound("/flags").contains("holds a list or object"));
    assert!(bound("flags").contains("is not absolute"));
    assert!(bound("/schema_version").contains("┆ 1"));
}

#[test]
fn marking_returns_an_action_the_host_applies() {
    let view = view(SURFACE);
    let mut state = ReviewState::default();
    assert_eq!(
        state.input(Input::Mark, &view, (80, 24)),
        None,
        "nothing is selected yet"
    );
    assert_eq!(state.input(Input::Next, &view, (80, 24)), None);

    let action = state
        .input(Input::Mark, &view, (80, 24))
        .expect("a flag is selected");
    let flag = FlagId::new("resort-unvalidated").expect("an ID");
    assert_eq!(action, Action::MarkLookedAt(flag.clone()));
    assert!(
        !state.is_looked_at(&flag),
        "the host has not applied it yet"
    );

    state.apply(action);
    let shown = to_text(&view, &state, 80, 24);
    assert!(shown.contains("1 looked at"));
    assert!(shown.contains("[looked at]"));
}

#[test]
fn a_small_screen_scrolls_to_the_selected_flag() {
    let view = view(SURFACE);
    let mut state = ReviewState::default();
    state.input(Input::Next, &view, (80, 24));
    state.input(Input::Next, &view, (80, 24));
    let shown = to_text(&view, &state, 80, 10);
    assert!(shown.contains("> CHECK"), "{shown}");
    assert!(shown.contains("flags: 1 look first, 1 check"), "{shown}");
}
