# DL-10 complete change inventory evidence

Issue: [#10](https://github.com/mrspacerobot/domain-lens/issues/10). Updated: 2026-12-28. Criteria are as `gh issue view 10` read on that date.

Starting revision: `ab3bf1b` (the finished DL-09 branch), clean tree, branch `issue-10-change-inventory`. Tested revision: `5bf15e9`. This document was added afterwards and contains no code.

## Acceptance evidence

The expected manifest in `tests/support/matrix.rs` was written and committed (`4ff9505`) before the implementation. It is a hand-written list of 60 changed paths with their base, `HEAD`, index and working tree versions and their labels, built from what the fixture does, not from any Git comparison. `tests/inventory.rs` compares the whole inventory with it, so a missing path and an extra one both fail. The fixture also holds paths that must not appear: unchanged files, an ignored file, an unchanged file marked assume-unchanged and an absent one marked skip-worktree.

While the implementation was built, the manifest was corrected in these places, each because the manifest was wrong about the fixture or about what a label means:

- a conflicted file is neither staged nor unstaged;
- a file both sides added is also committed, since `HEAD` has it;
- `old-reused.txt` is renamed away in a commit and written again, so it is untracked, not tracked and edited;
- an untracked or intent-to-add file is not also unstaged.

| Criterion | Evidence |
|---|---|
| Union of all comparison and status sources | `every_change_in_the_matrix_is_listed_and_nothing_else`: committed, staged, unstaged, combined, untracked, deleted, renamed, conflicted and undone changes. The base and `HEAD` trees and the index are listed in full and compared by object ID; the working tree is compared through `diff-files`, the untracked listing and, for flagged files, directly. No three-dot comparison |
| Renames, deletions, binaries, conflicts, staged and working tree discrepancies labelled | The same test. Also `both_names_of_a_rename_are_findable`, `a_move_added_with_intent_is_a_rename`, `tests/cli.rs`: `a_renamed_file_shows_both_names` |
| Changes undone in the working tree stay, with an explanation | Manifest rows marked `no-net` (`cancel-staged.txt`, `cancel-commit-worktree.txt`, `cancel-commit-index.txt`, `added-then-removed.txt`, `recreated.txt`, `uncached.txt`, `mode-staged-undone.sh`); `tests/cli.rs`: `each_change_has_a_line_with_its_labels_and_explanation` shows both wordings |
| NUL-delimited records, spaces, Unicode, newlines, case, non-UTF-8 | Unit tests in `records.rs` (none, one and many records; cut off and malformed input). Manifest rows with spaces, tabs, newlines, quotes, backslashes, leading `-` and `:`, Unicode, `Case.txt` beside `case.txt`, and a name that is not UTF-8 |

The matrix is also compared with `diff.renames=false`, `diff.renameLimit=1`, `diff.ignoreSubmodules=all`, `diff.relative=true`, `diff.autoRefreshIndex=false`, `status.showUntrackedFiles=no` and `core.quotePath=false` set, with the same result.

`tests/inventory_edges.rs` covers: no changes; unreadable files and directories; a file that vanishes during listing; clean filters, both working and failing; `core.autocrlf`; CRLF content stored as such; `core.fileMode=false`; content over the limit; a missing blob; rename detection that fails; a directory replaced by a symlink; a sparse checkout with a sparse index; submodules never checked out and with untracked files; a nested repository without a commit; a SHA-256 repository; and that listing leaves the index byte for byte unchanged.

## Commands and results

Linux (CachyOS, kernel 7.4.0-6), `rustc` and `cargo` 1.100.1, Git 2.98.0, run as an ordinary user.

Each commit was exported with `git archive` and checked on its own, with its own target directory: `4ff9505`, `14d8654`, `9227203`, `3814d62`, `4460b98` and `5bf15e9` (146, 148, 176, 180, 182 and 183 tests).

| Command | Result on each commit |
|---|---|
| `cargo fmt --check` | Exit 0 |
| `cargo check --locked` | Exit 0 |
| `cargo test --locked` | Exit 0; the one ignored test is the child that `fixture_isolation` starts itself |
| `cargo clippy --locked --all-targets -- -D warnings` | Exit 0 |
| `cargo run --locked -- --help` | Exit 0 |
| `git diff --check ab3bf1b 5bf15e9` | Exit 0 |

The built binary was also run by hand at `3814d62` on a disposable repository with committed, staged, undone, renamed, deleted, conflicted, untracked, non-UTF-8 and mode changes. The nine listed files and their labels matched what had been done, and `.git/index` had the same SHA-256 before and after.

## Decisions

- **Membership** comes from Git's object IDs and modes. A path is listed when any two of the four representations differ, when it is conflicted, or when one of them cannot be read.
- **Clean filters run**, so that Git LFS and line ending setups do not show every file as changed. The commands come from the user's or repository's local configuration, which a clone does not bring along. A filter that fails, required or not, makes the file unreadable with Git's message. External diff and textconv helpers stay off.
- **`content_id`** of a working file is the ID of what Git would store. `docs/contracts/README.md` and the doc comment on `ContentId` were corrected.
- **CRLF:** `hash-object` does not look at the index, so it would convert endings that `git add` keeps. A working file whose raw bytes match a stored version of that path gets that ID. Consequence: a pending renormalization (a new `text` attribute on an unchanged file) is not listed, though `git status` may show it.
- **Renames:** `-M50% -l7000`, no copy detection. Pairs come from comparing the base with `HEAD`, the index and the working tree. A pair is dropped while something exists at the old path, so a file renamed away and written again is one changed file and one added file. A failed or skipped detection is reported as a warning; both paths are listed either way.
- **A rename of a file that is new on the branch** is not labelled: compared with the base it is an addition, and the old name is listed as committed and staged with no net change.
- **A plain `mv`** without `git add` is a deletion and an untracked file.
- **Intent-to-add** entries read as untracked: the index holds nothing of them.
- **Working tree reads** use `diff-files`, not `diff`: the porcelain command rewrites the index to refresh timestamps even with optional locks off.
- **Submodules** are always inspected, since Git's own check follows the submodule's `status.showUntrackedFiles`. A changed one has the ID `<commit>-dirty`, so two different dirty states share an ID. An untracked nested repository is listed as a submodule.
- **Large content:** over 8 MiB is not examined. The contract's content kind is `binary`, and the output says `over 8 MiB, content not checked` instead. At most 8 MiB of a working file is read for this; Git streams what it hashes. Stored blobs are read in batches of about 32 MiB.
- **Labels** are derived from `FileState` and are not stored. Only the over-limit mark is kept beside it.

## Not checked or not handled

- Windows and macOS: not built or run. Rust 1.85 and Git older than 2.98: not run.
- Timing and memory on a large repository: not measured. Both trees and the index are listed in full. When `diff-files` cannot answer (a failing required filter or an unreachable file), every tracked file is read.
- Files changing while the inventory runs can give a mixture of states. Only a vanishing file is tested; consistent snapshots are DL-15.
- Git LFS itself and `filter.<name>.process` filters: not run. The filter tests use a `clean` command.
- A real partial clone: not run; a missing blob was simulated. Git's network access stays blocked.
- The rename limit warning: Git's message was checked by hand with `-l1`, but no test exceeds 7000.
- Git decides from timestamps and sizes which tracked files to read, so `core.checkStat`, `core.trustctime` or a restored timestamp can hide an edit, as in `git status`.
- With `core.ignoreCase=true` set on a case-sensitive filesystem, Git does not list an untracked file that differs from a tracked one only in case.
- `core.symlinks=false`: handled, not tested.
- A filter that is not required and fails for a file whose timestamps are unchanged is not noticed, since that file is not read again.
