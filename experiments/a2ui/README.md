# A2UI prototype (DL-38)

An experiment, not part of the `domain-lens` binary. The decision it supports is
in [docs/decisions/a2ui.md](../../docs/decisions/a2ui.md) and the evidence in
[docs/validation/dl-38-a2ui.md](../../docs/validation/dl-38-a2ui.md). Needs
Rust 1.88 or newer (Ratatui 0.30).

```text
cargo test --locked
cargo run --locked -- surfaces/review.json 80 24 next mark down
```

The second command prints what Ratatui's test backend shows. It does not open
an interactive terminal; no keys are wired up.

| Path | Holds |
|---|---|
| `src/decode/` | Checks on agent input: envelope, data model, component tree, catalog |
| `src/resolve.rs` | Bindings, and the flag list pinned above the layout |
| `src/render.rs`, `src/host.rs` | Ratatui drawing; selection, scrolling and the local action |
| `src/safe_text.rs` | Agent text: cleaned, and drawable only with its `┆` mark |
| `catalog/review.json` | The three-component catalog |
| `surfaces/`, `captures/` | Hand-written surfaces and what they look like |
| `spec/` | Published schemas and conformance cases, with source and licence |
| `probes/` | The same surface fed to the published crates |

`probes/` is a separate package: `cd probes && cargo run --locked`. So is
`probes/libraries/`, which compares six other libraries; see its README.
