# How Domain Lens renders A2UI (DL-38)

**Status: Proposed, waiting for the developer's confirmation.** Date: 2026-12-28.
Evidence: [dl-38-a2ui.md](../validation/dl-38-a2ui.md).

## Recommendation

**Adopt `a2ui-rs` for the protocol, keep the Ratatui renderer and the review
rules our own.** Pin **A2UI protocol 1.0** (`"version": "1.0"`) and
`a2ui-rs = "=0.5.0"` (Apache-2.0, without its `basic-catalog` feature). Keep
the schemas and conformance cases from
[a2ui-project/a2ui](https://github.com/a2ui-project/a2ui) at
`dcc9f1820f6daacb2b8cd78ef2aa630c7f517651` (2026-12-24) as a test oracle.

The library reads the message, checks the layout against our catalog and
resolves bindings. Domain Lens keeps the gate in front of it (size,
`createSurface` only, `/facts`, the flow document), the flag list, the default
review, safe text and all drawing. An invalid layout then falls back to the
default review as a whole, as SPEC section 6 asks.

**Confirm the direction now and the version later.** `a2ui-rs` 0.6.0 was
published on 2026-12-28, after 0.5.0 had been tried here, and it was not tried.
DL-39 is the first issue that needs the library. When it starts, run
`experiments/a2ui/probes/libraries` against the newest `a2ui-rs` and
`a2ui-runtime`, and pin the version that passes then.

This replaces the earlier proposal to write the protocol checks ourselves,
which was made before these libraries had been read. The prototype in
`experiments/a2ui` still uses its own checks; the library was tried through
[a 38-line adapter](../../experiments/a2ui/probes/libraries/src/adapter.rs).

The facts that decide it:

1. `a2ui-rs` is the only one of seven libraries whose common types and
   agent-to-renderer schemas equal upstream's at the pinned commit (ignoring
   description text).
2. It rejected, with a message and without crashing, every structural hostile
   case: cycles, a missing child, duplicate IDs, depth, 4^20 shared children and
   nested list templates.
3. It would replace about 550 of our roughly 800 lines of protocol checks and
   messages: `graph.rs`, `binding.rs`, `catalog.rs`, about 145 lines of
   `problem.rs` and the binding code in `resolve.rs`. About 40 lines of glue
   replace them.
4. Independent reviews found eleven defects in our prototype: eight in about
   1,300 lines, then three more in the host code after those fixes. That is
   evidence of what owning this code costs. **`a2ui-rs` would have avoided two
   of the eleven**, the silent cap on layout problems and the refused
   per-component catalog; the other nine are in host code we write with either
   choice.

## Weaknesses of this recommendation

- **A young library with little use.** First release 2026-11-25, ten releases
  in under five weeks, minor versions with breaking changes, two contributors,
  one owner on crates.io, one GitHub star. It could stop or turn elsewhere.
- **Rust 1.97.** The root package declares 1.85 and Ratatui needs 1.88.
- **67 more crates** in the normal dependency tree (ours has 46), most of them
  for a JSON Schema engine. Their licences were read from manifests only.
- **One error at a time**, and the whole layout is rejected for it. The
  prototype showed the good parts and every notice. Spec allows either; a
  relaxed mode (`allow_unknown_elements`) was not tried.
- **Messages quote agent text as it is**, including line breaks and escape
  characters. The host must pass each one through `AgentText`.
- **Silent where the prototype spoke:** text bound to nothing is blank, and
  bound to a list prints as JSON (both as 1.0 says). A child listed twice is
  shown twice, up to the library's limit of 10,000 nodes.
- **No size limit on a message.** Ours (1 MiB) stays.
- Its own conformance claims and tests were not run by us.
- Every component DL-39 adds is still ours to draw.

## Options compared

| | Own checks (prototype) | `a2ui-rs` 0.5.0 | `a2ui` 0.3.1, as published or forked |
|---|---|---|---|
| Speaks current 1.0 | The subset we wrote | Yes | No (`path`); a fork must rewrite it |
| Builds here | Yes | Yes, with Rust 1.97 | No (libchafa) unless patched |
| Cycle, depth, 4^20 expansion | Message | Message | Fork: stack overflow or no output |
| Protocol code we own | about 800 lines | about 250 and 40 of glue | ours plus about 13,300 of theirs |
| Crates in the normal tree | 46 | about 110 | 226 |

`a2ui` is the only one with a Ratatui renderer. It cannot read a 1.0 binding,
needs the system library libchafa (LGPL-3.0-or-later), and in a trial fork
aborted on a self-referencing surface unless the host first refused on optional
diagnostics. Its last release was 2026-06-18.

`a2ui-types`, `a2ui-validation` and `a2ui-core` 0.3.0 speak 1.0 but accepted a
cycle and a missing child.

### The other 1.0 libraries

All were the newest release when tried on 2026-12-28; `a2ui-rs` 0.6.0 followed
later that day. "Schemas" is the date of the
upstream revision their wire schemas match. Upstream changed them on 10
November (breaking: component envelope keys gained `@`), 15 and 18 December.
Every one reads `@path`, loads our catalog, and rejects versions 0.9 and 7.0,
an unknown component, a duplicate ID and both cycles.

| Library | Schemas | Verdict and evidence | Crates added; licence; Rust; releases |
|---|---|---|---|
| `a2ui-rs` 0.5.0 | 18 Dec (current) | Recommended | 67; Apache-2.0; 1.97; 9 since 25 Nov, before 0.6.0 |
| `a2ui-runtime` 0.5.2 | **9 Nov** | Out for now: rejects `@accessibility` and a per-component `@catalogId`, accepts the old bare keys. Otherwise the best: every hostile case, a 100,000-node limit, escaped messages | 48; MIT or Apache-2.0; 1.88; 7 since 14 Nov |
| `rho-a2ui` 0.3.0 | 10 Nov | Behind. Accepted 4^20 shared children; the host would walk and bound the tree. Clear, escaped messages | 41; MIT and Apache-2.0; 1.92; 4 since 16 Nov |
| `a2ui-engine` 0.1.0 | 10 Nov | Out: accepts draft `v1.0` and depth 51; no result in 20 s on 4^20 | 9; Apache-2.0; 1.85; one, 15 Dec |
| `ag-ui-a2ui` 1.0.0 | 10 Nov | Out: made for the agent's side; its default processor accepts a missing child, the old `path` binding and 4^20 | 2; MIT; 1.85; 1.0.0 on 20 Nov |
| `agent86-ui` 1.5.0 | 10 Nov | Out: runs out of memory and aborts on 4^20 shared children and on nested templates. Not in the earlier list | 47; MIT and Apache-2.0; 1.94; 1.5.0 on 15 Dec |

None of the six draws to a terminal. Each accepts a `/facts` key in the data
model and flags bound to another path: those rules are the host's in every
option.

## What a protocol change costs

1.0 has been marked current since 2026-11-05 and called stable, yet its wire
schemas changed four times after that date.

| Option | A change like `path` → `@path` |
|---|---|
| Own | We edit the decoder and catalog, and copy schemas; tests show drift |
| `a2ui-rs` | We wait for a release, then update the pin and the catalog. It has followed upstream to 18 December so far |
| `a2ui` | None released for six months, and `@path` is still unsupported |

**Maintenance cost of the recommendation:** about 250 lines of gate and
messages, about 40 of glue, the host, rendering and command-line code, and a
catalog file. On each protocol bump: update the pin and the copied schemas, run
the tests and the library probes.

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

- The gate, then the library, then resolve and render.
- Data checked apart from layout, so a broken layout falls back to the default
  review with the flags. The prototype's fallback is only the flag list and the
  reason; DL-39 must supply the full default review.
- `AgentText` as the only type that carries agent text to the screen. It has no
  `Display` and drawing it adds the `┆` mark, so a host sentence cannot quote it
  by mistake. A library's error message is agent text too.
- Agent values on their own labelled lines, each bounded on its own.
- Marking a flag as looked at only while that flag is on screen.
- Host-owned header, and the flag list pinned above the layout.
- **`ReviewFlags` becomes a reference.** The list is already at the top, so the
  component draws one line that points to it and never the list again. Recommended
  for DL-39: keep the name, because SPEC section 6's example uses it, but make
  its `flags` binding optional or drop it, since the host takes no data from it.
  A reference to one flag by ID could be useful later.
- "Flags unavailable" kept distinct from "the agent raised no flags".
- `catalog/review.json`, extended, with agent instructions and its own version.
- Semantic checks of the flow document belong to DL-22; the prototype checks
  only duplicate flag IDs.

**Rust version.** Raise the root package's `rust-version` to 1.97 when the
library enters the product.

## Review findings

Nine of the eleven findings are fixed in the prototype, each with a test. The
last three came from a review of the first fixes:

- `mark` marked a selected flag that had been scrolled off screen.
- A long node or flow ID pushed the file name or the flow off a flag's line.
- Node IDs, flow IDs and paths were drawn without the agent mark, so a node
  could be named to read as the tool's own statement. Messages quoted agent
  text inside host sentences the same way.

Two are in code that adopting `a2ui-rs` removes, and are recorded only:

- After 50 layout problems the rest are dropped silently and the header counts
  50 (`decode/graph.rs`). `a2ui-rs` reports one error and rejects the layout.
- A valid surface that names the catalog on each component, not on the surface,
  loses its layout with an unknown-catalog message (`decode/catalog.rs`).
  `a2ui-rs` accepts it.

If the developer keeps our own checks instead, both need fixing.

## SPEC section 6

The example message is a valid 1.0 envelope against the published
`agent_to_renderer.json`, and its data model decodes. Its catalog is not
defined yet. Against the prototype's three-component catalog only `map`
(`SystemMap`) fails; with `SystemMap` defined, all seven libraries accept it.
SPEC.md was not edited.

## Decisions the developer can change

- **Flags are pinned above the agent's layout**, always. SPEC section 2 ("List
  flags at the top of the review") and section 9 require it; this closes the
  earlier open question.
- **A surface that writes `/facts` is rejected whole**, as SPEC section 6 says,
  so its flags show as unavailable with the reason. The alternative is to list
  them in the default review anyway.

## Revisit if

`a2ui-rs` falls behind upstream or breaks often; `a2ui-runtime` adopts the
current schemas (it handled hostile input best and needs only Rust 1.88); Rust
1.97 is not acceptable; or a maintained Ratatui renderer for stable 1.0 appears.
