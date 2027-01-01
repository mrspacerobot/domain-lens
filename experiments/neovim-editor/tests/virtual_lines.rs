//! Deleted lines and the flag, drawn as Neovim virtual lines.

mod common;

use common::{Harness, Setup};
use ratatui::crossterm::event::{KeyCode, KeyModifiers, MouseEventKind};

use KeyCode::{Down, End, F, Home, PageDown, PageUp, Up};

fn numbered(prefix: &str, count: usize) -> String {
    (1..=count).map(|n| format!("{prefix} {n}\n")).collect()
}

/// Which of `prefix 1..=count` have been on screen.
struct Seen(Vec<bool>);

impl Seen {
    fn new(count: usize) -> Self {
        Self(vec![false; count])
    }

    fn look(&mut self, h: &mut Harness, prefix: &str) {
        let screen = h.editor();
        for (index, seen) in self.0.iter_mut().enumerate() {
            let wanted = format!("- {prefix} {} ", index + 1);
            *seen |= screen.iter().any(|row| row.contains(&wanted));
        }
    }

    fn missing(&self) -> Vec<usize> {
        let unseen = self.0.iter().enumerate().filter(|(_, seen)| !**seen);
        unseen.map(|(index, _)| index + 1).collect()
    }
}

#[test]
fn a_replacement_shows_old_above_new_with_both_line_numbers() {
    let mut h = Setup::standard("a\nnew\nc\nextra\n")
        .against("a\nold\nc\n")
        .start();
    let screen = h.editor().join("\n");
    for row in [
        "1 1   a",
        "2   - old",
        "  2 + new",
        "3 3   c",
        "  4 + extra",
    ] {
        assert!(screen.contains(row), "{row:?} in\n{screen}");
    }
}

#[test]
fn differences_follow_typing_against_the_same_baseline() {
    let mut h = Setup::standard("a\nb\n").start();
    assert!(!h.shows("- b"));
    h.press(Down);
    h.press(End);
    h.typed("!");
    assert!(h.shows("2   - b"));
    assert!(h.shows("2 + b!"));
    h.press(KeyCode::Backspace);
    assert!(!h.shows("- b"));
}

#[test]
fn deletions_before_the_first_line_are_visible_from_the_start() {
    let baseline = format!("{}keep\n", numbered("gone", 3));
    let mut h = Setup::standard("keep\n").against(&baseline).start();
    let mut seen = Seen::new(3);
    seen.look(&mut h, "gone");
    assert_eq!(seen.missing(), [] as [usize; 0]);
}

#[test]
fn deletions_before_the_first_line_come_back_on_return_to_it() {
    let baseline = format!("{}{}", numbered("gone", 3), numbered("line", 60));
    let current = numbered("line", 60);
    let mut h = Setup::standard(&current).against(&baseline).start();
    h.ctrl_key(KeyCode::End);
    assert!(!h.shows("gone 1"));
    h.ctrl_key(KeyCode::Home);
    assert!(h.shows("gone 1") && h.shows("gone 3"));
}

#[test]
fn deletions_after_the_last_line_are_shown_on_reaching_it() {
    let current = numbered("line", 60);
    let baseline = format!("{current}{}", numbered("gone", 3));
    let mut h = Setup::standard(&current).against(&baseline).start();
    h.ctrl_key(KeyCode::End);
    assert!(h.shows("gone 3"), "{:#?}", h.editor());
}

/// Neovim itself cannot scroll to all of a block taller than the window, so it
/// is paged. This is the workaround's test, not evidence of scrolling.
#[test]
fn every_line_of_a_tall_deleted_block_can_be_read_by_paging() {
    let kept = numbered("line", 30);
    let (first, rest) = kept.split_at(kept.find("line 11").expect("line 11"));
    let places = [
        (
            "before the first line",
            format!("{}{kept}", numbered("gone", 70)),
        ),
        (
            "in the middle",
            format!("{first}{}{rest}", numbered("gone", 70)),
        ),
        (
            "after the last line",
            format!("{kept}{}", numbered("gone", 70)),
        ),
    ];
    for (place, baseline) in places {
        let mut h = Setup::standard(&kept).against(&baseline).start();
        if place == "after the last line" {
            h.ctrl_key(KeyCode::End);
        }
        let mut seen = Seen::new(70);
        for _ in 0..5 {
            h.press(F(4));
            seen.look(&mut h, "gone");
        }
        assert_eq!(seen.missing(), [] as [usize; 0], "{place}");
        assert_eq!(h.text(), kept, "{place}");
    }
}

/// Records the limit: without paging, scrolling shows only part of a tall block.
#[test]
fn scrolling_alone_does_not_reach_all_of_a_tall_block() {
    let kept = numbered("line", 30);
    let (first, rest) = kept.split_at(kept.find("line 11").expect("line 11"));
    let baseline = format!("{first}{}{rest}", numbered("gone", 70));
    let mut h = Setup::vim(&kept).against(&baseline).start();
    h.lua("DomainLens.page = function() end");
    let mut seen = Seen::new(70);
    for _ in 0..60 {
        h.ctrl('e');
        seen.look(&mut h, "gone");
    }
    assert!(!seen.missing().is_empty());
}

#[test]
fn a_block_shorter_than_the_window_is_readable_by_scrolling_and_paging_keys() {
    let kept = numbered("line", 90);
    let (first, rest) = kept.split_at(kept.find("line 41").expect("line 41"));
    let baseline = format!("{first}{}{rest}", numbered("gone", 15));
    let ways: [fn(&mut Harness); 4] = [
        |h| h.press(Down),
        |h| h.press(PageDown),
        |h| h.ctrl_key(Down),
        |h| h.mouse(MouseEventKind::ScrollDown, (60, 5)),
    ];
    for (number, go) in ways.into_iter().enumerate() {
        let mut h = Setup::standard(&kept).against(&baseline).start();
        let mut seen = Seen::new(15);
        for _ in 0..80 {
            go(&mut h);
            seen.look(&mut h, "gone");
        }
        assert_eq!(seen.missing(), [] as [usize; 0], "way {number}");
        h.press(PageUp);
    }
}

#[test]
fn an_emptied_or_empty_file_still_shows_what_was_deleted() {
    let mut h = Setup::standard("").against("one\ntwo\n").start();
    assert!(h.shows("1   - one") && h.shows("2   - two"));
    h.typed("x");
    assert!(h.shows("1 + x"));
}

#[test]
fn clicking_a_deleted_line_edits_no_deleted_text() {
    let mut h = Setup::standard("a\nnew\nc\n")
        .against("a\nold text\nc\n")
        .start();
    let at = h.position("old text");
    h.click(at);
    h.typed("!");
    let text = h.text();
    assert!(!text.contains("old"), "{text:?}");
    assert_eq!(text.replace('!', ""), "a\nnew\nc\n");
}

#[test]
fn selecting_across_a_deleted_block_takes_only_current_text() {
    let mut h = Setup::standard("a\nb\nc\n")
        .against("a\nsecret\nb\nc\n")
        .start();
    h.shift(Down);
    h.shift(Down);
    h.ctrl('c');
    let copied = h.lua("return table.concat(vim.fn.getreg('+', 1, true), '|')");
    assert_eq!(copied.as_str(), Some("a|b|"));
    h.press(Down);
    h.press(Home);
    h.ctrl('a');
    h.ctrl('c');
    let registers = h.lua("return vim.fn.execute('registers')");
    assert!(!registers.as_str().expect("text").contains("secret"));
}

#[test]
fn a_fold_never_hides_a_deleted_line_or_a_flag() {
    let mut h = Setup::vim("a\nb\nc\nd\n")
        .against("a\nb\ngone\nc\nd\n")
        .start();
    h.typed("ggzfG");
    assert!(
        h.shows("- gone") && h.shows("flag reason"),
        "{:#?}",
        h.editor()
    );
}

#[test]
fn wrapped_lines_keep_their_deletions_and_long_deleted_lines_scroll() {
    let long = format!("{}TAIL", "word ".repeat(30));
    let baseline = format!("{long}\nshort\n");
    let current = format!("short {}\n", "x".repeat(145));
    let mut h = Setup::vim(&current).against(&baseline).start();
    h.typed("$");
    assert!(h.shows("TAIL"), "scrolled sideways:\n{:#?}", h.editor());
    h.typed("0:set wrap\n");
    assert!(h.shows("- word word") && h.shows("xxxx"));
}

#[test]
fn a_large_file_with_many_deletions_stays_correct() {
    let baseline = numbered("line", 3_000);
    let current: String = baseline
        .lines()
        .filter(|line| !line.ends_with('0'))
        .map(|line| format!("{line}\n"))
        .collect();
    let mut h = Setup::standard(&current).against(&baseline).start();
    h.ctrl_key(KeyCode::End);
    assert!(h.shows("3000      - line 3000"), "{:#?}", h.editor());
    h.ctrl_key(KeyCode::Home);
    assert!(h.shows("10      - line 10") || h.shows("- line 10"));
    h.key(Up, KeyModifiers::NONE);
    h.typed("x");
    assert!(h.shows("+ xline 1"));
}

#[test]
fn control_characters_in_either_version_are_drawn_as_text() {
    let mut h = Setup::standard("a\u{1b}]52;c;x\u{7}\u{9b}\n")
        .against("b\u{1b}[2J\n")
        .start();
    let screen = h.screen().join("");
    assert!(!screen.chars().any(char::is_control), "{screen:?}");
    assert!(h.shows("^[[2J"), "{:#?}", h.editor());
}

#[test]
fn old_numbers_follow_their_text_above_and_below_the_same_line() {
    let mut h = Setup::vim("keep\n")
        .against("first\nsecond\nkeep\nfourth\nfifth\n")
        .start();

    let screen = h.editor().join("\n");
    for row in ["1   - first", "2   - second", "4   - fourth", "5   - fifth"] {
        assert!(screen.contains(row), "{row:?} in\n{screen}");
    }
}

#[test]
fn missing_final_newline_is_a_replacement_without_changing_source() {
    let mut h = Setup::vim("same").against("same\n").start();
    assert!(h.shows("1   - same"));
    assert!(h.shows("1 + same"));
    assert_eq!(h.saved(), b"same");

    h.typed(":set eol\n");
    assert!(!h.shows("- same"));
    assert!(h.shows("1 1   same"));
    assert_eq!(h.saved(), b"same\n");
}

#[test]
fn deletion_preserves_a_lone_carriage_return_in_the_baseline() {
    let mut h = Setup::vim("new").against("old\r").start();
    assert!(h.shows("1   - old^M"), "{:#?}", h.editor());
    assert_eq!(h.saved(), b"new");
}

#[test]
fn an_empty_placeholder_does_not_get_a_source_number() {
    let mut h = Setup::vim("").start();
    assert!(!h.shows("1 1"));
    h.typed("iword\x1b");
    assert!(h.shows("1 + word"));
    h.typed("ggdG");
    assert!(!h.shows("1 1"));
    assert_eq!(h.saved(), b"");
}

#[test]
fn a_newline_created_in_an_empty_file_is_a_real_added_line() {
    let mut h = Setup::vim("").start();
    h.typed("o\x1bggdd");
    assert!(h.shows("1 +"), "{:#?}", h.editor());
    assert_eq!(h.text(), "\n", "the host tracks the newline before a save");
    h.ctrl('q');
    assert!(!h.app.quit, "the added newline is an unsaved edit");
    assert_eq!(h.saved(), b"\n");

    h.typed(":set noeol\n");
    assert!(!h.shows("1 1") && !h.shows("1 +"));
    assert_eq!(h.saved(), b"");
}

#[test]
fn every_added_line_keeps_a_background_alongside_syntax() {
    use neovim_editor::theme::ADDED;
    use ratatui::style::Color;

    let current = "pass\nreturn new_first\nreturn new_second\nreturn new_third\n";
    let mut h = Setup::vim(current).against("pass\n").start();
    for text in ["new_first", "new_second", "new_third"] {
        let at = h.position(text);
        let screen = h.terminal.backend().buffer();
        let name = screen.cell(at).unwrap();
        let keyword = screen.cell((at.0 - 7, at.1)).unwrap();
        assert_eq!(name.bg, Color::from_u32(ADDED), "{text}");
        assert_eq!(name.bg, keyword.bg, "{text}");
        assert_ne!(name.fg, keyword.fg, "the token color stays visible");
    }
}
