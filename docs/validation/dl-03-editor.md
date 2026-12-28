# DL-03 validation: inline editor experiment

Date: 2026-12-28. Decision: [editor.md](../decisions/editor.md), proposed.

## Tested revision

Code: `d62ea76` on `issue-3-inline-editor`, which includes the merge of the
reviewed DL-02 contracts (`4d24898`, `e857a63`). The commit that adds these results also lowers the
randomized test from 600 runs to 300 and otherwise changes documentation.

Linux 7.4.0-6-cachyos, rustc and cargo 1.100.1.

## Commands and results

In the repository root; `Cargo.toml`, `Cargo.lock`, `src/` and `tests/` are
unchanged by DL-03 (compared with `199597b`), as are `examples/`, `prototypes/`
and `example-flow.json`.

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo check --locked` | pass |
| `cargo test --locked` | pass, 84 tests |
| `cargo clippy --locked --all-targets -- -D warnings` | pass |
| `cargo run --locked -- --help` | pass |

In `experiments/inline-editor/`:

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `env -u WAYLAND_DISPLAY -u DISPLAY cargo test --locked` | pass, 116 tests (36 record other crates: 11 Edtui, 17 ratatui-code-editor, 8 ratatui-textarea) |
| `cargo clippy --locked --all-targets -- -D warnings` | pass |
| `cargo build --locked` | pass |
| `python3 -I pty/pty_pass.py target/debug/inline-editor <scratch dir>` | pass, 54 checks, 0 failures |

The last row is a **pseudo-terminal pass**: the real binary on a pty, driven by
a script that sends xterm key and SGR mouse sequences. No terminal emulator
drew anything.

## Library comparison

The published sources of `ratatui-textarea` 0.9.5, `tui-textarea` 0.7.0 and
`ratatui-code-editor` 0.0.6 were downloaded from crates.io and read. Version
dates come from the crates.io registry, repository activity from GitHub's
public API. The last two libraries have tests here; `tui-textarea` was not
built or run, because it targets ratatui 0.29.

`ratatui-code-editor` links the system clipboard library with no way to turn it
off. Its tests call no clipboard method or action, and ran with the display
variables unset.

Keystroke cost with a one-line change and the diff shown, release build,
140x40, measured once with a temporary test that is not committed:

| Lines | 500 | 2,000 | 10,000 | 50,000 |
|---|---|---|---|---|
| ratatui-code-editor, plain text | 0.5 ms | 1.5 ms | 7 ms | 36 ms |
| ratatui-code-editor, Rust highlighting | 1.4 ms | 4.4 ms | 22 ms | 115 ms |

The line savings quoted in the decision are estimates. No adapter over either
library was written beyond the gutter painting test.

## Code review findings

An independent review reported 12 defects. All were reproduced before fixing:
15 tests in `tests/review.rs` failed, as did the closed-terminal cases of the
pty pass (the program kept running and left its copy). One more defect, Vim
visual `p` replacing an extra character, was found and tested the same way.

| Finding | Test |
|---|---|
| 1 empty paste | `r1_…` (two) |
| 2 quit warning | `r2_…` |
| 3 Ctrl/Alt letters | `r3_…` |
| 4 pending command | `r4_…` |
| 5 Shift+PageDown | `r5_…` |
| 6 `G` and the row after the last newline | `r6_…` (two) |
| 7 hangup | pty pass: closed terminal with and without SIGHUP, SIGHUP alone |
| 8 empty selection | `r8_…` |
| 9 PageDown moves up | `r9_…` (two) |
| 10 `dd`, `p` line endings | `r10_…` (two) |
| 11 repeated `p` | `r11_…` |
| 12 drag from outside | `r12_…` |
| Visual `p` | `r13_…` |

The Vim expectations for 6, 11 and the visual `p` were compared with Vim run
headless. One difference is deliberate: after `dd` and `p` on a one-line file,
Vim keeps an extra empty line, and ours returns the file byte for byte.

Findings 1, 8 and 12 were also run against `ratatui-code-editor`
(`tests/code_editor_findings.rs`, `review_…`).

### Second review

It reported six defects in the fixes above. All were reproduced first.

| Finding | Area | Test |
|---|---|---|
| 1 `w` and other motions past the last line | Vim | `s1_…` |
| 2 PageDown kept a selection | Shared | `s2_…` (two) |
| 3 terminal paste past the end in Vim | Vim rule, paste code | `s3_…` |
| 4 pending key kept across clicks and resize | Vim rule, app routing | `s4_…` (two) |
| 5 watcher left the alternate screen and mouse on | Shared | pty pass, `--stall` |
| 6 cleanup left `save.tmp` behind | Shared | `s6_…` (two) |

### Randomized test

`tests/random.rs` sends 80 random keys, pastes, clicks and page moves per run to
small sources in both modes, with a fixed seed. After every event it checks the
cursor and selection are on grapheme boundaries, Vim's cursor rules, that undoing
and redoing everything gives the original and current bytes, and that no baseline
text reached the source.

Run against the code before the second round of fixes (600 runs), 85 runs failed,
all on where Vim's cursor rested:

| First failure in the run | Runs | Status |
|---|---|---|
| Normal mode past a line's last character after a paste, such as onto an empty line | 49 | New, `t1_…` |
| After the final newline, by paste | 21 | Review finding 3 |
| Visual mode on that row, by Shift+click or PageDown | 15 | New, `t2_…` |

It found no boundary, undo or baseline fault. After the fixes it passed, also in
a one-off run of 40,000 runs of 120 events.

## Evidence per acceptance criterion

### Current source plus deleted annotations beside a static flow

- Captures from Ratatui's test backend: [140x40](dl-03-captures/140x40.txt) and
  [80x24](dl-03-captures/80x24.txt). The flow is `example-flow.json`, loaded
  with `domain_lens::flow::compat::adapt_v1`. Old and new numbers are separate
  columns, with `+` and `-` as well as background colour. Captures hold text
  only; colours were not looked at by a person.
- `tests/render.rs` compares both captures and checks that a full selection
  highlights no deleted row.
- `tests/projection.rs`: deletions at start, middle and end; replacement; empty
  baseline and current; a 200-line block; missing final newline; row and
  position mapping.

### Movement, selection and copy across deletions, paste, undo/redo, controls, Vim

`tests/editing.rs` and `tests/vim.rs` send Crossterm events through the same
entry point as the terminal. Expected strings are written by hand.

| Behaviour | Test |
|---|---|
| Insert, replace, delete lines | `insert_replace_and_delete_lines_save_only_current_source` |
| Copy, cut, select all across a deletion | `copy_and_cut_across_…`, `select_all_copies_…` |
| Paste across a deletion; multi-line; leading newline | `paste_over_a_selection_…`, `paste_lands_exactly_…` |
| Undo to original bytes, redo | `undo_returns_the_exact_original_bytes_…`, `a_new_edit_discards_redo` |
| Click and drag on and across deleted rows | `clicking_a_deleted_row_…`, `a_drag_across_…`, `a_click_on_a_deleted_row_does_not_move_the_view` |
| Paging and wheel through a long block | `the_keyboard_can_page_through_…`, `the_wheel_and_ctrl_arrows_…` |
| Unicode, wide and combining | `wide_and_combining_…`, `a_click_on_either_half_…` |
| Missing final newline, CRLF, empty files | `a_missing_final_newline_…`, `crlf_files_…`, `empty_baseline_and_empty_current` |
| Vim indicator, commands, selection, undo | all of `tests/vim.rs` |

The pseudo-terminal pass also covered typing, bracketed paste, copy across
deleted rows, undo, redo, a mouse click on a deleted row, wheel, page keys and
Vim `dd`/`u` at 80x24. The clipboard is in-process; the system clipboard was
never read or written.

### Only current source is saved, to a disposable fixture

- Saved bytes are compared with hand-written expectations headlessly and in the
  pty pass (there, the unchanged part of the expectation is the fixture file).
- The demo takes no file path. It writes its own copy in a new private directory
  under `TMPDIR`, refuses a `TMPDIR` inside a Git working tree, and replaces the
  copy by rename so a planted symlink is not followed (`tests/fixture.rs`).
- Cleanup: the copy and its directory are removed after quit, error, panic and
  SIGTERM, SIGHUP or a closed terminal (pty pass), and files it did not create are left (`tests/fixture.rs`).
  SIGKILL or power loss would leave the directory behind.
- `the_demo_leaves_the_repository_example_untouched` and the unchanged `git
  status` cover the repository examples.

### Versions, Linux results, limitations, decision

In [editor.md](../decisions/editor.md). The replacement is prototyped far enough
to run every behaviour above.

## Terminal restoration

After quit, forced error, forced panic and SIGTERM, the pty's termios settings
equalled those before launch, and the output left the alternate screen, turned
off mouse capture and bracketed paste, and showed the cursor.

## Not checked

- Ghostty 1.4.0, Alacritty 0.17.0 and Herdr 0.9.5 are installed here but the
  demo was **not** run in any of them. No window was opened.
- Real keyboard and mouse input, colours, cursor shape and position as drawn,
  resizing a live window, IME and dead-key input, emoji alignment.
- The system clipboard, including the terminal's own copy and paste. With mouse
  capture on, terminal selection usually needs Shift.
- Kitty keyboard protocol, tmux, SSH, non-UTF-8 locales, other platforms.
- Files over 50,000 lines, very long single lines, memory use.
- The fixes for the second review and the randomized test have not been reviewed
  independently.
- A save that hangs (a stuck file system) would also hang the watcher.
- A real terminal window being closed; only the pty master was closed.

## Manual checklist (a few minutes)

Run in Ghostty, then Alacritty, then a Herdr pane:

```text
cd experiments/inline-editor && cargo run --locked
```

Add `-- --vim` to start in Vim mode. Nothing outside a temporary copy is written.

1. Flow on the left; `-` rows and `+` rows are readable and clearly different.
2. Arrow down to line 22 and through the deleted block: the cursor skips it.
3. Click a deleted row, type a letter: it appears at the start of the `+` line
   below the block. Ctrl+Z.
4. Shift+Down across the block, Ctrl+C, Ctrl+End, Ctrl+V: no deleted text.
5. Paste two lines from another application with Ctrl+Shift+V: they land at the
   cursor, unaltered. Ctrl+Z removes both at once.
6. Drag with the mouse, use the wheel, PageUp and PageDown.
7. Look at the `雪 Śnieżka, café` line: arrow across it, cursor stays aligned.
8. F2, then `dd`, `p`, `u`; the header shows the mode.
9. Resize the window narrow and wide.
10. Ctrl+S, type, Ctrl+Q (warns), Ctrl+Q: the shell is normal afterwards.
