# DL-35: Add systems to the flow format and keep their grouping

Status: published as [#35](https://github.com/mrspacerobot/domain-lens/issues/35); implementation has not started.
Milestone: M4 | Suggested size: M | Type: implementation
Depends on: [DL-02](dl-02-define-versioned-review-source-fact-and-flow-contracts.md), [DL-22](dl-22-validate-flow-documents-and-adapt-the-original-fixture.md)
Spec: [SPEC.md](../../SPEC.md), sections 2, 4, 6.

## Outcome

Give every component a system, so the viewer can show the product before its details.

## Mockup

Drawn, not a running app. The acceptance criteria win where they differ.

Systems level with components grouped into four systems:

![Systems level with components grouped into four systems, mockup](../mockups/zoom-1-systems.png)

## Scope

Likely areas: src/model/, src/flow/validate.rs, src/flow/systems.rs, docs/contracts/. These paths are proposed implementation locations, not a claim that those modules already exist. Keep the change within this issue; update the paths if the accepted architecture requires it.

## Acceptance criteria

- [ ] Add systems to schema version 2 with an ID, a label, and an internal or external kind; let each node reference one. If DL-02 has not started, define this there instead.
- [ ] Reject references to undefined systems. Show nodes without one as ungrouped.
- [ ] Let the agent suggest the grouping, and let the developer rename a system or move a component. Keep the correction for the repository, and do not let a later import overwrite it.
- [ ] Store corrections apart from cached flows, so cache cleanup does not remove them. Record the chosen location and format.
- [ ] Derive the data passed between systems from edges that cross a system boundary.
- [ ] Treat separate repositories and third-party services as external systems with no local source.

## Validation and evidence

- Import flows with one system, several systems, an external system, ungrouped nodes, and an undefined reference.
- Correct a grouping, import a newer flow, clear the cache, and verify that the correction remains.
- Report the tested commit/working-tree state, commands, observed results, and acceptance evidence. Clearly identify checks not run.

## Outside this issue

Analyzing several repositories in one review, nested systems, and drawing deployment infrastructure.
