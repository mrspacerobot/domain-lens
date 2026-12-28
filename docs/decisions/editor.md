# Decision: the inline editor (DL-03)

**Status: Proposed, waiting for the developer's confirmation.**

Date: 2026-12-28. Issue: [#3](https://github.com/mrspacerobot/domain-lens/issues/3).
Evidence: [validation](../validation/dl-03-editor.md) and `experiments/inline-editor/`.

## Question

Can one view show the editable current source with read-only deleted baseline
lines in between, where deleted text can never enter the buffer, the selection,
the clipboard, undo history or the saved file?

Yes. A small widget of our own does it, and so does an existing crate,
`ratatui-code-editor`, with the limits described below. Edtui 0.11.11 cannot do
it cleanly.

## Recommendation: replace Edtui with our own widget

Keep Ratatui and Crossterm. Build the editor in this repository as three parts:
an editing model over one exact `String`, a projection that decides which rows
exist, and a renderer. The baseline is visible only to the projection and the
renderer, so no editing command can reach deleted text.

Three observations decide it. Each is a passing test in
`experiments/inline-editor/tests/edtui_findings.rs`, or follows from the source.

1. **No way to add rows.** `EditorView` draws the lines of `EditorState` and
   nothing else; its only gutter options are no, absolute or relative numbers.
   Deleted rows can be spliced around an off-screen render (we tried it, and it
   does work), but the adapter then owns the gutter, scrolling, paging and
   mouse mapping, redraws the whole file on every frame, and reads Edtui's page
   size as the file length.
2. **Edtui still owns the edits, and some alter source.** After undo, a new
   edit and redo, the new edit is discarded. Bracketed paste lands after the
   character at the cursor, moves to another line if it starts with a newline,
   and stores `\r` as text. Loading drops CRLF. The redo stack is private and
   the `Action` enum is closed, so redo cannot be cleared from outside; an adapter
   could only refuse to call it.
3. **Standard controls are missing.** The only modeless bindings are Emacs-like:
   no Shift selection, no Ctrl+Z. An adapter would write them anyway.

What Edtui would still have given us is its Vim mode, which is much larger than
ours. That is the real price of this recommendation.

### Why not one of the other libraries

**This is a closer call than the Edtui one.** `ratatui-code-editor` already
draws deleted baseline lines inside an editable view, and brings syntax
highlighting. Unlike Edtui, every behaviour we found that alters source is in
code an adapter can simply not call. We still recommend our own widget, for
three reasons:

1. **Its rows are closed.** The row type is private: current line, deleted line
   or fold marker. SPEC section 2 puts a review flag's reason beside its line,
   and the code mockup draws it as a row between lines (DL-40). We could not
   add that row without a fork. Its gutter is one number column with no
   marker, also not configurable.
2. **It would not take most of the work away.** We estimate 200 to 300 of the
   experiment's roughly 1,650 non-blank, non-comment source lines. We would
   still own key handling, Vim, clipboard, paste, paging, newline handling,
   the gutter and click correction. This is an estimate: only the gutter and
   the edit primitives were tried.
3. **The workarounds are delicate.** Our gutter would have to be painted over
   its output from our own comparison, matching its private row order. It also
   splits lines at form feed, lone `\r` and U+2028, where our projection does
   not, so those files would need special handling. CRLF files would have to be
   converted to LF in memory, which mixed line endings do not survive.

**Choose `ratatui-code-editor` instead if** syntax highlighting, code folding
and collapsed unchanged sections matter more than inline flag rows and exact
control of the gutter, or if its maintainer accepts hooks for custom rows and
gutter. Our recommendation leaves highlighting for DL-05 to build, which this
crate would have given us.

**As an edit model only** (text, cursor, selection, undo, with our projection
and renderer on top), neither library is worth it. Our model is `buffer.rs`
and `history.rs`, 204 non-blank, non-comment lines. After the adapter each one
needs, we estimate a net saving of 50 to 150 lines.

| Model | Would cost |
|---|---|
| `ratatui-textarea` | Text becomes a list of lines, so we handle CRLF and the final newline around it. The cursor counts characters and can split a combining character. No way to group edits: replacing a selection is two undo steps, and a Vim insert session cannot be one. Setting the cursor takes 16-bit line and column numbers. |
| `ratatui-code-editor` (`Code`) | Edits are exact and can be grouped, but it brings 16 Tree-sitter grammars and a system clipboard library to replace about 60 lines of history. The underlying `ropey` crate would do the same without them. |

## The reviews of our own editor

**21 defects have been found in our editor so far, about 2,100 lines of source,
and most of them lose or change source.** The experiment's own tests passed
before every round. That is as serious as the Edtui faults above.

| Round | Found | Examples |
|---|---|---|
| First independent review | 12 | Ctrl+A, then Ctrl+V with an empty clipboard, erased the file |
| While fixing it | 1 | Vim visual `p` replaced one character too many |
| Second independent review, of those fixes | 6 | `w` on the last word jumped back, so `wx` deleted the wrong character |
| Randomized test, written after the second review | 2 | The cursor could rest where Vim forbids, after a paste, a Shift+click or paging |

The fixes caused some of what came next. Of the second review's six, four were
introduced by fixes for the first (`w`, PageDown keeping a selection, and both
faults in the new hangup watcher) and two were earlier fixes that did not go far
enough (paste in Vim, the pending key). All 21 are fixed, each with a test that
failed first. The last round of fixes (`d62ea76`) has had no independent review.

Where they were:

| Area | First round (13) | Second review (6) | Randomized test (2) |
|---|---|---|---|
| Vim commands and Vim's cursor and key rules | 7 | 3: `w` past the end, paste, pending key | 2 |
| Code shared with standard controls | 6 | 3: paging selection, terminal restore, save against cleanup | 0 |

**A library would have avoided one of the 21**: the collapsed selection that
blocked Backspace, in the edit model (`ratatui-code-editor` handles it, tested).
It would have avoided none of the second review's six or the randomized test's
two. Neither library has Vim, paging, a save path or terminal handling. Run
against `ratatui-code-editor`, an empty insert erases a selection and a drag
from another pane selects, as ours did (both tested).

**The recommendation against a library stands**, because the defects are mostly
in code we would write either way. What changes is the price of writing it, and
the advice on Vim:

- **Vim is the largest source of defects: 12 of 21**, from about 20 commands.
  Ship standard controls first, and add Vim in DL-06 only for keys the developer
  names as needed. If broad Vim is a requirement, budget for it as the riskiest
  part of the editor.
- **Keep each rule in one place.** Vim's cursor position and the pending key
  are now handled once, in `App::on_event`, so a new command cannot forget them.
- **Carry `tests/random.rs` into DL-05 and DL-06** and have the code reviewed
  independently. The test checks invariants, not intent: it cannot tell that
  `w` landed on the wrong valid character.

Two findings matter for any editor on this stack. Crossterm 0.29 never returns
from `event::poll` once the terminal has hung up, so the application needs its
own watch (`hangup.rs`), and that watcher must restore the terminal and wait for
a save in progress.

## Feature matrix

Observed on Linux with headless tests; "ours" also in a pseudo-terminal.
"Source" means read in the crate's code but not exercised.

| Need | Edtui 0.11.11 | Replacement prototype |
|---|---|---|
| Deleted rows between editable lines | No; only by splicing an off-screen render | Yes |
| Separate old and new line numbers, `+`/`-` | No (source) | Yes |
| Deleted text kept out of buffer, clipboard, undo, save | Yes when spliced outside it | Yes, by construction |
| Insert at cursor, bracketed multi-line paste | Misplaced; `\r` kept | Yes; converted to the file's newline |
| Redo after a new edit | Restores stale text | Discarded |
| Undo depth | 100 steps | Unlimited |
| CRLF | Dropped on load | Preserved |
| Missing final newline | Preserved | Preserved and labelled |
| Shift selection, Ctrl+C/X/V/Z | No | Yes |
| Combining characters | Cursor can split them | Moved and deleted as one |
| Vim | Broad: motions, operators, text objects, find, search, dot-repeat (source) | Small subset, listed below |
| Line wrapping | Yes (source); its own docs warn about mouse use | No; scrolls sideways |
| Syntax highlighting | Built in, syntect (source) | None yet |
| Search | Yes (source) | None |
| Mouse click, drag, wheel | Yes; wheel also moves the cursor (source) | Yes; wheel scrolls only |
| System clipboard | On by default (`arboard` feature) | In-process only |

## Versions and licences

Built and tested with rustc and cargo 1.100.1. The experiment's `Cargo.lock`
is the exact record.

| Crate | Version | Licence | Use |
|---|---|---|---|
| ratatui (with ratatui-core 0.1.2, crossterm 0.29.0) | 0.30.2 | MIT | Terminal UI; needs Rust 1.88 |
| similar | 3.3.0 | Apache-2.0 | Line comparison |
| unicode-segmentation | 1.14.0 | MIT OR Apache-2.0 | Grapheme and word boundaries |
| unicode-width | 0.2.3 | MIT OR Apache-2.0 | Cell widths |
| signal-hook | 0.3.18 | Apache-2.0/MIT | Clean up on signals |
| rustix | 1.1.7 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | Notice a closed terminal |
| edtui (tests only) | 0.11.11 | MIT | Evidence; compatible with ratatui 0.30.2 |
| ratatui-code-editor (tests only) | 0.0.6 | MIT | Evidence |
| ratatui-textarea (tests only) | 0.9.5 | MIT | Evidence |

Edtui and Ratatui resolve to the same `ratatui-core`, so compatibility is not
the problem. Every crate built for Linux in the experiment has a permissive
licence.

Adopting this raises the minimum Rust version from the root's 1.85 to **1.88**
(Ratatui 0.30.2). DL-04 should make that change deliberately.

## The other libraries

The three versions were current on 2026-12-28. Their published source was read.
"Tested" means a passing test in
`experiments/inline-editor/tests/code_editor_findings.rs` or
`textarea_findings.rs`; everything else is from the source.

| Question | ratatui-textarea 0.9.5 | tui-textarea 0.7.0 | ratatui-code-editor 0.0.6 |
|---|---|---|---|
| Rows that are not in the buffer | No | No | Yes: deleted lines and fold markers only (tested) |
| Two number columns, `+`/`-` | No; one number column | No; one number column | No; can be painted over its padding (tested) |
| Scrolling | Widget; page and line calls | Widget; page and line calls | Widget; wheel only, no paging |
| Mouse | Wheel; `screen_to_data` for our own clicks | Wheel only | Click, drag, double and triple click |
| Redo after a new edit | Discarded (tested) | Discarded | Discarded (tested) |
| Undo | Per key; 50 steps unless raised (tested) | Per key; 50 unless raised | Per key; 1,000 (tested); can group (tested) |
| Bracketed paste | No handler; `insert_str` is exact but keeps a lone `\r` (tested) | No handler; same `insert_str` | No handler; `InsertText` is exact (tested) |
| Clipboard paste | Internal yank buffer | Internal yank buffer | System clipboard; reindents and drops the final newline (tested without the clipboard) |
| CRLF | End of line is after `\r`, so typing splits the ending (tested) | Same code shape; not tested | Same fault from a click; Enter writes bare `\n` (tested) |
| Missing final newline | Kept if the app splits and joins itself (tested) | Same; not tested | Kept (tested); no label on screen |
| Shift selection | Yes (tested) | Yes | Yes (tested) |
| Ctrl+Z | Not bound; Ctrl+U (tested) | Not bound | Yes |
| Other keys | Emacs-like; Ctrl+V pages down | Emacs-like | Unbound Ctrl+letter types the letter; Delete, Home, End, paging ignored (tested) |
| Combining characters | Cursor splits them (tested) | Cursor splits them | Grapheme movement |
| Vim | Not in the library; an example program | Not in the library; an example program | None |
| Syntax highlighting | None | None | Tree-sitter, including Rust, Java, Python |
| Works with ratatui 0.30.2 | Yes (tested) | **No**; built for 0.29 | Yes (tested) |
| Licence | MIT | MIT | MIT |
| Maintenance | Active; under the ratatui organisation; released 2026-11-28 | Last release 2024-10, last commit 2024-12 | One personal repository; six 0.0.x releases; last commit 2026-07 |
| Extra weight | Small | Small | 16 grammars compiled from C; `arboard` cannot be turned off |

## Cost and weaknesses of the replacement

- **We maintain an editor.** About 2,100 lines of source in the experiment,
  including the demo shell, and about 1,400 of its own tests. Bugs in it can damage
  source, as the review above shows.
- **Vim is thin.** Supported: `h j k l w b 0 $ G gg i a I A o O x dd yy p P v
  y d u Ctrl+R`, arrows, PageUp/PageDown. Not supported: counts, `c`, `e`, `D`,
  `J`, `r`, text objects, find, search, dot-repeat, registers, `V`, Ctrl+D/U/F/B.
  Each is new code. If broad Vim coverage matters most, this is the reason to
  reject the recommendation.
- **Performance is linear in file size on every key.** The whole file is
  compared again each time. Measured in a release build at 140x40, per
  keystroke: about 0.5 ms at 500 lines, 2 ms at 2,000, 8 ms at 10,000 and
  50 ms at 50,000. Undo history is unbounded.
- **Missing:** wrapping, syntax colours, search, indentation help (Tab inserts a
  tab, also in Python), system clipboard, Ctrl+Shift+Z.
- **Unicode:** widths come from `unicode-width`. Terminals disagree on some
  emoji sequences, which would misalign the cursor. No bidirectional text.
  Control and zero-width characters show as `�`.
- **CRLF and LF look alike:** a line that differs only by its ending shows as
  `-` and `+` with identical text.
- **A typing run is one undo step** until the cursor moves or another key is
  used, which is coarser than many editors.

## Adapter responsibilities

1. Hold one authoritative `String`. Never rebuild it from rows or split lines.
2. Give editing commands no access to the baseline or to rows.
3. Keep positions as byte offsets on grapheme boundaries, never screen rows.
4. Rebuild the projection after every edit against the same baseline.
5. Map clicks on deleted rows to a boundary; never to a deleted position.
6. Clear redo on every new edit; treat a paste as one step.
7. Convert pasted newlines to the file's newline.
8. Draw control characters as marks, so file content cannot drive the terminal.
9. Restore the terminal on return, error, panic and signal, and end when the
   terminal hangs up.
10. Ignore Ctrl and Alt letters as Vim commands, and drop a half-typed command
    on any other event except pointer movement and key releases.
11. Apply Vim's cursor rules after every event, not in each command.

## Conventions the projection fixes

- A line is compared with its terminator, so a missing final newline or a
  change between CRLF and LF is a change.
- A deletion anchors before a current line: 0 at the start of the file, the
  line count at the end. In a replacement, deleted rows come first.
- A text that is empty or ends in a newline gets one unnumbered row for the
  cursor, after any deletions at the end.
- Clicking a deleted row, text or gutter, puts the cursor at the start of the
  line it is anchored before, or the end of the text. The view does not move.
- A selection is a range of the current source. Copying across deleted rows
  copies only current text, and deleted rows are never highlighted.
- Up and Down skip deleted rows. PageUp, PageDown, the wheel and Ctrl+Up/Down
  can scroll through a deleted block of any length.

## What later issues should build on

- **DL-04:** start from `projection.rs`, `view.rs`, `cells.rs`, `hangup.rs` and
  their tests.
  Decide whether to keep `similar`, and whether to cache the projection instead
  of rebuilding it for both input and drawing.
- **DL-05:** start from `buffer.rs`, `history.rs`, `editor.rs` and
  `keys/standard.rs`. Its step "wire through the adopted buffer API" now means
  this API. Syntax highlighting needs a separate choice; it should produce
  foreground spans and leave change and selection backgrounds to the renderer.
- **DL-06:** extend `keys/vim.rs` over the same buffer and history. Agree the
  required key list first, since none of it comes free.
- **DL-07:** replace the newline rule here (first newline wins) with a real
  policy for mixed endings, BOM and encodings.

The experiment is disposable. Move the parts above into the application with
their tests, reviewed as new code.

## If the developer would rather use a library

Use `ratatui-code-editor`, not Edtui. It would mean: pin the exact version;
call its edit actions directly and never its key handler, copy, cut, paste or
Enter; convert CRLF to LF on load and back on save, and refuse mixed endings;
paint our gutter and correct clicks on deleted rows; write Vim; and give up
inline flag rows or fork it. Prototype that before DL-04.

**With Edtui.** It would mean: splice its off-screen render; write paste, standard controls,
paging and the wheel outside it; avoid its redo (or fix it upstream and wait
for a release); and convert CRLF around it. We do not recommend it.
