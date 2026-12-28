# DL-09 repository identity and fixed baseline evidence

Issue: [#9](https://github.com/mrspacerobot/domain-lens/issues/9). Updated: 2026-12-28. Criteria are as `gh issue view 9` read on that date.

Starting revision: `ab325fd`, clean tree, branch `issue-9-review-baseline`. Tested revision: `8a508c5`. This document was added afterwards and contains no code.

## Acceptance evidence

| Criterion | Evidence |
|---|---|
| Argument arrays, explicit cwd, validated revisions, predictable output, external diff and textconv disabled | `src/git/command.rs`: one runner, fixed locale and options, inherited repository variables removed; comparisons only through `Git::run_diff`. `tests/git_command.rs`: `comparisons_run_no_configured_helper` configures `diff.external`, a textconv driver and `core.fsmonitor` and shows none starts (it failed when `--no-ext-diff` was temporarily replaced by `--ext-diff`); `comparison_commands_cannot_skip_the_builder`. `tests/git_context.rs`: option-like, blank, non-commit and ambiguous targets are rejected, the last also with `core.warnAmbiguousRefs=false`. `tests/cli.rs`: `inherited_git_variables_do_not_redirect_the_review` |
| Canonical common Git directory, worktree root, branch or detached `HEAD`, target, merge base | `src/git/context.rs`; `tests/git_context.rs`: subdirectory and symlinked paths, spaces and non-ASCII names, two worktrees, a branch containing `/`, detached `HEAD`, non-UTF-8 worktree path and branch name |
| Selection persisted only for its branch and worktree; target and base shown | `src/review/`; `tests/review_open.rs`: `worktrees_and_branches_keep_separate_selections`, `detached_head_needs_a_target_every_time_and_stores_nothing`, private atomic file, unreadable and mismatched files kept; `tests/cli.rs`: `the_review_is_shown_and_reopened_without_a_target` |
| Base fixed until explicit reset | `advancing_head_or_the_target_keeps_the_base`, `a_merged_target_offers_a_new_base_that_only_a_reset_adopts`, `a_deleted_target_keeps_the_stored_base_unchecked`, `a_base_outside_head_requires_a_reset`, `a_missing_base_requires_a_reset` |
| Clear outcomes: missing Git, invalid target, unrelated history, detached `HEAD` | Also bare repository, inside `.git`, not a repository, unborn `HEAD`, several merge bases and non-UTF-8 names: `tests/git_context.rs`, `tests/cli.rs` (`missing_git_is_reported` runs the binary with an empty `PATH`) |

Every Git test uses a disposable repository under the system temp directory with `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_CONFIG_NOSYSTEM=1` and a fixture identity. CLI tests set `HOME` and `XDG_STATE_HOME` to temporary directories.

## Commands and results

Linux (CachyOS, kernel 7.4.0-6), `rustc` and `cargo` 1.100.1, Git 2.98.0.

Each of the five commits `f3ae8b9`, `610af81`, `2e63f5a`, `db9f640` and `8a508c5` was exported with `git archive` and checked on its own, with its own target directory:

| Command | Result |
|---|---|
| `cargo fmt --check` | Passed on each |
| `cargo check --locked` | Passed on each |
| `cargo test --locked` | Passed on each: 75, 85, 100, 112 and 113 tests |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed on each |
| `cargo run --locked -- --help` | Passed on each |
| `git diff --check ab325fd HEAD` | Passed |

The built binary was also run by hand on a disposable repository: first choice of a target, a changed merge base after merging the target, `--reset-base`, `--target=--all`, a branch without a selection, and detached `HEAD` with and without `--target`. The output matched the behaviour above, and the selection file had mode `0600`.

## Decisions

- Minimum Git 2.31, for `rev-parse --path-format`. Options were checked against the Git 2.98 manual pages.
- Besides the required settings, the runner sets `core.fsmonitor=false` (a repository can name a program there), `core.warnAmbiguousRefs=true`, `GIT_NO_LAZY_FETCH=1` and `GIT_LITERAL_PATHSPECS=1`. Comparisons add `--no-relative` and `--ignore-submodules=none`, so configuration cannot hide changes.
- A target naming several refs is rejected, not resolved to Git's first choice.
- Targets are compared as written: `main` and `refs/heads/main` are different choices, so switching spelling resolves the base again and says so.
- If the stored target no longer yields a single merge base, the stored base stays in use and the output says it could not be checked.
- A malformed, unsupported or mismatched selection file blocks the branch, including `--reset-base`, until the developer moves or deletes it.
- A moved repository or worktree has a new selection key, so it asks for a target again.
- `sha2` 0.11.0 is the only new direct dependency (`Cargo.lock` gains its dependency tree). Tests use a small temporary-directory helper instead of a crate.
- Without arguments the CLI prints help, so reopening a stored review is `domain-lens .`.

## Not checked or not handled

- Windows and macOS: not built or run. The tests use Unix APIs, and file permissions are only set on Unix.
- Rust 1.85 and Git older than 2.98: not run.
- Shallow clones, partial clones, submodules, `safe.directory` refusals and repositories with SHA-256 objects: no test.
- Power loss during a write, and two processes writing one selection at once: not tested. There is no lock.
- A state directory inside the reviewed worktree (for example when the home directory is the repository) is not detected.
- `run_diff` does not disable `filter.<name>.clean` programs, which Git runs when it compares worktree files. DL-09 compares no worktree content; DL-10 has to decide this.
- `/code-review` has not been run on this branch.
