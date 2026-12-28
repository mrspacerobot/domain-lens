# Learning Rust with Domain Lens

## How we work

Follow [TEACHING.md](../TEACHING.md) for the teaching workflow. It requires browser lessons in both text and voice sessions, one small step at a time, and the accelerated loop: once the developer grasps a concept, the tutor writes the code and explains it. The generated lesson page is `${XDG_RUNTIME_DIR:-/tmp}/domain-lens-rust-lesson.html`, opened with `xdg-open`.

## Concepts covered

- `main.rs` contains the program entry point. The bootstrap reads command-line arguments, prints help or version information, and rejects unsupported arguments.
- A module groups related Rust code. `src/source/mod.rs` is the entry point for the `source` module.
- `pub mod source;` in `src/lib.rs` exposes the source module through the library; the binary does not compile a duplicate source module.
- A `struct` groups named fields into a type. `pub` makes an item accessible subject to its module's visibility.
- `SourceCodeRange` groups a file path and starting and ending lines. `PathBuf` is an owned filesystem path; `usize` is a platform-sized unsigned integer. Its constructor enforces one-based inclusive ranges: `line_start >= 1` and `line_end >= line_start`.
- `Result`, error enums, `Display`, and `Error` represent and explain invalid ranges. Public accessors expose values without making the fields mutable.
- An integration test under `tests/` exercises the library's public import path as an external caller. `clone()` retains an owned path for assertions; `expect()` extracts a valid test result or fails with a useful message.
- Shared contracts define the shape and meaning of information exchanged by the analyzer, viewer, and agent workflow. Issue 2 owns those contracts.

## Neovim reference

Commands are case-sensitive. Press Escape before entering a command, then Enter to execute it.

| Action | Command or keys |
|---|---|
| Create the source directory | `:call mkdir('src/source', 'p')` |
| Open a new source module file | `:e src/source/mod.rs` |
| Save the current file | `:w` |
| Start inserting text | `i` |
| Undo in normal mode | `u` |
| Find files | Space, f, f |
| Search project text | Space, f, g |
| Find open buffers | Space, f, b |
| Toggle file explorer | Space, e |
| Preview Git change | Space, g, p |
| Show current file diff | Space, g, d |
| Show symbol documentation | K |
| Go to definition | g, d |
| Code actions | Space, c, a |
| Rename symbol | Space, r, n |

Neovim is configured in the user's profile, separately from the repository. Installed tools include Telescope, Plenary, Gitsigns, nvim-tree, Tokyo Night, ripgrep, and rust-analyzer. Save-on-buffer-leave and persistent undo were configured for this learning workflow. These notes describe the local setup, not requirements for other contributors.

## Current lesson

Updated 2026-11-01 from the working tree on `issue-2-contracts`. Issue #2 remains incomplete; these notes describe learning progress, not complete acceptance evidence.

`src/source/source_code_range.rs` contains the validating range constructor, private fields, public accessors, error display, and unit tests. `src/lib.rs` exposes the source API; `tests/source_contract.rs` contains a public API test. Serde with derive support and serde_json are dependencies. `docs/contracts/README.md` contains a draft review-context example.

The private `SourceCodeRangeWire` in `src/source/source_code_range.rs` has the three private fields `path: PathBuf`, `line_start: usize`, and `line_end: usize`. The developer implemented `TryFrom<SourceCodeRangeWire>` for `SourceCodeRange` by passing those fields to `SourceCodeRange::new`. The conversion has been reviewed and checked; pause before the next small task.

Serde deserialization uses that fallible conversion, and `SourceCodeRange` supports serialization. Unit and public API tests cover JSON round trips and rejection of invalid line values and missing fields. The developer authorized the tutor to implement repetitive applications of already-covered concepts. The developer chose to leave the removed line-convention comment out. The constructor rejects native parent components and rooted paths; the portable path policy is incomplete and filesystem containment is not checked. Remaining contract examples and model families still belong to issue #2.

Most recent check: after the rooted-path change, `cargo test --locked` passed (14 tests) and `cargo fmt` ran. Subsequently a public test for the Windows drive-relative JSON path `C:outside.rs` was added and failed as expected: the current guard accepts it. Resumed 2026-12-06: the check reproduced 14 passed, 1 failed (the drive-relative test). The developer switched to the accelerated loop (see TEACHING.md). The developer attempted the `Component::Normal` allow-list; the review covered the missing import, `components()` yielding an iterator for `.all`, and using the result as the `if` condition. At the developer's request, the tutor completed it: `SourceCodeRange::new` now rejects empty paths and any non-`Normal` component, and the unit test `empty_path_is_rejected` was added. Checks run then: `cargo test --locked` passed (16 tests); Clippy with `-D warnings` was clean. Then the path rule was extracted into `is_invalid_source_path` and `is_navigation_component` (exhaustive `match`, no negated condition, no restating comments), and the `InvalidPath` message test was added. Checks run then: fmt check OK, 16 tests passed, Clippy clean. The tutor then explained portable JSON path text with a date-format analogy (the developer asked to be told the answers). `SourceCodeRangeWire.path` is now a `String`; `TryFrom` rejects text containing `\` or `:`, or any `/`-separated segment that is empty, `.` or `..` (`is_invalid_portable_path`, `is_navigation_segment`), before building the `PathBuf`. Public tests cover a nested accepted path and seven rejected non-portable forms. Checks run 2026-12-06: fmt check, `cargo check`, `cargo test` (18 passed), Clippy `-D warnings`, and `cargo run -- --help` all passed on Windows; non-Windows platforms are untested. Then serialization was made portable: path rules moved to `src/source/portable_path.rs` (`is_invalid_portable_text`, `is_invalid_native_path`, `to_portable_text`). `SourceCodeRange` derives `Clone` and serializes through `#[serde(into = "SourceCodeRangeWire")]`, joining components with `/`. `new` rejects paths that are not UTF-8 or whose portable text would fail the reader, so every constructed range serializes to text that reads back. Tests cover Unicode, native-to-`/` serialization, and names such as `bad:name.rs`. Checks run 2026-12-06 on Windows: fmt check, `cargo check`, `cargo test` (22 passed), Clippy `-D warnings`, and `--help` all passed; non-Windows platforms are untested. Windows reserved names (`CON`, `NUL`) and trailing dots or spaces are not yet rejected. Next lesson (dl-02 step 6): unknown-field policy, i.e. whether `#[serde(deny_unknown_fields)]` should reject typos such as `line_ende` in agent input. Before these changes, the full five-command Rust gate passed on an earlier working-tree state. Recheck live code and Git state when resuming.
