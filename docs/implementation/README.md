# Implementation guide for Domain Lens

Prepared 2026-10-31 for a developer writing the code with a model acting as a tutor and reviewer. It has plans for issues 1 to 33; 40 issues exist, and DL-34 to DL-40 have [issue text](../issues/README.md) but no plan yet. It adds implementation steps to [PLANS.md](../../PLANS.md); it does not replace the [spec](../../SPEC.md), current GitHub issues, or [repository instructions](../../AGENTS.md).

## How to use this guide

1. Choose one issue whose dependencies have acceptance evidence. Read its current GitHub body, this guide, its individual plan, and the dependency handoffs.
2. Follow [TEACHING.md](../../TEACHING.md): have the model display teaching in the browser in both text and voice sessions. Ask for one small step, write the code yourself, show the result, and request review before the next step.
3. Run the focused checks in that issue plan and the repository checks. Record decisions and actual evidence in `docs/validation/dl-XX-<topic>.md`.
4. Review and integrate that issue before starting dependent work. Keep one branch/PR per issue when using PRs. Commit subjects end in `(#N)`.

Every individual plan is a proposed implementation recipe, not evidence of completed work. Later plans must be reconciled with earlier decisions when their issue starts. A changed GitHub acceptance criterion takes precedence over this snapshot; identify the difference before coding. Do not silently change a product requirement to fit a library.

## Verified starting point

At preparation, HEAD was `ad001cdfa404327c217812b4cd24ea206a6882eb` (`Bootstrap Rust workspace (#1)`). The working tree already contained changes to `src/main.rs` and the DL-01 evidence, plus untracked `src/source/`, `tests/`, `docs/LEARNING.md`, and `nvim.log`. Preserve these changes and distinguish them from your issue diff.

The existing `SourceCodeRange` has private fields, a validating constructor, and two tests. Its agreed line convention is one-based and inclusive. Continue this work rather than replacing it with an unrelated range implementation. The CLI still only implements help/version. There is no production editor, Git integration, analyzer, or cache.

All 33 current GitHub issue bodies were read on 2026-10-31; all were open. Issue #1 still says implementation has not started, although the bootstrap commit and local handoff show progress. Reconcile dependency evidence rather than treating either an open checkbox or local code as proof of completion. The local DL-01 handoff still lists clean-checkout validation as unverified.

Checks run on that pre-existing Rust working tree during planning:

| Check | Observed result |
|---|---|
| `cargo fmt --check` | Passed |
| `cargo check --locked` | Passed, with unused-import/dead-code warnings |
| `cargo test --locked` | Passed: two range unit tests and three CLI integration tests; warnings remain |
| `cargo clippy --locked --all-targets -- -D warnings` | Failed on the existing unused re-export and unused source-range API |
| `cargo run --locked -- --help` | Passed, with the same warnings |

This planning change does not fix those warnings or establish terminal/harness compatibility. No implementation step below has been executed by creating these documents.

Planning-document checks passed: all 33 issue files are present, local Markdown links resolve, each plan has implementation/validation sections, dependency lists match the current GitHub bodies, code fences are balanced, and `git diff --check` found no whitespace errors in tracked changes. New plan files were also checked directly for trailing whitespace. These are documentation checks, not acceptance evidence for the planned features.

## Architecture to preserve

Use one Rust package. Introduce a library target when shared contracts need integration tests, alongside the existing thin binary. Avoid a multi-crate workspace split until a real build or distribution need appears. Modules are boundaries for responsibilities; they do not all need traits, services, or wrappers.

| Area | Owns | Must not own |
|---|---|---|
| `model/` | Shared versioned review, fact, flow, and publication contracts | Git subprocesses, terminal widgets, authoritative freshness decisions |
| `source/` | Source locations, decoded current text, byte-preservation metadata, guarded file I/O | Rendered deletions, Git target selection |
| `git/` | Read-only Git commands, identity, fixed base, inventory, historical/index content | Editor buffers, ownership attribution, branch mutation |
| `editor/` | Current-source edits, undo/redo, projection, input and syntax display | Serializing display rows, selecting the review base |
| `review/` | Session, selection, guarded transitions, combining inventory/buffers/flows | Parsing language syntax, terminal escape details |
| `analysis/` | Verified snapshots, language extraction, bounded scope, reuse | Invented domain explanations, inferred results presented as resolved |
| `flow/` | Pure decoding/compatibility and context-aware validation | Trusting agent-supplied project identity |
| `cache/` | Accepted revisions, locks/leases, recovery, bounded cleanup | Source deletion or user-settings edits |
| `ui/`, `cli/` | Input/output adapters invoking the above operations | Duplicating domain decisions inside rendering/argument handlers |

Only create a module when its issue requires it. Keep shared contract definitions in one owner; other modules import them. `model` may use source-location primitives, but source-location code must not depend back on `model`. Split source locations from file I/O if a dependency cycle emerges. Library modules must not depend on the binary.

Production data flows through these boundaries:

```text
Git + filesystem -> review context + complete inventory -> source buffers -> UI
                          |
                          v
                 verified snapshot -> analyzer facts -> agent explanation
                          |                                  |
                          +-------- context validation <-----+
                                           |
                                   accepted revision -> UI
```

### Rules the model must enforce

1. **Keep four representations distinct.** Baseline bytes, index bytes, working-tree bytes, and unsaved current-source text have different provenance. Display rows are derived data. Deleted annotations never enter the editable buffer, clipboard source selection, undo history, or serializer.
2. **Keep the inventory independent of the graph.** Build it from Git states. Missing/partial flows and unsupported languages cannot hide a changed path. Unsaved edits do not pretend to be disk/index changes.
3. **Keep the baseline fixed.** Resolve an explicitly selected target and merge base. Save, refresh, or advancing HEAD must not silently choose a new base.
4. **Keep identity tool-owned.** Repository, worktree, context, snapshot, and accepted revision are separate identities. A branch label, agent name, or arbitrary JSON path is insufficient as a cache key.
5. **Make uncertainty representable.** Unknown type, syntactic call, candidate target, evidenced claim, stale explanation, and freshness-unknown are distinct states. Static evidence does not establish runtime behavior.
6. **Validate at boundaries.** Private fields and a constructor do not help if derived deserialization bypasses validation. Decode a wire type and convert fallibly, or use Serde's fallible conversion support. Validate graph structure separately from filesystem/snapshot checks.
7. **Protect source writes.** Preserve encoding/newlines, enforce worktree containment, detect external changes, retain buffers on errors, and validate replacement behavior on Linux. Metadata timestamps alone are not a reliable content comparison.
8. **Keep slow work out of input/render.** Start with ordinary worker threads and channels where needed. Bound queues, work, retries, and cancellation. Add an async runtime only for a demonstrated requirement.
9. **Publish complete revisions.** Check expected revision and freshness under the publication protocol. A process-local mutex cannot coordinate two CLI processes. Atomic rename alone does not implement concurrency control or multi-file transactions.
10. **Keep scope small.** No database, plugin framework, generic repository abstraction, compiler/LSP integration, automatic agent launch, or Git mutation unless the selected issue actually needs it. Add dependencies in their owning issue and commit `Cargo.lock`.

Prefer ordinary structs/enums and concrete functions first. Introduce a trait when there are genuinely different implementations, such as language adapters, or a narrow test boundary needs it. Do not add a trait for every struct. Avoid pervasive `Arc<Mutex<_>>`; keep UI state owned by the UI and send immutable worker results tagged with context/snapshot identifiers.

Ratatui/Crossterm/Edtui and Tree-sitter are candidates pending their experiments. Check current official APIs and compatible versions in the owning issue, record the choice, and lock the resolution. The only planned third-party additions in #2 are Serde and serde_json. Do not pin future library versions from a model's memory.

## Issue plans and dependency order

The dependency column mirrors current GitHub on the preparation date. Numerical order is a valid conservative route. Independent ready issues can be chosen manually; this guide does not request parallel agents or execution of the backlog.

| Plan | Outcome | Depends on |
|---|---|---|
| [DL-01](dl-01.md) | Buildable bootstrap | — |
| [DL-02](dl-02.md) | Shared contracts and examples | 01 |
| [DL-03](dl-03.md) | Editor feasibility decision | 01, 02 |
| [DL-04](dl-04.md) | Source/display projection | 02, 03 |
| [DL-05](dl-05.md) | Standard editing and syntax | 04 |
| [DL-06](dl-06.md) | Optional Vim | 05 |
| [DL-07](dl-07.md) | Byte-preserving safe I/O | 02, 04 |
| [DL-08](dl-08.md) | Dirty guards and recovery | 05, 07 |
| [DL-09](dl-09.md) | Repository identity and fixed base | 01, 02 |
| [DL-10](dl-10.md) | Complete Git inventory | 09 |
| [DL-11](dl-11.md) | Content by provenance | 07, 09, 10 |
| [DL-12](dl-12.md) | Flow/source viewer | 02, 05, 08 |
| [DL-13](dl-13.md) | Every file reachable, staged detail | 10, 11, 12 |
| [DL-14](dl-14.md) | Safe context selection | 08, 09, 13 |
| [DL-15](dl-15.md) | Consistent generation snapshots | 02, 07, 09, 10 |
| [DL-16](dl-16.md) | Analyzer infrastructure | 02, 15 |
| [DL-17](dl-17.md) | Rust extraction | 16 |
| [DL-18](dl-18.md) | Java extraction | 16 |
| [DL-19](dl-19.md) | Bounded unchanged context | 10, 17, 18 |
| [DL-20](dl-20.md) | Correct fact reuse | 15, 19 |
| [DL-21](dl-21.md) | Measured performance budgets | 20 |
| [DL-22](dl-22.md) | Context-aware flow validation | 02, 15 |
| [DL-23](dl-23.md) | Atomic concurrent publication | 22 |
| [DL-24](dl-24.md) | Machine-readable CLI workflow | 15, 19, 22, 23 |
| [DL-25](dl-25.md) | Shared skill export | 21, 24 |
| [DL-26](dl-26.md) | Actual Codex workflow | 13, 14, 23, 25 |
| [DL-27](dl-27.md) | Actual Claude workflow | 26 |
| [DL-28](dl-28.md) | Safe background refresh | 14, 15, 23, 26 |
| [DL-29](dl-29.md) | Bounded cache and cleanup | 20, 23, 28 |
| [DL-30](dl-30.md) | Confirmed-merge cleanup | 09, 23, 29 |
| [DL-31](dl-31.md) | Linux terminal evidence | 06, 13, 28, 29 |
| [DL-32](dl-32.md) | Herdr evidence | 27, 30, 31 |
| [DL-33](dl-33.md) | Reproducible Linux package | 21, 27, 30, 32 |

Checkpoints: #3 must settle editor feasibility before #4; #13 is the first useful branch review with a fixture flow; #21 must establish measured budgets before the skill uses them; #26/#27 require actual harnesses; #31/#32 require actual terminals. None can be replaced by a model's assurance that the design should work.

## Reusable tutor prompt

Replace `XX` with one issue number. Load only the relevant individual plan and dependency decisions; do not paste every issue plan into every session.

```text
I am implementing Domain Lens issue #XX myself to learn Rust.
Act as my tutor and code reviewer. Do not edit implementation files or
write the whole solution unless I explicitly ask.

Read AGENTS.md, TEACHING.md, SPEC.md, PLANS.md, the current GitHub issue,
docs/implementation/README.md, docs/implementation/dl-XX.md,
docs/LEARNING.md, and completed dependency handoffs.
Inspect current code and git status before recommending changes.

Display teaching in ${XDG_RUNTIME_DIR:-/tmp}/domain-lens-rust-lesson.html, opened with xdg-open,
for both text and voice sessions. Open it when tutoring starts or resumes.
Update it before each step, explanation, and compiler/test review; chat
alone is insufficient. Include this requirement in any tutor handoff.

First explain this issue's outcome, dependencies, and first small step.
For each step: explain why, name the file/type/function involved, give
the smallest useful hint or signature, and tell me how to check it.
Wait for my code, review correctness and readability, and then continue.

Preserve existing changes and prototypes/examples. Keep implementation
inside this issue. Use disposable fixtures for writes and Git tests.
Follow the guide's architecture and safety invariants. If a dependency
decision, current API, or requirement contradicts the plan, explain the
specific conflict before proposing a scoped adjustment. Do not guess
library APIs, erase requirements, or suppress warnings to look finished.

At completion, map each acceptance criterion to evidence, record checks
and limitations, and stop without starting the next issue.
```

## Validation and handoff for every issue

Run from the root: `cargo fmt --check`, `cargo check --locked`, `cargo test --locked`, `cargo clippy --locked --all-targets -- -D warnings`, and `cargo run --locked -- --help`. Run the selected issue's focused validation too. For documentation-only work, check links/scope; report inherited Rust failures without silently fixing unrelated code. Tests should assert observable behavior and significant failure cases, not merely repeat implementation statements.

Record issue URL, starting/tested revision, branch and dirty-tree state, changed files, decisions and rationale, acceptance evidence, exact commands/results, and remaining limitations. Name the handoff files a dependent issue must read. Do not claim a clean checkout, real terminal, harness, benchmark, or platform result you did not observe. Update GitHub only when authorized to post there.

Official implementation references checked while preparing this guide: [Cargo package layout](https://doc.rust-lang.org/cargo/guide/project-layout.html), [Serde container attributes and fallible conversion](https://serde.rs/container-attrs.html), and [Serde enum representations](https://serde.rs/enum-representations.html). The module boundaries and recipes above are project recommendations, not requirements imposed by those libraries.
