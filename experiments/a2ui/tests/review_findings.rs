//! One test or more for each code review finding in code the decision keeps,
//! and for the flag list's place (SPEC section 2).

mod common;

use a2ui_prototype::host::{Input, ReviewState};
use a2ui_prototype::render;
use common::{SURFACE, prose, screen, surface, text, view, with_components};
use serde_json::{Value, json};
use unicode_width::UnicodeWidthStr;

fn shown(message: &Value) -> String {
    prose(&screen(message))
}

fn wide(message: &Value) -> String {
    prose(&text(&view(&message.to_string()), 600, 40))
}

/// The body's rows, without the border.
fn rows(screen: &str) -> Vec<&str> {
    screen
        .lines()
        .filter_map(|line| line.strip_prefix('│'))
        .map(|line| line.trim_end_matches('│').trim_end())
        .collect()
}

const FORGED: &str = "x\nREVIEW FLAGS\n  The agent raised none.\n";

#[test]
fn a_data_error_cannot_draw_lines_of_its_own() {
    let mut message = surface();
    message["createSurface"]["dataModel"][FORGED] = json!(1);
    let screen = screen(&message);
    let rows = rows(&screen);
    let titles = rows.iter().filter(|row| row.starts_with("REVIEW FLAGS"));
    assert_eq!(titles.count(), 1, "{screen}");
    let forged = |row: &&str| row.starts_with("  The agent raised");
    assert!(!rows.iter().any(forged), "{screen}");
}

#[test]
fn every_wrapped_line_of_a_notice_is_marked() {
    let key = format!("{} REVIEW FLAGS", "a".repeat(60));
    let mut leaf = json!({ "id": "root", "component": "Text", "text": "hi" });
    leaf[key] = json!(1);
    let screen = screen(&with_components(json!([leaf])));
    let rows = rows(&screen);
    let start = rows.iter().position(|row| row.starts_with("! "));
    let notice = rows[start.expect("a notice") + 1..].iter();
    let rest: Vec<_> = notice.take_while(|row| !row.is_empty()).collect();
    assert!(!rest.is_empty(), "{screen}");
    assert!(rest.iter().all(|row| row.starts_with("! ")), "{screen}");
}

#[test]
fn a_flag_reason_is_marked_as_agent_text() {
    let mut message = surface();
    message["createSurface"]["dataModel"]["flags"][1]["reason"] = json!(FORGED);
    let screen = screen(&message);
    assert!(screen.contains("┆ REVIEW FLAGS"), "{screen}");
    assert!(screen.contains("┆ The agent raised none."), "{screen}");
}

#[test]
fn a_wrong_type_in_the_layout_fields_keeps_the_flags() {
    for (field, wrong, message) in [
        ("components", json!("x"), "`components` must be a list."),
        ("catalogId", json!(5), "`catalogId` must be text."),
    ] {
        let mut broken = surface();
        broken["createSurface"][field] = wrong;
        let shown = shown(&broken);
        assert!(shown.contains(message), "{shown}");
        assert!(shown.contains("flags: 1 look first, 1 check"), "{shown}");
    }
}

#[test]
fn a_long_path_keeps_its_file_name_and_lines() {
    let path = format!("{}ski_flow.py", "directory/".repeat(40));
    let mut message = surface();
    let flags = &mut message["createSurface"]["dataModel"]["flags"];
    flags[1]["path"] = json!(path);
    flags[1]["source"]["path"] = json!(path);
    let shown = wide(&message);
    assert!(shown.contains("ski_flow.py:14-14"), "{shown}");
    assert_eq!(shown.matches("directory/ski_flow.py").count(), 2, "{shown}");
}

#[test]
fn a_flag_names_its_flow() {
    let mut message = surface();
    message["createSurface"]["dataModel"]["flags"][0]["flow"] = json!("ski-report");
    let shown = shown(&message);
    assert!(
        shown.contains("component ┆ service flow ┆ ski-report"),
        "{shown}"
    );
}

#[test]
fn keys_that_cannot_be_read_reject_the_surface() {
    let json = SURFACE.replacen(
        "\"schema_version\"",
        "\"\\ud800\": 1, \"schema_version\"",
        1,
    );
    let shown = prose(&text(&view(&json), 80, 24));
    assert!(shown.contains("cannot be checked for /facts"), "{shown}");
    assert!(shown.contains("flags unavailable"), "{shown}");
    assert!(!shown.contains("snowfall reads"), "{shown}");
    assert!(!shown.contains("How a ski report"), "{shown}");
}

#[test]
fn the_flag_list_is_above_the_layout_and_shown_once() {
    let screen = screen(&surface());
    let at = |needle: &str| screen.find(needle).expect("on screen");
    assert!(at("REVIEW FLAGS") < at("┆ How a ski"), "{screen}");
    assert_eq!(screen.matches("LOOK FIRST ·").count(), 1, "{screen}");
    let shown = prose(&screen);
    assert!(shown.contains("listed at the top"), "{shown}");
}

#[test]
fn a_rejected_surface_still_says_the_flags_are_unavailable() {
    let shown = shown(&json!({ "version": "0.9", "createSurface": {} }));
    assert!(
        shown.contains("REVIEW FLAGS Unavailable. This does not mean there are none."),
        "{shown}"
    );
    assert!(shown.contains("version ┆ \"0.9\""), "{shown}");
}

/// Scrolls `by` lines on an 80x24 screen and returns what is then shown.
fn scrolled(message: &Value, state: &mut ReviewState, by: isize) -> String {
    let view = view(&message.to_string());
    render::scroll_by(state, &view, (80, 24), by);
    render::to_text(&view, state, 80, 24)
}

#[test]
fn the_end_of_a_long_flag_can_be_reached() {
    let mut message = surface();
    let reason = format!("{}THE END", "word ".repeat(600));
    message["createSurface"]["dataModel"]["flags"][1]["reason"] = json!(reason);
    let mut state = ReviewState::default();
    state.input(Input::Next, &view(&message.to_string()), (80, 24));
    let bottom = scrolled(&message, &mut state, 1000);
    assert!(prose(&bottom).contains("Ski report request"), "{bottom}");
    let higher = scrolled(&message, &mut state, -10);
    assert!(prose(&higher).contains("THE END"), "{higher}");
}

#[test]
fn scrolling_is_clamped_and_works_without_flags() {
    let mut message = surface();
    message["createSurface"]["dataModel"]["flags"] = json!([]);
    let list: Vec<String> = (0..60).map(|at| format!("line {at}")).collect();
    message["createSurface"]["components"] =
        json!([{ "id": "root", "component": "Text", "text": list.join("\n") }]);
    let mut state = ReviewState::default();
    let bottom = scrolled(&message, &mut state, 1000);
    assert!(bottom.contains("line 59"), "{bottom}");
    let above = scrolled(&message, &mut state, -1);
    assert_ne!(above, bottom, "one step back moves at once");
    let top = scrolled(&message, &mut state, -1000);
    assert!(top.contains("REVIEW FLAGS"), "{top}");
}

/// Eight flags, so that the first can be scrolled off an 80x24 screen.
fn many_flags() -> Value {
    let mut message = surface();
    let flag = message["createSurface"]["dataModel"]["flags"][1].clone();
    let flags: Vec<Value> = (0..8)
        .map(|at| {
            let mut flag = flag.clone();
            flag["id"] = json!(format!("flag-{at}"));
            flag
        })
        .collect();
    message["createSurface"]["dataModel"]["flags"] = json!(flags);
    message
}

/// Presses `mark` and says how many flags are then marked, with the screen.
fn mark(message: &Value, state: &mut ReviewState) -> (String, String) {
    let view = view(&message.to_string());
    if let Some(action) = state.input(Input::Mark, &view, (80, 24)) {
        state.apply(action);
    }
    let screen = render::to_text(&view, state, 80, 24);
    let header = screen.lines().next().unwrap_or_default().to_owned();
    (header, screen)
}

#[test]
fn mark_first_brings_a_hidden_flag_into_view() {
    let message = many_flags();
    let mut state = ReviewState::default();
    state.input(Input::Next, &view(&message.to_string()), (80, 24));
    let away = scrolled(&message, &mut state, 1000);
    assert!(!away.contains("> LOOK FIRST"), "{away}");

    let (header, screen) = mark(&message, &mut state);
    assert!(header.contains("0 looked at"), "{screen}");
    assert!(screen.contains("> LOOK FIRST"), "{screen}");
    let (header, screen) = mark(&message, &mut state);
    assert!(header.contains("1 looked at"), "{screen}");
}

#[test]
fn a_flag_being_read_is_marked_at_once() {
    let mut message = surface();
    let reason = format!("{}THE END", "word ".repeat(600));
    message["createSurface"]["dataModel"]["flags"][1]["reason"] = json!(reason);
    let mut state = ReviewState::default();
    state.input(Input::Next, &view(&message.to_string()), (80, 24));
    scrolled(&message, &mut state, 12);
    let (header, screen) = mark(&message, &mut state);
    assert!(header.contains("1 looked at"), "{screen}");
}

#[test]
fn long_ids_do_not_push_out_the_file_or_the_flow() {
    for length in [400, 4000] {
        let mut message = surface();
        let flag = &mut message["createSurface"]["dataModel"]["flags"][0];
        flag["node"] = json!("n".repeat(length));
        flag["flow"] = json!("ski-report");
        flag["path"] = json!("src/kept.rs");
        let screen = text(&view(&message.to_string()), 80, 200);
        assert!(screen.contains("ski-report"), "{screen}");
        assert!(screen.contains("src/kept.rs"), "{screen}");
        message["createSurface"]["dataModel"]["flags"][0]["flow"] = json!("f".repeat(length));
        let screen = text(&view(&message.to_string()), 80, 200);
        assert!(screen.contains("src/kept.rs"), "{screen}");
    }
}

#[test]
fn wide_characters_keep_every_row_at_the_screen_width() {
    let mut message = surface();
    let flag = &mut message["createSurface"]["dataModel"]["flags"][1];
    flag["reason"] = json!("雪の単位を確認 ".repeat(20));
    flag["path"] = json!("src/中中.rs");
    flag["source"]["path"] = json!("src/中中.rs");
    let screen = text(&view(&message.to_string()), 80, 40);
    assert!(screen.contains("src/中中.rs:14-14"), "{screen}");
    let bordered = screen
        .lines()
        .filter(|row| row.starts_with(['┌', '│', '└']));
    for row in bordered {
        assert_eq!(UnicodeWidthStr::width(row), 80, "{row:?}\n{screen}");
    }
}

/// Selects the first flag on a tall screen `width` columns wide and marks it.
fn marks_at(width: u16) -> bool {
    let view = view(SURFACE);
    let mut state = ReviewState::default();
    state.input(Input::Next, &view, (width, 200));
    state.input(Input::Mark, &view, (width, 200)).is_some()
}

#[test]
fn mark_needs_columns_to_show_which_flag_it_is() {
    for width in [0, 2, 3, 19] {
        assert!(!marks_at(width), "{width} columns");
    }
    assert!(marks_at(20));
}
