//! Renders at both target sizes and compares with the captures kept in
//! docs/validation. `UPDATE_CAPTURES=1 cargo test` rewrites them.

mod common;

use std::fs;
use std::path::PathBuf;

use common::Harness;
use inline_editor::render::theme;
use ratatui::crossterm::event::KeyCode;

const BASELINE: &str = include_str!("../../../examples/ski_flow.py");
const CURRENT: &str = include_str!("../fixtures/ski_current.py");

fn check_capture(name: &str, screen: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/validation/dl-03-captures")
        .join(name);
    if std::env::var_os("UPDATE_CAPTURES").is_some() {
        fs::write(&path, screen).expect("write capture");
    }
    assert_eq!(
        screen,
        fs::read_to_string(&path).expect("capture"),
        "{name}"
    );
}

fn demo(name: &str, size: (u16, u16)) -> Harness {
    let mut h = Harness::sized(name, (BASELINE, CURRENT), size);
    // Down to the edited method, so the small screen shows the changes.
    (0..22).for_each(|_| h.press(KeyCode::Down));
    h
}

#[test]
fn capture_140x40() {
    check_capture("140x40.txt", &demo("cap-wide", (140, 40)).screen());
}

#[test]
fn capture_80x24() {
    check_capture("80x24.txt", &demo("cap-narrow", (80, 24)).screen());
}

#[test]
fn a_selection_never_highlights_a_deleted_row() {
    let mut h = demo("highlight", (140, 40));
    h.ctrl('a');
    let buffer = h.terminal.backend().buffer();
    let area = h.app.view.text_area;
    let mut deleted_rows = 0;
    for y in area.y..area.bottom() {
        let marker = buffer[(area.x - 2, y)].symbol() == "-";
        let selected = (area.x..area.right()).any(|x| buffer[(x, y)].bg == theme::SELECTED);
        assert!(!(marker && selected), "row {y}");
        deleted_rows += usize::from(marker);
    }
    assert!(deleted_rows > 0);
}
