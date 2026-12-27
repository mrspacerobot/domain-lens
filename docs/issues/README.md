# GitHub implementation issues

All 40 issues for the [implementation plan](../../PLANS.md) are published in [mrspacerobot/domain-lens](https://github.com/mrspacerobot/domain-lens/issues). The table maps local planning IDs to actual GitHub issue numbers. The individual files are planning snapshots, last matched to GitHub on 2026-12-28; GitHub owns current issue scope, dependencies, acceptance evidence, and status. Implementation had not started when these snapshots were published on 2026-10-29.

Each issue has one outcome, dependencies, acceptance criteria, focused validation, and an explicit boundary. S means a narrow change or validation pass; M means one coherent implementation change. These are relative scope labels, not time estimates. Split an M issue before implementation if its discovery shows that it cannot remain a reviewable change.

Each published issue includes scope, acceptance criteria, focused validation, and links to its actual dependency issues. Suggested milestone names below are planning groups, not existing GitHub milestones. Use the goal/context/constraints/done template in [the Codex workflow](../CODEX_WORKFLOW.md) to hand off one selected issue. Read the checked-in SPEC.md and PLANS.md when assigning implementation. The publication receipt is recorded in github-publication.json.

| ID | Local body | Milestone | Size | Depends on | GitHub |
|---|---|---|---|---|---|
| DL-01 | [Bootstrap the Rust workspace and repeatable Linux checks](dl-01-bootstrap-the-rust-workspace-and-repeatable-linux-checks.md) | M0 | S | — | [#1](https://github.com/mrspacerobot/domain-lens/issues/1) |
| DL-02 | [Define versioned review, source-fact, and flow contracts](dl-02-define-versioned-review-source-fact-and-flow-contracts.md) | M0 | M | DL-01 | [#2](https://github.com/mrspacerobot/domain-lens/issues/2) |
| DL-03 | [Validate the inline editor library with a disposable demo](dl-03-validate-the-inline-editor-library-with-a-disposable-demo.md) | M0 | M | DL-01, DL-02 | [#3](https://github.com/mrspacerobot/domain-lens/issues/3) |
| DL-04 | [Implement source-to-screen mapping for inline change annotations](dl-04-implement-source-to-screen-mapping-for-inline-change-annotations.md) | M1 | M | DL-02, DL-03 | [#4](https://github.com/mrspacerobot/domain-lens/issues/4) |
| DL-05 | [Add standard editing controls and syntax highlighting](dl-05-add-standard-editing-controls-and-syntax-highlighting.md) | M1 | M | DL-04 | [#5](https://github.com/mrspacerobot/domain-lens/issues/5) |
| DL-06 | [Add optional Vim navigation and editing](dl-06-add-optional-vim-navigation-and-editing.md) | M1 | M | DL-05 | [#6](https://github.com/mrspacerobot/domain-lens/issues/6) |
| DL-07 | [Preserve encoding and newline conventions when loading and saving](dl-07-preserve-encoding-and-newline-conventions-when-loading-and-saving.md) | M1 | M | DL-02, DL-04 | [#7](https://github.com/mrspacerobot/domain-lens/issues/7) |
| DL-08 | [Guard unsaved edits and provide external-change recovery](dl-08-guard-unsaved-edits-and-provide-external-change-recovery.md) | M1 | M | DL-05, DL-07 | [#8](https://github.com/mrspacerobot/domain-lens/issues/8) |
| DL-09 | [Resolve repository identity and a fixed review baseline](dl-09-resolve-repository-identity-and-a-fixed-review-baseline.md) | M2 | M | DL-01, DL-02 | [#9](https://github.com/mrspacerobot/domain-lens/issues/9) |
| DL-10 | [Build the complete branch change inventory](dl-10-build-the-complete-branch-change-inventory.md) | M2 | M | DL-09 | [#10](https://github.com/mrspacerobot/domain-lens/issues/10) |
| DL-11 | [Load baseline, current, staged, and deleted-file representations](dl-11-load-baseline-current-staged-and-deleted-file-representations.md) | M2 | M | DL-07, DL-09, DL-10 | [#11](https://github.com/mrspacerobot/domain-lens/issues/11) |
| DL-12 | [Build the flow viewer and source navigation](dl-12-build-the-flow-viewer-and-source-navigation.md) | M2 | M | DL-02, DL-05, DL-08 | [#12](https://github.com/mrspacerobot/domain-lens/issues/12) |
| DL-13 | [Connect changed-file navigation and staged detail to the viewer](dl-13-connect-changed-file-navigation-and-staged-detail-to-the-viewer.md) | M2 | M | DL-10, DL-11, DL-12 | [#13](https://github.com/mrspacerobot/domain-lens/issues/13) |
| DL-14 | [Handle explicit branch and worktree switches safely](dl-14-handle-explicit-branch-and-worktree-switches-safely.md) | M2 | M | DL-08, DL-09, DL-13 | [#14](https://github.com/mrspacerobot/domain-lens/issues/14) |
| DL-15 | [Capture consistent generation snapshots](dl-15-capture-consistent-generation-snapshots.md) | M3 | M | DL-02, DL-07, DL-09, DL-10 | [#15](https://github.com/mrspacerobot/domain-lens/issues/15) |
| DL-16 | [Implement the Rust analyzer runner and coverage diagnostics](dl-16-implement-the-rust-analyzer-runner-and-coverage-diagnostics.md) | M3 | M | DL-02, DL-15 | [#16](https://github.com/mrspacerobot/domain-lens/issues/16) |
| DL-17 | [Extract Rust declarations and candidate call sites](dl-17-extract-rust-declarations-and-candidate-call-sites.md) | M3 | M | DL-16 | [#17](https://github.com/mrspacerobot/domain-lens/issues/17) |
| DL-18 | [Extract Java declarations and candidate call sites](dl-18-extract-java-declarations-and-candidate-call-sites.md) | M3 | M | DL-16 | [#18](https://github.com/mrspacerobot/domain-lens/issues/18) |
| DL-19 | [Expand analysis into relevant unchanged source](dl-19-expand-analysis-into-relevant-unchanged-source.md) | M3 | M | DL-10, DL-17, DL-18 | [#19](https://github.com/mrspacerobot/domain-lens/issues/19) |
| DL-20 | [Reuse unchanged analysis facts with correct invalidation](dl-20-reuse-unchanged-analysis-facts-with-correct-invalidation.md) | M3 | M | DL-15, DL-19 | [#20](https://github.com/mrspacerobot/domain-lens/issues/20) |
| DL-21 | [Benchmark Rust/Java analysis and record performance budgets](dl-21-benchmark-rust-java-analysis-and-record-performance-budgets.md) | M3 | S | DL-20 | [#21](https://github.com/mrspacerobot/domain-lens/issues/21) |
| DL-22 | [Validate flow documents and adapt the original fixture](dl-22-validate-flow-documents-and-adapt-the-original-fixture.md) | M4 | M | DL-02, DL-15 | [#22](https://github.com/mrspacerobot/domain-lens/issues/22) |
| DL-23 | [Publish cached flow revisions atomically with concurrency checks](dl-23-publish-cached-flow-revisions-atomically-with-concurrency-checks.md) | M4 | M | DL-22 | [#23](https://github.com/mrspacerobot/domain-lens/issues/23) |
| DL-24 | [Expose context, analyze, and flow-import CLI commands](dl-24-expose-context-analyze-and-flow-import-cli-commands.md) | M4 | M | DL-15, DL-19, DL-22, DL-23 | [#24](https://github.com/mrspacerobot/domain-lens/issues/24) |
| DL-25 | [Write and export the shared flow-generation skill](dl-25-write-and-export-the-shared-flow-generation-skill.md) | M4 | M | DL-21, DL-24, DL-35, DL-39, DL-40 | [#25](https://github.com/mrspacerobot/domain-lens/issues/25) |
| DL-26 | [Verify the complete workflow in Codex CLI](dl-26-verify-the-complete-workflow-in-codex-cli.md) | M4 | M | DL-13, DL-14, DL-23, DL-25 | [#26](https://github.com/mrspacerobot/domain-lens/issues/26) |
| DL-27 | [Verify the complete workflow in Claude Code](dl-27-verify-the-complete-workflow-in-claude-code.md) | M4 | S | DL-26 | [#27](https://github.com/mrspacerobot/domain-lens/issues/27) |
| DL-28 | [Refresh disk, Git, and accepted flows without losing buffers](dl-28-refresh-disk-git-and-accepted-flows-without-losing-buffers.md) | M5 | M | DL-14, DL-15, DL-23, DL-26 | [#28](https://github.com/mrspacerobot/domain-lens/issues/28) |
| DL-29 | [Bound cached flows and analysis artifacts and add manual cleanup](dl-29-bound-cached-flows-and-analysis-artifacts-and-add-manual-cleanup.md) | M5 | M | DL-20, DL-23, DL-28 | [#29](https://github.com/mrspacerobot/domain-lens/issues/29) |
| DL-30 | [Clean up closed reviews after confirmed merges](dl-30-clean-up-closed-reviews-after-confirmed-merges.md) | M5 | S | DL-09, DL-23, DL-29 | [#30](https://github.com/mrspacerobot/domain-lens/issues/30) |
| DL-31 | [Validate Linux terminal behavior and failure recovery](dl-31-validate-linux-terminal-behavior-and-failure-recovery.md) | M5 | M | DL-06, DL-13, DL-28, DL-29 | [#31](https://github.com/mrspacerobot/domain-lens/issues/31) |
| DL-32 | [Validate the complete workflow inside a Herdr pane](dl-32-validate-the-complete-workflow-inside-a-herdr-pane.md) | M5 | S | DL-27, DL-30, DL-31 | [#32](https://github.com/mrspacerobot/domain-lens/issues/32) |
| DL-33 | [Package the first Linux build and document the complete demo](dl-33-package-the-first-linux-build-and-document-the-complete-demo.md) | M5 | M | DL-21, DL-27, DL-30, DL-32 | [#33](https://github.com/mrspacerobot/domain-lens/issues/33) |
| DL-34 | [Compare declared contracts between the baseline and current source](dl-34-compare-declared-contracts-between-the-baseline-and-current-source.md) | M3 | M | DL-11, DL-17, DL-18, DL-19 | [#34](https://github.com/mrspacerobot/domain-lens/issues/34) |
| DL-35 | [Add systems to the flow format and keep their grouping](dl-35-add-systems-to-the-flow-format-and-keep-their-grouping.md) | M4 | M | DL-02, DL-22 | [#35](https://github.com/mrspacerobot/domain-lens/issues/35) |
| DL-36 | [Add systems, flow, and code zoom levels to the viewer](dl-36-add-systems-flow-and-code-zoom-levels-to-the-viewer.md) | M4 | M | DL-12, DL-13, DL-34, DL-35 | [#36](https://github.com/mrspacerobot/domain-lens/issues/36) |
| DL-37 | [Package Domain Lens as a Herdr plugin](dl-37-package-domain-lens-as-a-herdr-plugin.md) | M5 | M | DL-28, DL-32, DL-36, DL-40 | [#37](https://github.com/mrspacerobot/domain-lens/issues/37) |
| DL-38 | [Prototype an A2UI review surface in the terminal](dl-38-prototype-an-a2ui-review-surface-in-the-terminal.md) | M0 | S | DL-01, DL-02 | [#38](https://github.com/mrspacerobot/domain-lens/issues/38) |
| DL-39 | [Define the review catalog and import A2UI surfaces](dl-39-define-the-review-catalog-and-import-a2ui-surfaces.md) | M4 | M | DL-22, DL-36, DL-38 | [#39](https://github.com/mrspacerobot/domain-lens/issues/39) |
| DL-40 | [Let the agent flag where the developer should look](dl-40-let-the-agent-flag-where-the-developer-should-look.md) | M4 | M | DL-36, DL-39 | [#40](https://github.com/mrspacerobot/domain-lens/issues/40) |

## Scope updates

DL-34 through DL-40 were added on 2026-12-28 for the systems view, contract changes, review flags, A2UI, and the Herdr plugin. The same day, these changes were made to the earlier issues, here and on GitHub:

- Linux is the first platform. DL-01, DL-03, DL-31, and DL-33 no longer target Windows. DL-05, DL-07, DL-10, DL-23, DL-28, and DL-31 name Linux behavior such as the clipboard, file modes, path names, the cache location, file watching, and signals.
- DL-01 adds review rules and a pull request template with screenshots.
- DL-02 includes systems, flags, and the A2UI data model.
- DL-17 and DL-18 extract declared fields.
- DL-22 and DL-24 leave room for A2UI surfaces, which DL-39 adds.
- DL-25 covers systems, surfaces, and flags, runs after the code review agent, and now depends on DL-35, DL-39, and DL-40.
- DL-12, DL-13, DL-34 through DL-37, DL-39, and DL-40 show their [mockups](../mockups/README.md).

## Suggested milestones

- M0: build foundation, contracts, and editor and A2UI feasibility.
- M1: safe unified source editing.
- M2: complete branch review.
- M3: Rust and Java source analysis, including contract changes.
- M4: systems view, A2UI surfaces, review flags, and validated agent handoff in both harnesses.
- M5: refresh, bounded lifecycle, target-terminal readiness, and the Herdr plugin.

The first issue to select for implementation is DL-01. DL-03 is an explicit feasibility gate: settle the editor architecture before proceeding with the product editor. Rust and Java share extraction infrastructure but have separate language issues. All later readiness claims require the actual interactive and harness evidence in their validation issues.
