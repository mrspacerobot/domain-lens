# DL-02 contract evidence

Issue: [#2](https://github.com/mrspacerobot/domain-lens/issues/2). Updated: 2026-12-28. Criteria below are as `gh issue view 2` read on that date, including the added criterion on systems, flags and the A2UI data model.

Starting revision: `7e6b7b1` on `issue-2-contracts`, clean tree. A later merge (`ab325fd`) brought in the Linux bootstrap and review rules, and the review fixes followed it. Tested revision: `f4dea64`, clean tree. This document was updated after those runs and contains no code.

## Acceptance evidence

| Criterion | Evidence |
|---|---|
| ReviewContext, snapshot references, file states, source facts, flow nodes/edges, coverage diagnostics, confidence, accepted revisions | `src/model/review/`, `src/model/facts/`, `src/model/flow/`, `src/model/revision.rs`; examples in `docs/contracts/examples/`; `tests/review_contract.rs`, `facts_contract.rs`, `flow_contract.rs`, `revision_contract.rs` |
| Systems, node-to-system reference, flags with origin, A2UI data model | `System`, `Node.system`, `Flag`, `FlowDocument` in `src/model/flow/`; `spec_data_model_decodes_as_written` decodes the `dataModel` taken from `SPEC.md` itself; contract docs, "Flow document" |
| Coordinates and newlines, symbol identity, unknown types, external nodes, syntactic versus resolved calls | Contract docs, "Coordinates, newlines and paths", "Source facts", "Symbol identity", "Flow document"; `TypeFact`, `TypeText`, `NodeLocation`, `CallSite`/`ResolvedCall`; tests for each |
| Demo flow in the flow format; freshness remains unknown | `example-flow.json`; `the_demo_flow_matches_its_source` in `tests/flow_contract.rs` checks its node and edge counts and every source range |
| Rust and Java fixtures with expected facts, mixed-language scenario, no Python analyzer claim | `fixtures/contracts/` (`rust/`, `java/`, `other/`, `scenario.json`); `tests/fixtures.rs`; contract docs state the Python demo is not evidence |

Validation items: each family has a semantic round-trip test, and tests reject unsupported versions, missing required fields, unknown enum values and unknown fields.

## Commands and results

Linux (CachyOS, kernel 7.4.0-6), stable `rustc` and `cargo` 1.100.1.

| Command | Result |
|---|---|
| `cargo fmt --check` | Passed |
| `cargo check --locked` | Passed |
| `cargo test --locked` | Passed: 84 tests (10 unit, 3 CLI, 9 source, 16 review, 16 facts, 11 flow, 4 revision, 5 legacy, 10 fixtures) |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed |
| `cargo run --locked -- --help` | Passed; help text unchanged |
| `rustc --edition 2024 --crate-type lib --emit=metadata -o <outside repo> fixtures/contracts/rust/lib.rs` | Passed |
| `git diff --check` | Passed |

Each commit was also exported and tested on its own. All pass tests. Clippy fails on three intermediate commits: `0fbbb81` and `14d5735` (test-code lints, fixed by `abbee75`), and `9cbd8b5` (a helper it adds is first used by the next commit, `fa8bc0e`).

## Review fixes

A code review of the first version led to these changes, each with a test:

1. `null` reads as absent for `external`, `systems` and `evidence`.
2. Coverage reasons, unknown-type reasons and `resolved_by` must be non-blank.
3. A declaration's symbol path must be its range's path.
4. The signature rule is checked for every `SymbolId`, including referenced ones, and a signature must be in parentheses.
5. Blank type text is rejected in flows and facts; a flow writes `unknown`.
6. An unrepresentable path's reason must match its bytes; `InventoryPath::from_bytes` picks the case.
7. A conflict needs at least one side.
8. `unreadable` is a new state for `base`, `head`, `index` and `worktree`.
9. File facts must agree with the file's path, language and coverage; `failed` carries no facts.
10. An implementation lists every `impl` block with its own range and type parameters.

Codex's review of the pull request found one more: `impl` blocks that share a source line were rejected although Rust allows them. They are accepted now (`implementation_blocks_can_share_a_line_but_not_overlap`). The checks were run again after that change: 85 tests pass.

These fixes changed no version number: nothing has been released.

Later, the adapter for the demo file's original shape was removed, together with the edge's free-text `data` field. `example-flow.json` now uses the flow format, which is numbered version 1 because nothing was released before it. Formatting, Clippy and 81 tests passed after that change on macOS with Rust 1.99.1.

## Manual fixture review

Every declaration name, type, signature, supertype and line range in the two `facts.json` files was written by hand against `cat -n` of the fixture sources. `tests/fixtures.rs` additionally checks that ranges lie inside their files, names appear in their ranges, call references are declared and every changed path has a coverage statement. These tests cannot show that the expected facts are complete.

The Java fixtures were **hand-checked only**: no Java toolchain is installed, so they have not been compiled.

## Decisions and deviations

- The spec example decodes unchanged. Additions to its shape: `external`, the flag's `flow` and `path`, and `code_review_agent` as the second origin.
- The spec does not give node `role` values beyond `component`, so that is the only one accepted.
- In a flow, the string `unknown` marks an unavailable type (SPEC section 4). A source type literally named `unknown` cannot be told apart.
- `flags` is required in a flow document, so "none" is stated rather than assumed. `systems` and `evidence` default to empty; `confidence` is required.
- A flag's `flow` is optional. DL-22 must require it when the node ID is ambiguous.
- Tool-written families reject unknown fields too, so one version policy covers all.
- Symbol `signature` is present exactly for Java methods and constructors, so identity never depends on siblings.
- The accepted envelope records `snapshot_id` and `head` only. Index state, fingerprints and tool options belong to DL-15's manifest.
- Newline, BOM and final-newline conventions are documented but have no fields; DL-07 adds the metadata.
- Graph coverage is derived from the inventory and node sources rather than stored.
- A trait implementation symbol is named `<Type as Trait>`, so Rust signatures stay null.
- `SourceCodeRange` now rejects unknown fields, derives `Debug`, `PartialEq` and `Eq`, and has `repo_path()`. One existing test line changed to `expect_err` because of the new `Debug`.
- `serde_json` is now a normal dependency. `Cargo.lock` needed no change.

## Not checked or not done

- Windows and macOS: not run. Path rejection is lexical and was tested on Linux only.
- The declared minimum Rust 1.85: not built with it.
- Java compilation: not run.
- No Git, filesystem, analyzer, import validation, A2UI envelope or UI behaviour exists. Cross-reference checks are listed in the contract docs as DL-22's job.
- The JSON decoder accepts nested objects written as positional arrays (see the contract docs). This is left open.
