# DL-38: Prototype an A2UI review surface in the terminal

Status: published as [#38](https://github.com/mrspacerobot/domain-lens/issues/38); implementation has not started.
Milestone: M0 | Suggested size: S | Type: feasibility experiment
Depends on: [DL-01](dl-01-bootstrap-the-rust-workspace-and-repeatable-windows-checks.md), [DL-02](dl-02-define-versioned-review-source-fact-and-flow-contracts.md)
Spec: [SPEC.md](../../SPEC.md), sections 6, 8.

## Outcome

Decide how Domain Lens renders A2UI before the import format depends on it.

## Scope

Likely areas: experiments/a2ui/, docs/decisions/. These paths are proposed implementation locations, not a claim that those modules already exist. Keep the change within this issue; update the paths if the accepted architecture requires it.

## Acceptance criteria

- [ ] Pin an A2UI protocol version and validate a hand-written surface against its published schemas.
- [ ] Render Column, Text, and one custom component with a data binding in Ratatui, and return one local action.
- [ ] Compare a small renderer for the review catalog with adopting or patching the a2ui crate. On 2026-12-28, crate 0.3.1 read bindings as path and call, while the 1.0 specification uses @path and @call; check whether that has changed.
- [ ] Show a readable message for an unknown component, a missing child, and an unsupported version.
- [ ] Record the decision, its maintenance cost, and which parts of the protocol are out of scope.

## Validation and evidence

- Run the applicable cases from the A2UI conformance suite and list those skipped.
- Render at 80x24 and 140x40.
- Report the tested commit/working-tree state, commands, observed results, and acceptance evidence. Clearly identify checks not run.

## Outside this issue

The full review catalog, streaming transports, and web or phone renderers.
