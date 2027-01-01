# DL-09 repository identity and fixed baseline evidence

Issue: [#9](https://github.com/mrspacerobot/domain-lens/issues/9). Updated: 2026-12-28. Criteria are as `gh issue view 9` read on that date.

Starting revision: `ab325fd`, clean tree, branch `issue-9-review-baseline`. The reviewed contracts were merged in at `bfe78d1`, and the review fixes below follow it. Tested revision: `c2011c4`. This document was updated afterwards and contains no code.

## Acceptance evidence

| Criterion | Evidence |
|---|---|
| Argument arrays, explicit cwd, validated revisions, predictable output, external diff and textconv disabled | `src/git/command.rs`: one runner, fixed locale and options, inherited repository variables removed; comparisons only through `Git::run_diff`. `tests/git_command.rs`: `comparisons_run_no_configured_helper` configures `diff.external`, a textconv driver and `core.fsmonitor` and shows none starts (it failed when `--no-ext-diff` was temporarily replaced by `--ext-diff`); `comparison_commands_cannot_skip_the_builder`. `tests/git_context.rs`: option-like, blank, non-commit and ambiguous targets are rejected, the last also with `core.warnAmbiguousRefs=false`. `tests/cli.rs`: `inherited_git_variables_do_not_redirect_the_review` |
| Canonical common Git directory, worktree root, branch or detached `HEAD`, target, merge base | `src/git/context.rs`; `tests/git_context.rs`: subdirectory and symlinked paths, spaces and non-ASCII names, two worktrees, a branch containing `/`, detached `HEAD`, non-UTF-8 worktree path and branch name |
| Selection persisted only for its branch and worktree; target and base shown | `src/review/`; `tests/review_open.rs`: `worktrees_and_branches_keep_separate_selections`, `detached_head_needs_a_target_every_time_and_stores_nothing`, private atomic file, unreadable and mismatched files kept; `tests/cli.rs`: `the_review_is_shown_and_reopened_without_a_target` |
| Base fixed until explicit reset | `advancing_head_or_the_target_keeps_the_base`, `a_merged_target_offers_a_new_base_that_only_a_reset_adopts`, `a_deleted_target_keeps_the_stored_base_unchecked`, `a_base_outside_head_requires_a_reset`, `a_missing_base_requires_a_reset` |
| Clear outcomes: missing Git, invalid target, unrelated history, detached `HEAD` | Also bare repository, inside `.git`, not a repository, unborn `HEAD`, several merge bases and non-UTF-8 names: `tests/git_context.rs`, `tests/cli.rs` (`missing_git_is_reported` runs the binary with an empty `PATH`) |

Every Git test uses a disposable repository under the system temp directory with `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_CONFIG_NOSYSTEM=1` and a fixture identity. CLI tests set `HOME` and `XDG_STATE_HOME` to temporary directories.

## Review fixes

`/code-review` was run on this branch, and it was also run by hand. The results were nine findings, all fixed. Each test below failed on the code before its fix, except where noted.

| Finding | Fix | Evidence |
|---|---|---|
| Fixtures kept inherited `GIT_DIR` and related variables, so under a Git hook they would write to the developer's repository | `8b328ce`: fixtures and CLI tests remove the runner's own `REMOVED_VARIABLES` | `tests/fixture_isolation.rs` sets the variables on a child test process only, pointing at a second disposable repository, which stays unchanged |
| The branch and `HEAD` were read separately, so a switch in between could mix them | `34690c9`: a named branch is resolved through its full ref; the reading is repeated if `HEAD` or `reftable/tables.list` was replaced meanwhile | `tests/git_context_race.rs`: a `git` stand-in switches right after a chosen command, for a named branch, for detached `HEAD` in both ref formats, and away and back again. A `HEAD` that always moves is reported |
| A leftover temporary file made every later save fail | `e0c357e`: up to 100 names are tried; existing files are never removed | Unit test in `src/review/selection.rs` |
| A failing merge-base check blocked a usable stored baseline | `8b06831`: reported as unchecked; failing to start Git is still fatal | `a_failing_merge_base_check_keeps_the_stored_base_unchecked`. `git_that_cannot_be_started_is_still_fatal` guards the other half and also passed before |
| A failed directory sync was reported as a failed save | `213ae71`: the sync is best effort | `a_directory_that_cannot_be_synced_does_not_fail_the_save` |
| Git older than `GIT_NO_LAZY_FETCH` could fetch in a partial clone | `7cebee3`: `GIT_ALLOW_PROTOCOL` set to empty | `tests/git_no_fetch.rs`, see below |
| Damage read as an unborn branch or a lost baseline | `7dc7a52`: unborn only when there is no such ref; `cat-file -e` separates absent objects | `tests/git_broken.rs`: ref to a missing object, garbage ref, unreadable ref, unreadable and corrupt commit |
| Bidirectional and invisible characters reached the terminal | `4d9a877`: escaped in fields and error messages | `invisible_and_reordering_characters_are_escaped`, `errors_escape_them_too`; non-ASCII names still print as they are |
| `--target ^main` ended in an internal-looking error | `3a5d636`: rejected as an invalid target | `a_target_that_excludes_commits_is_rejected_as_such` |

**Transport block.** `git(1)` says a set `GIT_ALLOW_PROTOCOL` behaves as `protocol.allow=never` with the listed protocols allowed, overriding existing configuration. It does not spell out the empty value, so that was tested: in a `--filter=blob:none` clone of a local repository over `file://`, with `GIT_NO_LAZY_FETCH=0` and `protocol.allow` and `protocol.file.allow` set to `always` in the clone, reading the missing blob fails with `transport 'file' not allowed`, the blob stays missing and no file is added to the object store. With the variable unset, the same clone fetches it. Only `file://` and Git 2.98 were run, not an actual older Git.

## Commands and results

Linux (CachyOS, kernel 7.4.0-6), `rustc` and `cargo` 1.100.1, Git 2.98.0.

Each commit was exported with `git archive` and checked on its own, with its own target directory. Before the merge: `f3ae8b9`, `610af81`, `2e63f5a`, `db9f640` and `8a508c5` (75, 85, 100, 112 and 113 tests). After it: `8b328ce`, `34690c9`, `e0c357e`, `8b06831`, `213ae71`, `7cebee3`, `7dc7a52`, `4d9a877`, `3a5d636` and `c2011c4` (128, 132, 133, 135, 136, 138, 140, 142, 143 and 143 tests).

| Command | Result on each commit |
|---|---|
| `cargo fmt --check` | Exit 0 |
| `cargo check --locked` | Exit 0 |
| `cargo test --locked` | Exit 0; the one ignored test is the child that `fixture_isolation` starts itself |
| `cargo clippy --locked --all-targets -- -D warnings` | Exit 0 |
| `cargo run --locked -- --help` | Exit 0 |
| `git diff --check bfe78d1 c2011c4` | Exit 0 |

The whole suite also passed with `GIT_DIR`, `GIT_WORK_TREE` and `GIT_INDEX_FILE` pointing at a disposable repository, whose files under `.git` were unchanged afterwards.

Before the merge, the built binary was also run by hand on a disposable repository: first choice of a target, a changed merge base after merging the target, `--reset-base`, `--target=--all`, a branch without a selection, and detached `HEAD` with and without `--target`. The output matched the behaviour above, and the selection file had mode `0600`.

## Decisions

- Minimum Git 2.31, for `rev-parse --path-format`. Options were checked against the Git 2.98 manual pages.
- Besides the required settings, the runner sets `core.fsmonitor=false` (a repository can name a program there), `core.warnAmbiguousRefs=true`, `GIT_NO_LAZY_FETCH=1`, an empty `GIT_ALLOW_PROTOCOL` and `GIT_LITERAL_PATHSPECS=1`. Comparisons add `--no-relative` and `--ignore-submodules=none`, so configuration cannot hide changes.
- A target naming several refs is rejected, not resolved to Git's first choice.
- Targets are compared as written: `main` and `refs/heads/main` are different choices, so switching spelling resolves the base again and says so.
- If the stored target no longer yields a single merge base, the stored base stays in use and the output says it could not be checked.
- A malformed, unsupported or mismatched selection file blocks the branch, including `--reset-base`, until the developer moves or deletes it.
- A moved repository or worktree has a new selection key, so it asks for a target again.
- `sha2` 0.11.0 is the only new direct dependency (`Cargo.lock` gains its dependency tree). Tests use a small temporary-directory helper instead of a crate.
- Without arguments the CLI prints help, so reopening a stored review is `domain-lens .`.

## Not checked or not handled

- Windows and macOS: not built or run. The tests use Unix APIs, and file permissions are only set on Unix.
- Rust 1.85 and Git older than 2.98: not run. The tests themselves need Git 2.45 or newer, for a `reftable` repository.
- A pack, index or object directory without read permission can look to Git like an absent object, so a stored baseline in one is reported as gone.
- A switch is noticed by the replaced file's inode and timestamps. Two switches within one timestamp tick that also reuse the inode would be missed for a detached `HEAD`.
- Escaping also shows zero width joiners, so some emoji sequences and scripts that use them print escaped. A newline inside a path still wraps an error message onto an indented line.
- Shallow clones, submodules, `safe.directory` refusals and repositories with SHA-256 objects: no test.
- Power loss during a write, and two processes writing one selection at once: not tested. There is no lock.
- A state directory inside the reviewed worktree (for example when the home directory is the repository) is not detected.
- `run_diff` does not disable `filter.<name>.clean` programs, which Git runs when it compares worktree files. DL-09 compares no worktree content; DL-10 has to decide this.
