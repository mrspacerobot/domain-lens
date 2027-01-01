# Decision: what to build the editor on (DL-03)

**Status: Accepted by Dylan on 2026-12-28. Embed Neovim for the editor.**

Date: 2026-12-28. Issue: [#3](https://github.com/mrspacerobot/domain-lens/issues/3).
Evidence: [validation](../validation/dl-03-editor.md) and `experiments/neovim-editor/`.

## What the developer decided

> "seems like a bad idea to maintain an editor, but i do want this feature also
> with vim"

So the earlier recommendation, an editor widget of our own, is **rejected**
([appendix](#appendix-the-rejected-editor-of-our-own)). The feature stays: one
view with the editable current source and read-only deleted baseline lines in
between, standard controls by default and an optional Vim mode, beside a flow
pane. After trying the embedded prototype, Dylan confirmed the choice:

> “yes i want neovim the protoyp looks good.”

## Accepted design

Run `nvim --embed`, draw its screen into a Ratatui pane, and keep the file in
Domain Lens. Use Neovim's buffer, Vim commands, and virtual lines. The host owns the source
and displays Neovim's UI alongside the flow.

**It does not meet:** *all of a deleted block can be scrolled into view.*
Neovim never draws a virtual line more than a window's height above the line it
is attached to. A deleted block taller than the pane cannot be scrolled through.
The prototype shows such a block a page at a time (F4, Shift+F4), with a line
saying which part is shown. Every deleted line can be read, but not by scrolling,
and the wheel and Page keys jump over the rest.

**It costs:** a runtime dependency on Neovim, a standard mode that is a
modeless imitation built on a modal editor, and more lines of our own code than
the editor we rejected (none of them implement editing).

## The three candidates

| Criterion | Embedded Neovim | Modified `ratatui-code-editor` 0.0.6 | Modified Edtui 0.11.11 |
|---|---|---|---|
| Editing code we maintain | None: buffer, undo, motions and selection are Neovim's. About 110 lines of mappings and key filtering | A fork of the editor, or our own code around it | A fork of the editor, or our own code around it |
| Real Vim | Yes | None; we would write it | A Vim-like mode: broad, not Vim |
| Deleted lines in between | Yes, as virtual lines; **tall blocks are paged, not scrolled** | Built in; row type is private | No such rows; needs a fork or spliced render |
| Flag reason beside its line | Yes | No; needs a fork | No; needs a fork |
| Two number columns, `+`/`-` | Yes, `statuscolumn` | No; painted over its gutter, or a fork | No; needs a fork |
| Standard controls | Configured, with differences listed below | Mostly present; CRLF, paste and unbound keys need work | Mostly missing |
| Safety of the source | The host alone writes; two Neovim faults worked around | Edits are exact; its clipboard paste alters text; we own the save path | Its paste, redo and CRLF handling alter text; fixing needs a fork |
| The user installs | Neovim 0.11 or newer | Nothing | Nothing |

The library columns rest on the findings recorded in
`experiments/inline-editor/tests/` and the reading of their published sources.
No fork of either was made, so the size of one is not measured.

**Why not a library.** Both would make us maintain an editor, which is the
thing the developer ruled out, and neither gives real Vim.

**If others were to use Domain Lens**, the Neovim requirement would weigh more:
it would need a documented install step, testing against each supported Neovim
release, and probably other platforms. For one developer with Neovim 0.13.0
installed it weighs little. Without Neovim, Domain Lens would say so in one
message and stop.

## How it is embedded

`nvim --embed` with the `ext_linegrid` UI protocol: Neovim sends screen cells,
we copy them into Ratatui cells, and we send keys, mouse events and pastes back
over the same MessagePack-RPC channel that sets up the buffer and annotations.

**Why not a terminal pane** (`tui-term` 0.3.4 with `vt100` 0.18.1 and
`portable-pty` 0.9.0, all maintained and MIT). It was not prototyped. The
argument is structural:

- The RPC channel is needed anyway, for the baseline, the annotations, saving
  and the host's copy of the buffer. A terminal pane adds to it, not replaces it.
- Keys and mouse events would have to be encoded as terminal escape sequences
  for Neovim to decode again. `nvim_input` takes key names, and `nvim_paste`
  takes the pasted text itself.
- It adds a terminal emulator between Neovim and the screen, with its own width
  and colour behaviour, and three crates. It would replace about 280 lines
  (`grid.rs`, `input.rs`).

`nvim-rs` 0.10.0, the maintained Neovim client crate, was not used: it is
LGPL-3.0 and async. The client we need is about 100 lines over `rmpv`.

## Safety of the source

- The buffer is named `domainlens://<file>` and has no file behind it. Neovim
  never opens the real path.
- `:w`, `:wq`, `:x`, `ZZ`, `:update`, `:wall` and Ctrl+S reach the host through
  `BufWriteCmd`. Writing any other name, a line range or an append is refused.
- The host records format (LF or CRLF, BOM, final newline, emptiness) and writes
  the bytes. Mixed endings stay as they are. Invalid UTF-8 and files with NUL
  bytes are refused at start and left alone.
- Deleted lines and the flag are virtual lines. They are not buffer text, so
  they cannot be yanked, recorded, undone into or saved.
- The host keeps its own copy of the buffer. If Neovim exits with unsaved edits,
  crashes, is killed, or hangs and is restarted, it starts again with them. If
  the terminal closes, they are written beside the disposable copy.

**Faults found in Neovim 0.13.0.** Each was reproduced without our code:

| Fault | What we do |
|---|---|
| `v$`, Home, `A` on a line with a multibyte character inserts inside it | The host refuses to save text that is not UTF-8 |
| A click on the `statuscolumn` in Insert mode: typing afterwards cannot be undone | The host sends such clicks to the first column of text |

And three traps in using it, found by tests and now covered: a `<Cmd>` mapping
that moves the cursor in Insert mode also breaks undo; a key with no meaning is
typed as its name (`<S-Del>`) into the text; and `messagesopt=wait:500` swallows
the next key.

**The first two were found by a randomized test**, not by reading. Expect more
of this kind. They are rarer than the faults of our own editor and they are
Neovim's to fix, but the host's checks are what protect the file.

## Containment of the reviewed repository

Neovim starts with `--clean -u NONE -i NONE -n`, an emptied environment, every
XDG directory and `HOME` inside a private directory, and that directory as its
working directory. `nvim` is found only through absolute `PATH` entries.

| Attempt | Result |
|---|---|
| `.nvim.lua`, `.exrc`, `.nvimrc`, `plugin/`, `ftplugin/`, modeline, planted `init.lua`, `VIMINIT`, `./nvim` | Nothing runs |
| `:q`, `ZZ` with nothing unsaved | Domain Lens quits |
| `:q` with edits | Neovim refuses (E37) |
| `:q!`, `ZQ`, `:cq`, `:bd!`, `:bw!` with edits | Neovim restarts with the edits; Ctrl+Q discards them |
| `:e other`, `:split`, `:tabnew`, `:help` | Back to the one file in one window |
| `:e!` | Back to the last save, from the host's memory |
| `:w other`, `:saveas`, `:1w`, `:w >>` | Refused |
| `:!cmd`, `:r !cmd`, `:%!cmd`, `:terminal` | Run nothing (`shell` is `false`); `u` undoes an emptied filter |
| `gf`, `gF`, `gx`, `K` | Turned off |
| Recording and replaying macros | Works; nothing is written to disk |
| Swap, undo, backup, shada | None, anywhere |

**This is not a sandbox.** What the developer types in Vim mode runs with the
developer's rights: `:lua`, `system([...])` or `:source` on a file from the
repository can do anything. The protection is that nothing from the repository
runs by itself.

## Standard controls: what feels different

- The final newline is not selectable. Ctrl+A then Delete leaves one empty line.
- Copy, cut and paste with Ctrl+C/X/V use a clipboard private to Neovim. The
  system clipboard is neither read nor written; the terminal's own paste works.
- Ctrl+C or Ctrl+X without a selection does nothing.
- PageUp and PageDown move by Neovim's pages; the cursor lands near the top or
  bottom, not at the same screen row.
- An undo step is what was typed until the cursor moved or Enter was pressed.
- Enter keeps the indentation of the line.
- No Ctrl+Backspace or Ctrl+Delete word deletion, no Ctrl+Shift+Z.
- Keys that standard editing does not define do nothing.
- The last row of the pane is Neovim's command line, showing `-- INSERT --`.

Vim mode is Neovim with no configuration. Two keys are the host's: Ctrl+Q quits
(so it is not Vim's other block-selection key) and F2 switches controls.

## Cost

**Runtime dependency.** Neovim 0.11 is the oldest release that documents every
feature used (`virt_lines_overflow`, `messagesopt`). The prototype was checked
with the developer's 0.13.0 and rechecked during handoff on 0.11.6 and 0.12.2.
The version is checked at start.

**Code we would own**, counted without blank and comment lines:

| Part | Lines |
|---|---|
| Embedding: RPC, process, startup, screen, input | 670 |
| Keeping the file: save, containment, host copy, restart, routing | 750 |
| Deleted lines, gutter, flag, paging (Lua) | 255 |
| Standard controls | 85 |
| Demo shell: layout, flow, terminal, disposable copy | 500 |
| **Total** (1,807 Rust, 451 Lua) | **2,260** |

The rejected editor was about 1,650 by the same count (about 2,100 with blanks
and comments, against 2,700 here). **Neovim does not reduce the amount of code.**
It changes its kind: about 790 lines that defined what editing does become about
670 lines of plumbing with a protocol someone else defines.

**Performance**, release build, 140x40, on this machine: start 35 ms at 500
lines and 150 ms at 50,000; key press to frame 1.4 ms, 5 ms at 10,000 lines and
32 ms at 50,000. Memory about 20 MiB at 500 lines and 60 MiB at 50,000, both
processes together. The whole file is compared again on every change.

## Loading the developer's own Neovim configuration

It could be offered later as an explicit choice, off by default. It would bring
their keys and colours, and these risks:

- Plugins, language servers, formatters and project-local settings can run code
  from the reviewed repository.
- Format-on-save or trimming autocommands change what the host is asked to write.
- Plugins that set `statuscolumn`, folds, wrapping or their own diff signs would
  fight the annotations.
- Mappings can bypass standard controls and the behaviour the tests establish.
- A startup prompt or a slow plugin blocks the pane.

A smaller step would be a Domain Lens settings file of the developer's own, read
from outside the repository, for options and mappings without plugins.

## Conventions the view fixes

- A line is compared with its terminator, so a missing final newline or a
  change between CRLF and LF is a change.
- Deleted lines stand above the current line that follows them, or below the
  last line. In a replacement they come first. The flag stands directly above
  its line.
- Moving to another line brings the deleted block above it into view; reaching
  the last line brings the block after it into view.
- Folds are never drawn closed, so they cannot hide a deletion or a flag.
- Lines do not wrap; deleted lines scroll sideways with the source.

## What later issues become

| Issue | Was | Becomes |
|---|---|---|
| DL-04 projection | Positions, rows and mapping for our editor | **Much smaller.** Neovim maps positions. Left: the comparison and virtual lines, and tests of their edge cases |
| DL-05 editing and syntax | Write editing, undo, paste, highlighting | **Much smaller.** Highlighting comes from Neovim's runtime. Left: the embedding itself (screen, input, resize) and the standard-mode mappings, which need the most care |
| DL-06 Vim | Write a Vim subset | **Nearly gone.** Left: the mode switch, the indicator, and documenting the host's keys |
| DL-07 source I/O | Load and save bytes | **About the same.** The host still owns encoding, atomic replacement and external changes. Its input is Neovim's lines and buffer options |
| DL-08 guards | Dirty state, prompts, recovery | **About the same, plus** Neovim exiting, crashing or hanging |

The experiment is disposable. Move its parts into the application with their
tests, reviewed as new code.

## Versions and licences

Built and tested with rustc and cargo 1.100.1 and Neovim 0.13.0 (Apache-2.0,
installed by the developer, not distributed).

| Crate | Version | Licence | Why | Maintenance |
|---|---|---|---|---|
| ratatui | 0.30.2 | MIT | Terminal UI; needs Rust 1.88 | Active |
| rmpv (with rmp 0.8.15) | 1.3.1 | MIT | MessagePack values for the RPC channel | Released 2025-12; widely used |
| rustix | 1.1.7 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | Notice a closed terminal | Active |
| signal-hook | 0.4.7 | MIT OR Apache-2.0 | Clean up on signals | Released 2026-12 |

The experiment declares Rust 1.88 for Ratatui. Promoting these crates into the
application needs a separate dependency decision. DL-04 can share the Neovim
projection with the experiment without promoting terminal crates.

## Appendix: the rejected editor of our own

Kept as a record; the code is in `experiments/inline-editor/` and its full
reasoning in this file's history (`8c863e8`).

It showed that the view is possible: about 2,100 lines with a small Vim subset,
passing its tests. It was rejected because we would maintain an editor, and
because of what that already cost: **21 defects, most losing or changing
source**, found by two independent reviews and a randomized test although the
experiment's own tests passed before each. 12 were in about 20 Vim commands.

Its comparison of libraries still holds. Edtui 0.11.11 has no way to add rows,
places bracketed paste wrongly, redoes stale text after a new edit and drops
CRLF. `ratatui-code-editor` 0.0.6 draws deleted lines but its rows and gutter
are closed, and CRLF breaks on click and Enter. `ratatui-textarea` 0.9.5 has no
extra rows. Neither has Vim.

Lessons carried into the new experiment: one place for each rule, a randomized
test with invariants, independent review, and a watch for the closed terminal,
since Crossterm 0.29 never returns from `event::poll` after a hangup.
