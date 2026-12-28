# Domain Lens

An early exploration of an agent-independent terminal tool for understanding a system's data flow, inspecting and editing source, and reviewing Git changes without first committing.

- [Product spec](SPEC.md): interview-confirmed requirements and a proposed agent/worktree integration.
- [Implementation roadmap](PLANS.md): milestone goals and sequencing. [GitHub issues](https://github.com/mrspacerobot/domain-lens/issues) track the work.
- [Implementation guide](docs/implementation/README.md): architecture boundaries, plans for issues 1 to 33 of 40, and a prompt for learning with a model while writing the code yourself.
- [Codex workflow](docs/CODEX_WORKFLOW.md): researched guidance for implementing and reviewing one issue at a time.
- [Research](RESEARCH.md): Rust libraries, Git, temporary caches and agent integration.
- [Example flow](example-flow.json): a fictional ski weather example.
- [Example code](examples/ski_flow.py): the fictional classes used by the prototype.
- [Mockups](docs/mockups/README.md): the intended systems, flow, and code views, and the Herdr side pane.
- [Prototype references](prototypes/README.md): Python Textual editor, Windows-only terminal viewer and color previews. Retained as references until the Rust replacements are validated.

## Build the Rust workspace

The Rust app currently resolves a review's repository, worktree, branch, target and fixed baseline, lists the files that changed since that baseline, and prints both as text. The terminal UI, editor and analyzer are future issues.

Linux is the first development and validation platform; Windows and macOS are later targets. On Linux you need:

- [Rust through rustup](https://rust-lang.org/tools/install/), using the stable toolchain with rustfmt and Clippy that rust-toolchain.toml selects. The package uses Rust edition 2024, which requires Rust 1.85 or newer.
- A C compiler available as `cc`, such as GCC or Clang, with the C library development files. Cargo needs it to link today, and the Tree-sitter grammars planned for later issues will compile C.
- Git 2.31 or newer, to clone the repository and because Domain Lens runs it.

From a clean checkout:

```sh
git clone https://github.com/mrspacerobot/domain-lens.git
cd domain-lens
rustc --version
cargo --version
cargo build --locked
cargo run --locked -- --help
cargo run --locked -- --version
```

Run project checks from the repository root:

```sh
cargo fmt --check
cargo check --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

## Open a review

```sh
domain-lens [PATH] --target main    # choose a target for this branch and worktree
domain-lens .                       # reuse the stored target and baseline
domain-lens [PATH] --reset-base     # adopt today's merge base
```

PATH may be any directory inside a worktree, and defaults to the current directory when an option is given; with `cargo run --locked -- . --target main` you can try it from a checkout. Run without any argument, `domain-lens` prints help. The output names the repository, worktree, branch, `HEAD`, target and base, followed by the changed files:

```text
Changes:    4 files
  cancel.txt  [staged, unstaged]
      No net change: the working tree matches the base, but the index does not.
  new file.txt  [added, untracked]
  old.txt -> new.txt  [renamed, committed]
  unstaged.txt  [modified, executable bit changed, unstaged]
```

A file is listed when the base, `HEAD`, the index or the working tree differ, so a change that was undone later still appears, with a note. Untracked files are included unless they are ignored. The labels are independent: `added`, `deleted`, `modified`, `renamed`, `executable bit changed` and `file type changed` compare the working tree with the base (`renamed` also covers a rename that only `HEAD` or the index has); `committed`, `staged` and `unstaged` say which step holds a difference.

- Renames are followed one step at a time, from the base to `HEAD`, the index and the working tree, as `git status` sees each step: a path present on both sides of a step is the same file, whatever it now holds. A new file at the old path of a renamed one is listed on its own line.
- A file moved with `mv` and not added shows as a deletion and an untracked file. A file that is new on the branch and then renamed shows as an addition under its new name.
- Working files are identified as `git add` would store them, using a temporary index outside the repository. So configured clean filters such as Git LFS's run, as they do in `git status`, and a file whose filter or encoding fails is listed as unreadable. External diff and textconv helpers never run. The temporary index needs `TMPDIR` to be outside the worktree.
- Those programs come from the configuration of the reviewed repository, its registered submodules and your own. A directory that only happens to contain a repository, such as an unpacked archive, is listed with the commit it has checked out, and nothing it configures is run. A copy of the reviewed repository itself that came with its `.git` directory brings its configuration with it, so review only one you would run `git status` in.
- Content over 8 MiB is listed but not examined.
- Git decides which tracked files to read again from their timestamps and sizes.

The base is the merge base of the target and `HEAD` when you chose the target. It stays put when either moves; if the merge base would now differ, the output says so and `--reset-base` or another `--target` adopts a new one. A detached `HEAD` needs `--target` every time.

The choice is stored in `$XDG_STATE_HOME/domain-lens`, or `~/.local/state/domain-lens`, never in the repository. Domain Lens only runs read-only Git commands and does not fetch.

For an optimized binary, run `cargo build --locked --release`; on Linux it is written to `target/release/domain-lens`.

A Windows build was checked once, on 2026-10-30. Windows is not a current target, and macOS has not been verified.

The only third-party Rust dependencies are Serde and serde_json, for the JSON contracts, and sha2, for the identifiers of stored selections and reviews. Keep Cargo.lock tracked as more are introduced. See the [bootstrap evidence](docs/validation/dl-01-bootstrap.md) for the checks actually run (including that Windows build), the machines they ran on, and what remains unverified.

## Try the prototype

Linux is the first platform. The prototype requires Python. From this directory, run:

```sh
python3 -m venv .venv
.venv/bin/pip install -r requirements-prototype.txt
.venv/bin/python prototypes/map-flow-editor.py
```

Click a component and edit the fictional code on the right. **Ctrl+S saves to the real example file**; Ctrl+Q quits. The prototype checks whether a file changed on disk before overwriting it. It is an experiment, not a complete editor.

The earlier viewer, `prototypes/map-flow-tui.py`, is interactive only on Windows. On Linux, `python3 prototypes/map-flow-tui.py --snapshot` prints one frame; use `--ascii` if box-drawing characters are unsupported. `FLOW_EXPLORER_ROOT` can override the project root. The prototypes use a fixed example and are not connected to live agent activity.

The Rust workspace has no viewer yet. Agent skills, syntax highlighting, inline Git change highlights and a temporary flow cache remain proposed work. The current proposal uses a Rust analyzer for Rust and Java source facts, with agents connecting those facts and source evidence into domain flows. Read the product spec before implementation; the prototypes remain the interaction and visual reference.
