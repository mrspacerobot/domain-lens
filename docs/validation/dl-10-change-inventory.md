# DL-10 complete change inventory evidence

Issue: [#10](https://github.com/mrspacerobot/domain-lens/issues/10). Updated: 2026-12-28. Criteria are as `gh issue view 10` read on that date.

Starting revision: `ab3bf1b` (the finished DL-09 branch), clean tree, branch `issue-10-change-inventory`. Tested revision: `8a93869` (225 tests). This document was updated afterwards and contains no code.

## Acceptance evidence

The expected manifest in `tests/support/matrix.rs` was written and committed (`4ff9505`) before the implementation. It is a hand-written list of 60 changed paths with their base, `HEAD`, index and working tree versions and their labels, built from what the fixture does, not from any Git comparison. `tests/inventory.rs` compares the whole inventory with it, so a missing path and an extra one both fail. The fixture also holds paths that must not appear: unchanged files, an ignored file, an unchanged file marked assume-unchanged and an absent one marked skip-worktree.

While the implementation was built, the manifest was corrected in these places, each because the manifest was wrong about the fixture or about what a label means:

- a conflicted file is neither staged nor unstaged;
- a file both sides added is also committed, since `HEAD` has it;
- `old-reused.txt` is renamed away in a commit and written again. First it was listed as one modified, untracked file; since the third review it is a new untracked file, and `reused-target.txt` is the renamed one, as `git status` reads the two steps;
- an untracked or intent-to-add file is not also unstaged.

| Criterion | Evidence |
|---|---|
| Union of all comparison and status sources | `every_change_in_the_matrix_is_listed_and_nothing_else`: committed, staged, unstaged, combined, untracked, deleted, renamed, conflicted and undone changes. The base and `HEAD` trees and the index are listed in full and compared by object ID; the working tree is compared through `diff-files`, the untracked listing and, for flagged files and submodules, directly. No three-dot comparison |
| Renames, deletions, binaries, conflicts, staged and working tree discrepancies labelled | The same test. Also `both_names_of_a_rename_are_findable`, `a_move_added_with_intent_is_a_rename`, `tests/cli.rs`: `a_renamed_file_shows_both_names` |
| Changes undone in the working tree stay, with an explanation | Manifest rows marked `no-net` (`cancel-staged.txt`, `cancel-commit-worktree.txt`, `cancel-commit-index.txt`, `added-then-removed.txt`, `recreated.txt`, `uncached.txt`, `mode-staged-undone.sh`); `tests/cli.rs`: `each_change_has_a_line_with_its_labels_and_explanation` shows both wordings |
| NUL-delimited records, spaces, Unicode, newlines, case, non-UTF-8 | Unit tests in `records.rs` (none, one and many records; cut off and malformed input). Manifest rows with spaces, tabs, newlines, quotes, backslashes, leading `-` and `:`, Unicode, `Case.txt` beside `case.txt`, and a name that is not UTF-8 |

The matrix is also compared with `diff.renames=false`, `diff.renameLimit=1`, `diff.ignoreSubmodules=all`, `diff.relative=true`, `diff.autoRefreshIndex=false`, `status.showUntrackedFiles=no` and `core.quotePath=false` set, with the same result.

`tests/inventory_edges.rs` covers: no changes; unreadable files and directories; a file that vanishes during listing; clean filters, both working and failing; `core.autocrlf`; CRLF content stored as such; `core.fileMode=false`; content over the limit; a missing blob; rename detection that fails; a directory replaced by a symlink; a sparse checkout with a sparse index; submodules never checked out and with untracked files; a nested repository without a commit; a SHA-256 repository; and that listing leaves the index byte for byte unchanged.

## Review fixes

A review of `7413afd` found eleven problems. All are fixed. Each test below is in `tests/inventory_review.rs` unless another file is named, and failed on the code before its fix, except those marked as guards, which passed before as well, and two added with their fix.

Three of them had one cause: `git hash-object` does not convert like `git add`, because it does not read the index. It was replaced, together with the workaround that matched raw bytes against stored versions. Working files are now added with `update-index --add --info-only` to a temporary index in a private directory outside the repository, and their IDs and modes are read back from it. The index is not copied but built with `--index-info`, holding only the entries of the paths being identified and of every `.gitattributes`. A copy would carry assume-unchanged and skip-worktree flags, a split or sparse layout, and stat data whose racy-timestamp check depends on the file's own modification time.

| # | Finding | Fix | Evidence |
|---|---|---|---|
| 1 | An untracked directory with its own `.git` was asked for its status, which runs filters from its configuration, without Git's ownership check (`f3e879b`) | Only `HEAD` is read unless the index registers a submodule there. Git finds the repository itself. Worktree comparisons use `--ignore-submodules=all`, so Git does not enter submodules on its own | `an_unregistered_nested_repository_runs_none_of_its_programs` (a planted filter leaves no trace), `a_submodule_owned_by_someone_else_is_not_entered`, `a_directory_with_a_broken_git_directory_is_not_read_as_the_outer_one` (added with the fix) |
| 2 | An untouched CRLF file under `autocrlf` read as unstaged, not committed (`723665a`) | The temporary index | `an_untouched_crlf_file_is_not_reported_as_unstaged` |
| 3 | A staged copy took over an earlier rename (`3e56da2`) | Superseded by the third review | `a_staged_copy_does_not_take_over_an_earlier_rename`; `a_second_rename_is_followed` (guard) |
| 4 | An unreadable index entry was reported as `HEAD` differing from the base (`4142e41`) | Unknown, with its own line in the output | `an_unreadable_index_entry_says_nothing_about_head`, `a_change_only_in_head_is_still_reported_as_such` (guard), `tests/cli.rs`: `a_comparison_that_cannot_be_made_is_reported_as_unknown` (added with the fix) |
| 5 | A conflicted submodule never checked out showed as deleted (`f3e879b`) | A registered submodule includes the sides of a conflict | `a_conflicted_submodule_that_was_never_checked_out_is_not_deleted` |
| 6 | A submodule that cannot be entered disappeared (`f3e879b`) | Only a missing `.git` makes an ordinary directory | `a_submodule_that_cannot_be_entered_stays_listed` |
| 7 | A process filter or `working-tree-encoding` could fail with status 0 (`723665a`) | Every `clean` and `process` filter is made required for these calls, and an `error:` or `fatal:` line counts as failure | `a_process_filter_that_cannot_start_makes_the_file_unreadable`, `a_process_filter_that_refuses_a_file_makes_it_unreadable` (silent unless required), `a_failing_encoding_makes_the_file_unreadable` |
| 8 | Filters were skipped when `.gitattributes` was only in the index (`723665a`) | The temporary index | `attributes_missing_on_disk_are_read_from_the_index` |
| 9 | One damaged object failed the whole inventory (`4142e41`) | A failed batch is read one object at a time | `a_damaged_object_only_makes_its_own_file_unreadable` |
| 10 | Piping the output into `head` panicked (`b7de755`) | A closed pipe ends quietly; other write errors are reported | `tests/cli.rs`: `a_closed_pipe_ends_the_command_quietly`, `output_that_cannot_be_written_is_reported` |
| 11 | Unexamined content was recorded as `binary` or `text` (`bff7c26`) | New content kind `not_examined`; the over-limit label is derived from the state | `unexamined_content_is_not_claimed_to_be_text_or_binary`, `tests/review_contract.rs`: `content_that_was_not_examined_is_representable` |

`listing_leaves_the_index_and_objects_alone` (guard) compares every file under `.git`, with a split index, an assume-unchanged file and a name containing a newline.

## Second review

A review of `7413afd...f6d2bf2` found seven more problems. All are fixed. Each was reproduced by a test that failed before its fix.

| # | Finding | Fix | Evidence |
|---|---|---|---|
| 1 | With `core.ignoreStat=true` every seeded entry was assume-unchanged, so an edited file was not read and left the inventory (`da8dfe3`) | The setting is forced off for the throwaway index | `tests/inventory_staging.rs`: `an_edit_is_listed_with_ignore_stat` and the comparison below |
| 2 | A file moved onto an earlier new name (`git mv b c`, `git mv x b`) was shown as content of the file renamed first (`4edd730`) | Superseded by the third review | See below |
| 3 | A filter turned off with an empty command was made required, and its files read as unreadable (`da8dfe3`) | Only filters that would run a command are made required: `process` if set, else `clean`, last value of each | `a_filter_turned_off_makes_nothing_unreadable`, four filter cases in the comparison |
| 4 | A submodule removed with `git rm --cached` and edited inside read as matching the base (`80059ed`) | It is recorded as unreadable: local changes were not checked. `git status` is still only run in submodules the index registers | `a_submodule_removed_from_the_index_is_not_claimed_to_match` |
| 5 | A conflicted executable or symlink lost its mode under `core.fileMode=false` or `core.symlinks=false` (`da8dfe3`) | A conflict is seeded as one entry with the mode `git add` would take (ours, else the ancestor's, else theirs) and, for line endings, the content of ours only, else empty | `a_conflicted_executable_keeps_its_mode`, five conflict cases in the comparison |
| 6 | A relative `TMPDIR` gave no inventory from a subdirectory (`092af05`) | The path is made absolute. A temporary directory inside the worktree is refused with a message | `a_relative_temp_dir_works_from_a_subdirectory`, `a_temp_dir_inside_the_worktree_is_refused` |
| 7 | A nested repository without a commit that holds a file named `HEAD` got the commit ID `HEAD` (`7001873`) | Only an object ID is accepted | `a_repository_without_a_commit_has_no_made_up_id` |

The other `rev-parse` calls, all in DL-09's `src/git/context.rs`, use `--verify` or take only options, and have no such problem.

### Settings that concern the throwaway index

`--add` leaves out a file only when Git believes the entry is current: the assume-unchanged bit (`core.ignoreStat`) or the file system monitor's bit (`core.fsmonitor`). Both are now forced off. A seeded entry has no timestamps or size, so no timestamp setting can make it look current. Read in `git help config` for Git 2.98.0:

| Setting | How it ends up |
|---|---|
| `core.ignoreStat` | Forced to `false` |
| `core.fsmonitor` | Forced to `false` by the runner for every command |
| `core.splitIndex`, `index.sparse`, `core.hooksPath` | Forced off, so that nothing is written into the repository |
| `core.trustctime`, `core.checkStat`, `core.preloadIndex` | No effect on seeded entries. On the real index they decide which files `diff-files` reports, as for `git status` |
| `core.untrackedCache`, `feature.manyFiles`, `index.version`, `index.skipHash`, `index.threads`, `index.recordEndOfIndexEntries`, `index.recordOffsetTable` | Format and speed of the index only |
| `core.autocrlf`, `core.eol`, `core.attributesFile`, `filter.*`, `core.bigFileThreshold` | Followed, as `git add` follows them |
| `core.fileMode`, `core.symlinks` | Followed; the seeded mode is what Git keeps |
| `core.safecrlf` | Not enforced: Git applies it only when writing objects, so a file `git add` would refuse is listed with the converted ID |
| `core.checkRoundtripEncoding` | A failing round trip prints `error:` and the file is unreadable, as `git add` refuses it |
| `core.sharedRepository` | Only the throwaway index's own permissions, inside a private directory |
| `core.ignoreCase`, `core.protectHFS`, `core.protectNTFS`, `core.precomposeUnicode` | Apply to names, not to whether a file is read. Not tested |
| `core.sparseCheckout`, `sparse.expectFilesOutsideOfPatterns` | No effect: no seeded entry is skip-worktree |
| `feature.experimental` | Nothing about the index |

`git config core.splitIndex true` with `index.skipHash=true` (or `feature.manyFiles`) leaves Git 2.98.0 itself unable to read the index back. The throwaway index is not affected, since split index is off for it.

### Comparison with `git add`

`working_files_are_recorded_as_git_add_would` builds 19 repositories (line endings, `eol` and `ident`, encodings, filters on, off and disabled, modes, symlinks, conflicts, intent-to-add, assume-unchanged, skip-worktree, `core.ignoreStat` and the settings above) and compares every path's ID and mode with what `git add` records on a copy, after clearing the flags that would make `git add` skip a file. It runs in well under a second. A file `git add` refuses must be unreadable. `core.safecrlf=true` is left out for the reason above.

It contradicted one suggestion from the review. For a conflict without our side, `git add` takes the mode from the ancestor before theirs, and checks line endings against our side only.

### Randomized histories

`tests/inventory_random.rs` runs 250 histories of 14 operations on four files with a fixed seed: writes, deletions, staging, commits, `git mv`, plain moves, restores from the index and the base, unstaging, `rm --cached` and stale timestamps. A model of four maps, updated by each operation and never by comparing, gives the versions every representation must show. Each differing path's versions must appear exactly once and nothing else, and an entry is "no net change" exactly when its working file equals its base.

It found no fault in the inventory. Two failures in longer runs were the test's own: it reset timestamps to one fixed value, and an edit of the same size with the same timestamp is invisible to Git. To see that it can fail, faults were planted one at a time: membership ignoring differences, untracked files dropped, the index trusted for modified files and a wrong net change. It has no conflicts, submodules, modes, symlinks, intent-to-add or settings, and it does not check which versions belong together.

## Third review: following files step by step

A review of `f6d2bf2...a51d5ac` found three more defects in how versions were grouped, and one in the temporary directory. The grouping compared each representation with the base on its own and reconciled the three answers by guessing. It was replaced rather than patched (`8a93869`).

Each file is now followed from the base to `HEAD`, to the index, to the working tree, with Git's renames for that one step (`diff-tree`, `diff-index --cached HEAD`, `diff-files`; `-M50% -l7000`):

1. A path on both sides of a step is the same file, whatever it holds.
2. Otherwise Git's rename for the step takes the file to its new name.
3. A file that has gone keeps its last name, and is the same file if that name comes back without being the target of a rename. If it does not, but the file's base path does and no other file has it, it is the same file again.
4. Anything else is a new file.

Every path of a representation so belongs to exactly one file, in n log n time.

What follows from this:

- With `a -> b` committed, then `b -> c` and `x -> b` staged, `b` is the same file with new content, `c` is new and `x` is deleted, as `git status` shows it.
- A new file at the old path of a renamed one is its own entry. So two entries can share a path, one as its base path and one as its current path, and two can be listed under one path when a deleted file's name is taken by a rename. `docs/contracts/README.md` says so; nothing looks an entry up by one path.
- `git mv a c` followed by `mv c a` is one entry. It is listed as `a -> c` although the working file is at `a` again, since `rename()` reports a rename the index has.
- A file committed as new and then renamed is one entry, listed as added under the new name, not labelled as renamed.
- Content that only matches across two steps is not paired: a file removed in a commit and added to the index under another name is a deletion and an addition, where comparing the index with the base would call it a rename.

| Test | What it checks |
|---|---|
| `tests/inventory_sequences.rs` | Every distinct state within 3 operations (`git mv`, `mv`, `cp`, `rm`, edit, recreate, `add`, `add -N`, commit) of two files on three names, unlike and alike: 914 states, about 1 second on 16 cores. Every version of every changed path is in exactly one entry, rules 1 and 2 hold against `git diff` for each step, and an entry changes path only by such a rename or by going back to its base path. Run once by hand at depth 5 (14,274 states) and on four names at depth 4 (16,946) |
| Unit tests in `draft.rs` | Rules 3 and 4, and 100,000 renames, which a comparison of every pair would not finish. The enumeration does not catch the removal of rule 3 or of its base path clause; these tests are what covers them |
| `tests/inventory_review.rs` | The review's two examples, the staged copy and the second rename |
| `a_renamed_directory_of_thousands_of_files_is_paired_file_by_file` | 3,000 renames through the whole inventory |

By hand, with a release build, a renamed directory of 10,000 files took 0.15 s and 40,000 took 0.54 s.

An empty `TMPDIR` failed the inventory; it now counts as unset (`an_empty_temp_dir_setting_counts_as_unset`).

## Handoff review of the step-by-step rename design

Reviewed `a51d5ac..5afd3b3`, including `8a93869`, then ran the full checks on the updated worktree based on `5afd3b3`. Debian Linux, Rust 1.101.0, Git 2.56.1. `cargo fmt --check`, `cargo check --locked`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo run --locked -- --help` and `git diff --check` passed. `cargo test --locked` passed 228 tests with one fixture subprocess test ignored.

| Finding | Fix and regression evidence |
|---|---|
| A file ignored after it was renamed or removed could reappear at its old path and obscure a real deletion. | Read ordinary working files that Git lists in the index, intent-to-add entries, or non-ignored untracked files. `ignored_replacements_do_not_reappear_at_renamed_or_deleted_paths` covers the rename and deletion. `an_ignored_former_submodule_still_needs_to_be_reported_as_unreadable` preserves the former-submodule report. |
| An optional filter could report an error while Git exited successfully with a rename based on raw bytes. | Report the failed comparison and keep both paths. `an_optional_clean_filter_error_prevents_a_worktree_rename_pairing` covers the reported error, unreadable new path, and retained deletion. |
| An unreadable untracked directory could produce an empty inventory plus an incorrect clean-worktree summary. | An empty inventory with warnings states that the scan was incomplete. The CLI regression checks a verified clean fixture and then hides its only untracked file in an unreadable directory. |

## Commands and results

Linux (CachyOS, kernel 7.4.0-6), `rustc` and `cargo` 1.100.1, Git 2.98.0, run as an ordinary user.

Each commit was exported with `git archive` and checked on its own. Before the review: `4ff9505`, `14d8654`, `9227203`, `3814d62`, `4460b98` and `5bf15e9` (146, 148, 176, 180, 182 and 183 tests). After it: `723665a`, `f3e879b`, `3e56da2`, `4142e41`, `bff7c26`, `b7de755`, `ef1a2b6` and `581b598` (188, 193, 195, 199, 201, 203, 204 and 204 tests). After the second review: `da8dfe3`, `092af05`, `7001873`, `80059ed`, `4edd730` and `0c52d15` (208, 210, 211, 212, 215 and 215 tests).

| Command | Result on each commit |
|---|---|
| `cargo fmt --check` | Exit 0 |
| `cargo check --locked` | Exit 0 |
| `cargo test --locked` | Exit 0; the one ignored test is the child that `fixture_isolation` starts itself |
| `cargo clippy --locked --all-targets -- -D warnings` | Exit 0 |
| `cargo run --locked -- --help` | Exit 0 |
| `git diff --check ab3bf1b 0c52d15` | Exit 0 |

The built binary was also run by hand at `ef1a2b6` on a disposable repository with committed, staged, undone, renamed, copied, deleted and untracked files, a nested repository and a file over the limit. The nine listed files and labels matched what had been done, every file under `.git` was unchanged, piping into `head` exited 0, writing to `/dev/full` exited 1 with a message, and no temporary directory was left.

## Decisions

- **Membership** comes from Git's object IDs and modes. A path is listed when any two of the four representations differ, when it is conflicted, or when one of them cannot be read.
- **Clean filters run**, so that Git LFS and line ending setups do not show every file as changed. A filter that fails, required or not, makes the file unreadable with Git's message. External diff and textconv helpers stay off.
- **Whose configuration runs programs:** the user's, the reviewed repository's and its registered submodules'. This corrects the earlier claim that a filter command cannot arrive with a copy of a repository. A clone does not bring configuration, but a directory copied or unpacked with its `.git` does. A nested repository that is not a registered submodule is therefore never asked anything that runs a filter. The reviewed repository and its submodules are treated as `git status` treats them: whoever opens a copied one runs its filters, and only Git's ownership check stands in the way.
- **`content_id`** of a working file is the ID of what `git add` would store. `docs/contracts/README.md` and the doc comment on `ContentId` say so.
- **CRLF:** a path keeps CRLF only while the index has it, as with `git add`. So a file committed with CRLF and then removed from the index under `autocrlf` reads as modified: adding it again would convert it.
- **Renormalization:** a file Git reads again is shown as `git add` would store it, so a new `text` attribute appears for files with changed timestamps and not for the rest, as in `git status`.
- **Renames:** `-M50% -l7000`, no copy detection, one step at a time, as described under the third review. A failed or skipped detection is reported as a warning; both paths are listed either way.
- **A plain `mv`** without `git add` is a deletion and an untracked file.
- **Intent-to-add** entries read as untracked: the index holds nothing of them.
- **Working tree reads** use `diff-files`, not `diff`: the porcelain command rewrites the index to refresh timestamps even with optional locks off.
- **Submodules** registered in the index are always inspected, since the working tree comparisons leave them out. A changed one has the ID `<commit>-dirty`, so two different dirty states share an ID. An unregistered nested repository is listed with its `HEAD` only, so local changes inside it are not reported.
- **Large content:** over 8 MiB is not examined and has the content kind `not_examined`, as a submodule does. At most 8 MiB of a working file is read for this; Git streams what it identifies. Stored blobs are read in batches of about 32 MiB.
- **Labels** are derived from `FileState` and are not stored.

## Not checked or not handled

- Windows and macOS: not built or run. Rust 1.85 and Git older than 2.98: not run.
- Timing and memory on a large repository: not measured. Both trees and the index are listed in full. When `diff-files` cannot answer (a failing required filter or an unreachable file), every tracked file is read. A temporary index is written on every run with a modified or untracked file, and a failing file is found by splitting the batch, at one `update-index` per step.
- Files changing while the inventory runs can give a mixture of states. Only a vanishing file is tested; consistent snapshots are DL-15.
- Git LFS itself: not run. The filter tests use `clean` commands and a process filter written for the test.
- A real partial clone: not run; a missing blob was simulated. Git's network access stays blocked.
- The rename limit warning: Git's message was checked by hand with `-l1`, but no test exceeds 7000.
- Git decides from timestamps and sizes which tracked files to read, so `core.checkStat`, `core.trustctime` or a restored timestamp can hide an edit, as in `git status`.
- With `core.ignoreCase=true` set on a case-sensitive filesystem, Git does not list an untracked file that differs from a tracked one only in case.
- A filter that is not required and fails for a file whose timestamps are unchanged is not noticed, since that file is not read again.
- A long-running filter process that cannot clean (smudge only) would make files unreadable, since it is made required. Not tested.
- `core.safecrlf=true` is not enforced, as above.
- A filter that prints a line starting `error:` or `fatal:` while succeeding is read as failed.
- Inside a registered submodule, its filters are not made required, and Git enters that submodule's own submodules without the ownership check.
- Filters inherit `GIT_INDEX_FILE` naming the temporary index, which holds only part of the real one.
- `TMPDIR` inside the worktree is refused even where Git ignores that directory.
- A process that is killed leaves its temporary directory behind, readable only by its owner.
