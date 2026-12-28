# How Domain Lens renders A2UI (DL-38)

**Status: Proposed, waiting for the developer's confirmation.** Date: 2026-12-28.
Evidence: [dl-38-a2ui.md](../validation/dl-38-a2ui.md).

## Recommendation

Write our own small renderer for the review catalog, on Ratatui, and pin
**A2UI protocol 1.0** (`"version": "1.0"`), with schemas and conformance cases
taken from [a2ui-project/a2ui](https://github.com/a2ui-project/a2ui) at
`dcc9f1820f6daacb2b8cd78ef2aa630c7f517651` (2026-12-24). Decode agent input by
hand at runtime; use the published schemas in tests.

It is a reader of a **subset** of 1.0 for one catalog. It is not a conformant
general A2UI renderer and should not be described as one.

The facts that decide it:

1. The Ratatui renderer on offer, `a2ui` 0.3.1 (with `a2ui-tui`), cannot read
   a 1.0 binding: `{"@path": "/label"}` fails to parse.
2. Its terminal backend does not build here: it requires the system library
   libchafa (LGPL-3.0-or-later), for images we do not show.
3. Forked to fix both, it still aborts with a stack overflow on a
   self-referencing or 5,000-deep surface unless the host first refuses on the
   crate's optional diagnostics, and those report nothing for a surface whose
   shared children expand exponentially.
4. Our rules (flags cannot be hidden, `/facts` is reserved, a broken layout
   keeps valid flags) are host logic we write in every option.

## Weaknesses of this recommendation

- **We re-implement part of the specification by hand.** The decoder can drift
  from the schemas. Only a small set of schema tests and 23 of 50 upstream
  validation cases guard it; there is no differential or fuzz testing.
- **Low conformance coverage.** Templates, functions, updates and arbitrary
  catalogs are not implemented, so most cases that test them are skipped.
- **One known gap:** the contents of `@metadata` and `@accessibility` are
  ignored, not validated. A key repeated inside one component keeps its last
  value without a report.
- **One deliberate deviation:** text bound to a list or object shows a message;
  1.0 would print it as JSON.
- **The flags can start below the first screen** if the layout puts long text
  before them. The header still counts them. See the open questions.
- Every component DL-39 adds (systems, flow, code) is ours to draw. No option
  would have drawn these for us, but the general ones (`Card`, `Tabs`, `List`)
  would also be ours if we ever wanted them.

## Options compared

| | Own renderer (prototype) | Adopt `a2ui` 0.3.1 | Fork or patch `a2ui` |
|---|---|---|---|
| Reads 1.0 bindings | Yes, `@path` | No, `path` | Yes, after the trial patch |
| Checks the version | Rejects all but 1.0 | No: accepted `0.9` | No, without more patching |
| Builds here | Yes | No (libchafa) | Yes, with an image dependency feature changed |
| Cycle, very deep surface | Message | Not run (did not build) | Stack overflow, unless the host refuses on diagnostics |
| Shared children, 4^20 expansion | Message | Not run (did not build) | No output in 30 s; no diagnostic |
| Code we would own | about 1,300 lines | none | 1,300+ lines of ours plus about 13,300 of theirs (base and terminal) |
| Crates in the normal dependency tree | 46, of which Ratatui brings 40 | 226 | 225 |
| Declared licence | Spec copies Apache-2.0 | MIT | MIT |
| Release activity | ours | 7 releases 12–18 June 2026, none since; last commit 5 July; one author | ours |

A fourth option is our renderer with the schema crates of an unrelated family,
`a2ui-types`, `a2ui-validation` and `a2ui-core` 0.3.0 (MIT, no renderer). These
**do** speak stable 1.0, unlike `a2ui`. Not recommended for now:

- Their vendored schemas come from upstream `5ff1b05` (2026-11-20). Upstream has
  changed them since (15 and 18 December).
- They accepted a cycle and a missing child, which we must check ourselves.
- An unknown component is reported as `is not valid under any of the schemas
  listed in the 'oneOf' keyword`, which is not a message for the developer.
- They add about 120 crates (a JSON Schema engine).
- Young: three releases (March and November 2026), last commit 23 November.

**Not evaluated.** A crates.io search for `a2ui` on 2026-12-28 also lists
other 1.0 libraries, among them `a2ui-runtime` 0.5.2, `a2ui-engine` 0.1.0,
`a2ui-rs` 0.5.0, `rho-a2ui` 0.3.0 and `ag-ui-a2ui` 1.0.0. Their descriptions
name no Ratatui renderer; their code was not read or tried. One of them could
be a better base for the protocol checks than our own decoder.

Transitive licences were not audited for any option.

## What a protocol change costs

1.0 has been marked current since 2026-11-05 and called stable, yet its wire
schemas changed four times after that date, once marked breaking (`feat!`,
10 November: component envelope keys gained `@`).

| Option | A change like `path` → `@path` | A new protocol version |
|---|---|---|
| Own | Edit `decode/`, the catalog JSON; copy schemas; tests show drift | We decide when; old surfaces get a readable rejection |
| Adopt | Wait for a release. None for six months, and `@path` is still unsupported | Blocked on the maintainer |
| Fork | Merge or write it ourselves in about 13,000 unfamiliar lines | The same, larger |
| Schema crates | Copy-only schema changes passed their tests; wait for a release or fork | Blocked on the maintainer |

**Maintenance cost of the recommendation:** about 770 lines of protocol checks
and messages, about 500 of host, rendering and command-line code, a catalog
file, and copied schemas. On each protocol bump: copy five files, run the
tests, and classify new conformance cases (the test fails until we do).

## Out of scope

- Messages other than `createSurface`: `updateComponents`, `updateDataModel`,
  `deleteSurface`, function calls and responses, and so streaming and
  progressive rendering.
- Renderer-to-agent messages (`action`, `error`, …) and capabilities. DL-39
  needs the `action` event for "ask the agent".
- Functions, `@checks`, list templates, relative paths, two-way binding.
- The basic catalog, inline or remote catalogs, more than one catalog per
  surface.
- Accessibility attributes and extensions (accepted, ignored).
- A2A and MCP transport bindings.

## What DL-39 should build on

- The three stages kept apart: decode, resolve, render.
- Envelope, layout and data checked separately, so a broken layout falls back to
  the default review with the flags. The prototype's fallback is only the flag
  list and the reason; DL-39 must supply the full default review.
- `SafeText` as the only way agent text reaches the screen.
- The bounded tree walk (500 components, 50 levels, each used once).
- Host-owned header; `ReviewFlags` bound only to `/flags`; the list added when a
  layout omits it; agent text marked with `┆`.
- "Flags unavailable" kept distinct from "the agent raised no flags".
- `catalog/review.json`, extended, with agent instructions and its own version;
  the published schemas as a test oracle for every surface example.
- Semantic checks of the flow document belong to DL-22; the prototype checks
  only duplicate flag IDs.

**Rust version.** Ratatui 0.30 needs Rust 1.88; the root package declares 1.85.
Raise it when Ratatui enters the product, whichever option is chosen.

## SPEC section 6

The example message is a valid 1.0 envelope against the published
`agent_to_renderer.json`, and its data model decodes. As a whole surface it
cannot be validated yet: its catalog is not defined. Against the prototype's
three-component catalog only `map` (`SystemMap`) fails, and it passes once
`SystemMap` is defined. SPEC.md was not edited.

## Open questions for the developer

1. Should the flag list be pinned above the agent's layout, instead of placed
   by it? That would guarantee it is on the first screen.
2. A surface writing `/facts` is rejected whole, so its flags are not shown
   (the screen says "unavailable"). Is that right, or should the default review
   still list them?

## Revisit if

DL-39 needs templates, functions or streamed updates; a maintained Ratatui
renderer for stable 1.0 appears; or the schema crates keep pace with upstream
and report problems we can show.
