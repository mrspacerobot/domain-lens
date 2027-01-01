# DL-04 source-to-screen projection

[Issue #4](https://github.com/mrspacerobot/domain-lens/issues/4) builds on the
[accepted Neovim editor](../decisions/editor.md).
The implementation worktree starts at `a5b29bf` on
`issue-3-inline-editor`.

The application library provides `src/editor/projection.lua`. The embedded
editor loads that module and uses Neovim's histogram diff to map current rows
to the supplied baseline. The projection reports unchanged old numbers,
inserted ranges, and deleted baseline ranges anchored before a current row or
after the last row. Deleted lines use Neovim virtual rows. Neovim handles
cursor movement, selection, and mouse coordinates in the editable buffer.

| Acceptance case | Evidence |
|---|---|
| Insertion, deletion, and replacement use both line numbers and explicit signs | `tests/virtual_lines.rs` checks replacements, start and end deletions, multiple deleted lines adjacent to the same row, and rendering added spans. |
| Empty source and missing final newline stay distinct | The tests create one real newline from an empty document, verify the pending edit before saving, and show a final-newline-only replacement. The placeholder row has no source line number. |
| Mouse and keyboard stay on current source | Clicking a removed line and typing changes only current text. Selecting across a deletion copies only current text. The fixed-seed editor test checks that no deletion enters a buffer or register. |
| Highlight updates use the same baseline | Typing shows a replacement, and removing that edit removes the highlights. The tests also inspect the separate syntax foreground and added-line background. |
| Long deletion blocks remain readable | Real Neovim tests page through every line of a 70-line deletion above, within, and below current source. F4 and Shift+F4 remain necessary for blocks taller than the pane. |

Comparison preserves final-newline and LF/CRLF differences. A lone carriage
return in a baseline line is still displayed. BOM information belongs to
source serialization. These checks use disposable data and real embedded
Neovim. The main application gains no crate dependency for this issue.

## Verification

Debian Linux 6.18.64, Rust 1.101.0. The root format, locked check, Clippy,
CLI help, and 85 tests passed. The prototype format, locked check, Clippy,
and build passed. On Neovim 0.11.6 and 0.12.2, all 31 focused projection,
source-byte, and capture tests passed. On Neovim 0.12.2 the full suite
passed 102 tests, and the pseudo-terminal pass passed all 90 checks.

An independent mapping check exercised 150,544 baseline/current pairs on
each Neovim version. It checked that every old and current row appeared once
in the relevant mapping and that unchanged rows had equal source bytes.
The handoff used scripted Linux PTYs. Actual CachyOS terminal emulators and
Herdr remain for target-terminal validation.
