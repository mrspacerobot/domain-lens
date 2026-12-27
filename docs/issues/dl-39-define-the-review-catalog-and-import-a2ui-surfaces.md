# DL-39: Define the review catalog and import A2UI surfaces

Status: published as [#39](https://github.com/mrspacerobot/domain-lens/issues/39); implementation has not started.
Milestone: M4 | Suggested size: M | Type: implementation
Depends on: [DL-22](dl-22-validate-flow-documents-and-adapt-the-original-fixture.md), [DL-36](dl-36-add-systems-flow-and-code-zoom-levels-to-the-viewer.md), [DL-38](dl-38-prototype-an-a2ui-review-surface-in-the-terminal.md)
Spec: [SPEC.md](../../SPEC.md), sections 4, 6, 9.

## Outcome

Let the agent compose the review from Domain Lens components without being able to hide a change.

## Mockup

Drawn, not a running app. The acceptance criteria win where they differ.

SystemMap, ReviewFlags, and ContractChanges in one surface:

![SystemMap, ReviewFlags, and ContractChanges in one surface, mockup](../mockups/zoom-1-systems.png)

## Scope

Likely areas: catalogs/review/, src/a2ui/, src/flow/validate.rs. These paths are proposed implementation locations, not a claim that those modules already exist. Keep the change within this issue; update the paths if the accepted architecture requires it.

## Acceptance criteria

- [ ] Publish a versioned catalog with SystemMap, FlowView, ContractChanges, ReviewFlags, CodeView, Column, and Text, including the instructions agents need.
- [ ] Accept a surface whose data model holds the flow document, and validate the envelope, the catalog components, and the flow document separately.
- [ ] Supply contract changes, file inventory, and freshness under /facts. Reject a surface that writes there.
- [ ] Keep zoom, contract changes, flags, files, and the editor reachable whatever the surface contains.
- [ ] Fall back to the default review when only the layout is invalid, and report the field that failed.
- [ ] Run opening code, zooming, and marking a flag locally. Emit asking the agent as an A2UI event that a host can deliver.

## Validation and evidence

- Import a full surface, a minimal one, one that omits flags and contract changes, one with an unknown component, and one that writes to /facts.
- Verify that a v1 fixture and a plain flow document still open in the default review.
- Report the tested commit/working-tree state, commands, observed results, and acceptance evidence. Clearly identify checks not run.

## Outside this issue

Arbitrary agent-defined components, remote catalogs, and running agent-supplied code.
