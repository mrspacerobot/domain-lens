# DL-01 bootstrap evidence

Issue: [#1](https://github.com/mrspacerobot/domain-lens/issues/1). Updated: 2026-10-30.

Starting revision: `0ed439075fa561c7baf955628d979fe660ee299c` on `main`. The prior bootstrap handoff recorded a clean starting tree. At this verification the bootstrap was already uncommitted: README.md was modified and .gitignore, AGENTS.md, Cargo.lock, Cargo.toml, docs/validation/, rust-toolchain.toml, and src/ were untracked. Results refer to that working tree, not the starting commit.

## Decisions and scope

- One root workspace and edition-2024 binary package, with stable Rust, rustfmt and Clippy. Rust 1.85 is the declared minimum, not a tested compatibility claim.
- The dependency-free CLI offers help and version output and rejects unsupported arguments. The viewer, editor, Git integration and analyzer remain future work.
- Cargo.lock contains the root package and is intended to be committed. Locked checks accepted it.
- The prototypes and example files remain reference material; no source-writing tests were run against them.

## Environment and checks

On Windows, `rustc 1.99.1 (58cf8f9c3 2026-10-13)` and `cargo 1.99.1 (5f94df478 2026-08-27)` are available. The active toolchain is `stable-x86_64-pc-windows-msvc`, with rustfmt and Clippy installed. Neither `link.exe` nor `cl.exe` was found on PATH; the Visual Studio Installer probe found no installation with the C++ tools.

| Command | Result |
|---|---|
| `cargo fmt --check` | Passed |
| `cargo check --locked` | Passed |
| `cargo test --locked` | Failed: MSVC linker `link.exe` not found |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed |
| `cargo run --locked -- --help` | Failed: MSVC linker `link.exe` not found |
| `git diff --check` | Passed for tracked changes |

The earlier handoff reported that Rust was unavailable; the results above supersede that environment observation. Linking, executable output and exit behavior remain unverified. There are currently no behavioral tests. No interactive terminal, Herdr, macOS, or clean-checkout build has been verified.

## Remaining acceptance evidence

Install the Visual Studio Build Tools C++ workload and Windows SDK, then rerun the failed commands and check no arguments, `--version`, unsupported and extra arguments for output and exit status. Verify the documented build from a clean checkout. Do not claim issue completion until the binary runs and the remaining checks pass.

## Follow-up: 2026-10-30

After installing Visual Studio Build Tools with the C++ workload, the binary linked successfully. On commit `ad001cd` with uncommitted CLI tests and this evidence update, `cargo fmt --check`, `cargo check --locked`, `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo run --locked -- --help` all passed. Three integration tests exercised help, version, invalid and extra arguments, including exit status and output. A clean-checkout build and actual terminal or harness compatibility remain unverified.

## Linux: 2026-12-28

Linux is now the first platform, so these results, not the Windows results above, are the current bootstrap evidence.

Starting revision: `33727f8` on `issue-1-rust-workspace`, with a clean working tree. Tested revision: `74dd55036503dc88fed39ff79db3bd31981138a9`, which contains the README, AGENTS.md and pull request template changes. The commit that adds this section changes only this file.

### Machine

CachyOS, Linux 7.4.0-6-cachyos, x86_64. Checked, nothing installed for this run:

- rustup 1.29.4; active toolchain `stable-x86_64-unknown-linux-gnu`, selected through rust-toolchain.toml
- `rustc 1.100.1 (20ddd0171 2026-11-25)`, `cargo 1.100.1 (3acc79c0c 2026-11-05)`
- `rustfmt 1.11.0-stable`, `clippy 0.1.100`
- C compiler: `cc` is GCC 16.2.1 (`/usr/bin/cc`); clang 23.1.7 is also present but was not used to build
- git 2.98.0; Python 3.14.10 as `python3` and `python`

### Clean checkout

Cloned `issue-1-rust-workspace` from the local repository (not from GitHub) into a new scratch directory with no `target/`, ran the README's commands there, and deleted the directory afterwards. The existing rustup toolchain and Cargo home were used.

| Command | Result |
|---|---|
| `rustc --version`, `cargo --version` | 1.100.1, both |
| `cargo build --locked` | Passed |
| `cargo run --locked -- --help` | Passed, printed usage, exit 0 |
| `cargo run --locked -- --version` | Passed, `domain-lens 0.1.0`, exit 0 |
| `cargo fmt --check` | Passed |
| `cargo check --locked` | Passed |
| `cargo test --locked` | Passed: 3 integration tests, 0 unit tests |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed |
| `cargo build --locked --release` | Passed; `target/release/domain-lens` is an x86-64 ELF executable |
| `git status --short` | Clean after the build |

The release binary was also run directly: no arguments, `--help` and `-h` printed usage and exited 0; `--version` and `-V` printed the version and exited 0; `bananas` and `--help extra` printed an error and exited 2.

In the worktree at the same revision, fmt, check, test, clippy, release build, `--help` and `git diff --check 33727f8` also passed. Separately, on the unchanged prototypes, `python3 prototypes/map-flow-tui.py --snapshot --ascii` printed a frame with bytecode writing disabled; the Textual editor was not run.

### Acceptance criteria

| Criterion | Evidence |
|---|---|
| Toolchain and Linux prerequisites documented from the actual machine | README "Build the Rust workspace"; machine list above |
| Minimal binary prints help and exits cleanly; Cargo.lock pins dependencies | Help and exit results above; `--locked` commands passed with the tracked Cargo.lock (no third-party dependencies yet) |
| Guidance with real commands, issue scope, fixture-only editing | AGENTS.md "Rust workspace", opening paragraph and "Project hygiene", "Source safety and references" |
| Code review section | AGENTS.md "Code review" |
| Pull request template with Screenshots | `.github/pull_request_template.md` |
| Clean-checkout build and run documented; starting commit and changes recorded | README; clean checkout and starting revision above |

### Not verified

- Windows on this revision, and macOS at all.
- The declared Rust 1.85 minimum; only 1.100.1 was used.
- Cloning from GitHub, and a machine without these prerequisites already set up.
- Compiling Tree-sitter grammars; there are no such dependencies yet.
- Terminal and Herdr behavior; the binary has no interactive interface.
- How GitHub renders the pull request template. Its mockup link points at `main`, which did not yet have docs/mockups/ in the local `origin/main`.
