//! Which rows exist and what they map to. Expectations are written by hand.

use inline_editor::projection::{Projection, Row};

fn cur(line: usize, old: usize) -> Row {
    Row::Current {
        line,
        old: Some(old),
    }
}

fn add(line: usize) -> Row {
    Row::Current { line, old: None }
}

fn del(old: usize, anchor: usize) -> Row {
    Row::Deleted { old, anchor }
}

fn rows(baseline: &str, current: &str) -> Vec<Row> {
    Projection::new(baseline, current).rows
}

#[test]
fn deletion_at_the_start_anchors_before_the_first_line() {
    assert_eq!(rows("a\nb\n", "b\n"), [del(0, 0), cur(0, 1), Row::End]);
}

#[test]
fn deletion_in_the_middle_sits_between_its_neighbours() {
    assert_eq!(
        rows("a\nb\nc\n", "a\nc\n"),
        [cur(0, 0), del(1, 1), cur(1, 2), Row::End]
    );
}

#[test]
fn deletion_at_the_end_comes_before_the_end_row() {
    assert_eq!(rows("a\nb\n", "a\n"), [cur(0, 0), del(1, 1), Row::End]);
}

#[test]
fn replacement_lists_deleted_rows_before_added_rows() {
    assert_eq!(
        rows("a\nb\n", "a\nB\n"),
        [cur(0, 0), del(1, 1), add(1), Row::End]
    );
}

#[test]
fn empty_baseline_makes_every_line_added() {
    assert_eq!(rows("", "a\nb"), [add(0), add(1)]);
}

#[test]
fn empty_current_keeps_one_place_for_the_cursor() {
    assert_eq!(rows("a\nb\n", ""), [del(0, 0), del(1, 0), Row::End]);
    assert_eq!(rows("", ""), [Row::End]);
}

#[test]
fn a_missing_final_newline_is_a_change() {
    assert_eq!(rows("a\nb\n", "a\nb"), [cur(0, 0), del(1, 1), add(1)]);
    assert_eq!(rows("a\nb", "a\nb"), [cur(0, 0), cur(1, 1)]);
}

#[test]
fn a_long_block_stays_in_order_under_one_anchor() {
    let block: String = (0..200).map(|n| format!("gone {n}\n")).collect();
    let all = rows(&format!("a\n{block}z\n"), "a\nz\n");
    assert_eq!(all.len(), 203);
    assert_eq!(all[1], del(1, 1));
    assert_eq!(all[200], del(200, 1));
    assert_eq!(all[201], cur(1, 201));
}

#[test]
fn a_deleted_row_resolves_to_the_boundary_it_is_anchored_at() {
    let current = "a\nc";
    let projection = Projection::new("x\na\nb\nc\nd\n", current);
    // x(del) a b(del) c(del, no newline now) d(del) c(added)
    let boundaries: Vec<usize> = (0..projection.rows.len())
        .map(|row| projection.boundary(current, row))
        .collect();
    assert_eq!(boundaries, [0, 0, 2, 2, 2, 2]);
    let at_end = Projection::new("a\nb\n", "a\n");
    assert_eq!(at_end.boundary("a\n", 1), 2);
}

#[test]
fn every_source_position_maps_to_a_current_row_and_back() {
    let current = "new\nsame\n";
    let projection = Projection::new("gone\nsame\ngone too\n", current);
    for position in [0, 3, 4, 8, 9] {
        let row = projection.row_of(current, position);
        assert!(!matches!(projection.rows[row], Row::Deleted { .. }));
        assert!(projection.boundary(current, row) <= position);
    }
}
