# DL-03 validation: Neovim as the editor

Date: 2026-12-28. Decision: [editor.md](../decisions/editor.md), accepted by Dylan.

## Tested revision

Branch `issue-3-inline-editor`, the code of the commit that adds this file.
Linux 7.4.0-6-cachyos, rustc and cargo 1.100.1, Neovim 0.13.0 for the original pass. See the handoff checks below for stable versions.

## Commands and results

In the repository root; `Cargo.toml`, `Cargo.lock`, `src/`, `tests/`,
`examples/`, `prototypes/` and `example-flow.json` are unchanged by DL-03.

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo check --locked` | pass |
| `cargo test --locked` | pass, 85 tests |
| `cargo clippy --locked --all-targets -- -D warnings` | pass |
| `cargo run --locked -- --help` | pass |

In `experiments/neovim-editor/`:

| Command | Result |
|---|---|
| `cargo fmt --check` | pass |
| `cargo test --locked` | pass, 90 tests |
| `cargo clippy --locked --all-targets -- -D warnings` | pass |
| `cargo build --locked` | pass |
| `python3 -I pty/pty_pass.py target/debug/neovim-editor <scratch dir>` | pass, 82 checks, 0 failures |
| `python3 -I pty/measure.py target/release/neovim-editor <scratch dir>` | results below |

The headless tests drive the real application with Crossterm events against a
real Neovim and draw on Ratatui's test backend. The **pseudo-terminal pass**
runs the real binary on a pty with xterm key and SGR mouse sequences. No
terminal emulator drew anything.

Every Neovim ran with `--clean` in a private directory. The developer's Neovim
directories and the system clipboard were never touched.

## Handoff review

Reviewed `8c863e8..2cbb2a4` and the follow-up fixes on the worktree based on
`2cbb2a4`. Dylan accepted embedded Neovim. The earlier experiment remains in
`experiments/inline-editor/` as comparison evidence.

| Finding | Fix and retest |
|---|---|
| Neovim 0.11 and 0.12 could show the wrong old line number beside a virtual row. | The number and sign are now part of the read-only row. The regression has deleted text above and below the same current line. |
| Reload restored only text and could treat unsaved recovered text as the last save. | Restore the saved bytes' format and lines, including after restarting Neovim. A regression covers BOM, CRLF and final newline settings. |
| Ctrl+Q could exit with edits still queued. A large paste could block the host when Neovim stopped reading. | Check deferred input before acting on Ctrl+Q, without typing into Vim. Send RPC writes in order from a separate thread so hang detection and restart remain available. |
| Custom short files got the sample's flag and baseline. Names such as `save.tmp` could collide with prototype files. | Keep sample annotations in the sample, isolate the disposable source copy, and validate that the fixture receives a file name. |
| Long scratch paths could leave a truncated Neovim socket behind. The first frame after resizing could still use the old editor dimensions. | Bind a relative socket in Neovim's private directory and use the actual new frame size. The PTY pass checks cleanup and the editor's child exits. |

Handoff checks ran on Debian Linux 6.18.64 with Rust 1.101.0. The root
format, locked check, Clippy and CLI help passed, along with 85 tests. The
experiment format, locked check, Clippy and build passed. The full experiment
suite passed 97 tests on Neovim 0.12.2. The PTY suite passed 90 checks on each of
0.11.6 and 0.12.2. CachyOS, Ghostty, Alacritty and Herdr were outside this
handoff run. Long deleted blocks still use F4 and Shift+F4.

## Evidence by topic

| Topic | Tests |
|---|---|
| Deleted and added lines, numbers, flag, edge cases | `tests/virtual_lines.rs` |
| Standard controls | `tests/standard.rs` |
| Vim controls, save commands | `tests/vim.rs` |
| Bytes: LF, CRLF, mixed, BOM, no final newline, empty, invalid UTF-8, NUL | `tests/bytes.rs` |
| Containment, quit and write commands | `tests/containment.rs`, pty pass |
| Missing, failing, silent, old, killed and hung Neovim; prompts; sizes | `tests/failures.rs`, pty pass |
| Scenarios of the earlier defects, Neovim faults | `tests/defects.rs` |
| Random input with a fixed seed | `tests/random.rs` |
| Screens at 80x24 and 140x40 | `tests/captures.rs`, [80x24](dl-03-captures/neovim-80x24.txt), [140x40](dl-03-captures/neovim-140x40.txt) |

Captures hold text only; colours were not looked at by a person. The 80x24
capture is taken after one PageDown.

The rejection of Neovim versions older than 0.11 is covered by a unit test on a simulated version answer.

### Randomized test

`tests/random.rs` sends 60 runs of 60 random keys, pastes, clicks, wheel turns
and control switches. After every event the host's copy must equal Neovim's
buffer and hold no baseline text; a broken character must not be saved. At the
end, undoing everything must give the original bytes, and no register may hold
baseline text.

Longer one-off runs found what the short one did not: a split multibyte
character and undo losing typed text (status column click, `<Cmd>` mappings).
Each now has its own test. BIG_RUN

### Virtual line edge cases

| Case | Result |
|---|---|
| Deletions before the first line | Neovim hides them by default; shown by setting `topfill` |
| Deletions after the last line | Hidden on reaching the line by default; scrolled into view |
| Block shorter than the window | All reachable by arrows, Page keys, Ctrl+arrows and wheel |
| **Block taller than the window** | **Cannot be scrolled through.** Readable a page at a time with F4 |
| Empty or emptied file | Deletions shown |
| Wrapped lines (`:set wrap`) | Deletions shown; deleted lines are cut at the edge |
| Clicking a deleted line | Cursor goes to current text; nothing deleted can be edited |
| Selecting across one | Only current text is selected and copied |
| Folds | Never drawn closed |
| 3,000 lines with 300 deletions | Correct at both ends |

## Measurements

Release build, 140x40. Files have one line in 100 deleted and one in 97
changed. Start is the median of five, to the first screen with text. Key to
frame is from writing the key to the pty until its character arrives back, 40
presses; a terminal's own drawing is not included.

| Lines | 500 | 10,000 | 50,000 |
|---|---|---|---|
| Start | 35 ms | 46 ms | 150 ms |
| Key to frame, median | 1.4 ms | 5.2 ms | 32 ms |
| Key to frame, 95th percentile | 2.0 ms | 11 ms | 37 ms |
| Memory, Domain Lens | 6 MiB | 9 MiB | 20 MiB |
| Memory, Neovim | 15 MiB | 21 MiB | 42 MiB |

## The 21 defects of the rejected editor

| Old defect | With Neovim |
|---|---|
| Empty paste erases a selection (1) | **Came back** in the first standard-mode mapping; fixed |
| Collapsed selection (8) | **Came back**, worse: typing replaced a character; fixed |
| PageDown moves up (9) | **Came back**; fixed for PageUp and PageDown. Shift+Page not checked |
| Ctrl and Alt letters (3) | Standard mode forwards only its own keys; in Vim mode they are Vim's |
| Quit warning, paging with a selection, drag from outside (2, 12, s2) | Tested; do not occur |
| Vim commands and cursor rules (4, 5, 6, 10, 11, 13, s1, s3, s4, t1, t2) | Neovim's own behaviour. `p` over a selection with an empty register deletes it |
| Closed terminal (7), half-saved file (s6) | Tested; do not occur |
| Watcher not restoring a stuck terminal (s5) | Same code as before; **not re-tested** here |

## Not checked

- Ghostty, Alacritty and Herdr: the demo was not run in any of them.
- Real keyboard and mouse, colours, the cursor as drawn (its shape does not
  follow the Vim mode), live window resizing, IME and dead keys, emoji widths.
- The system clipboard. With mouse capture on, terminal selection usually needs
  Shift.
- Neovim 0.11 and 0.12, other platforms, tmux, SSH, non-UTF-8 locales.
- Very long single lines; files over 60,000 lines.
- A paste large enough to fill the pipe to a hung Neovim would block Domain Lens.
- A terminal restored after a forced error or panic (checked for the earlier
  experiment with the same `terminal.rs`).
- No independent review of this experiment yet.

## Manual checklist (a few minutes)

Run in Ghostty, then Alacritty, then a Herdr pane:

```text
cd experiments/neovim-editor && cargo run --release --locked
```

Add `-- --vim` to start in Vim mode. Nothing outside a temporary copy is written.

1. Flow on the left; `-` rows, `+` rows and the flag are readable and distinct.
2. Arrow down through the deleted block: the cursor skips it.
3. Click a deleted row, type a letter: it lands in current text. Ctrl+Z.
4. Shift+Down across the block, Ctrl+C, Ctrl+End, End, Ctrl+V: no deleted text.
5. Paste two lines from another application with Ctrl+Shift+V.
6. Drag with the mouse, use the wheel, PageUp and PageDown.
7. Look at the `雪 Śnieżka, café` line: arrow across it.
8. F2, then `ci"`, `.`, `u`, `:w`; the header shows the mode.
9. Make the window short and press F4 above a deleted block.
10. Ctrl+S, type, Ctrl+Q (warns), Ctrl+Q: the shell is normal afterwards.

## The earlier experiment

`experiments/inline-editor/` (our own editor and the library tests) was
validated at `d62ea76`: its tests, 116 then, and a 54-check pty pass passed. Its
findings are summarised in the decision's appendix, and the full earlier record
is in this file's history (`8c863e8`).
