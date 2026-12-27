# DL-36: Add systems, flow, and code zoom levels to the viewer

Status: published as [#36](https://github.com/mrspacerobot/domain-lens/issues/36); implementation has not started.
Milestone: M4 | Suggested size: M | Type: implementation
Depends on: [DL-12](dl-12-build-the-flow-viewer-and-source-navigation.md), [DL-13](dl-13-connect-changed-file-navigation-and-staged-detail-to-the-viewer.md), [DL-34](dl-34-compare-declared-contracts-between-the-baseline-and-current-source.md), [DL-35](dl-35-add-systems-to-the-flow-format-and-keep-their-grouping.md)
Spec: [SPEC.md](../../SPEC.md), sections 1, 2, 9.

## Outcome

Open a review on the systems view and zoom in to the flow and the code.

## Mockups

Drawn, not a running app. The acceptance criteria win where they differ.

Level 1, systems:

![Level 1, systems, mockup](../mockups/zoom-1-systems.png)

Level 2, flow:

![Level 2, flow, mockup](../mockups/zoom-2-flow.png)

Level 3, code:

![Level 3, code, mockup](../mockups/zoom-3-code.png)

## Scope

Likely areas: src/ui/systems.rs, src/ui/contracts.rs, src/ui/layout.rs, src/review/selection.rs. These paths are proposed implementation locations, not a claim that those modules already exist. Keep the change within this issue; update the paths if the accepted architecture requires it.

## Acceptance criteria

- [ ] Open on systems when the flow has them, and on the flow otherwise. Zoom with the keyboard and the mouse, and keep the selection between levels.
- [ ] Show changed component counts per system and the types passed between systems, with SEND and RETURN in words.
- [ ] Mark a system that only uses a changed contract differently from one with changed code. Do not rely on color alone.
- [ ] Show the contract change list beside the systems and flow levels, with baseline and current types. Selecting an entry opens its code.
- [ ] Keep the flow visible beside the source on the code level. Reduce the contract list to a count that opens on request.
- [ ] Keep all three levels and the contract list usable at 80x24 and in a side pane.
- [ ] Apply the existing unsaved-edit guards when zooming would change the open file.

## Validation and evidence

- Run a fixture with a changed return type that crosses a system boundary and an unchanged user of a changed type.
- Repeat keyboard and mouse passes at 140x40 and 80x24, including resizing on each level.
- Report the tested commit/working-tree state, commands, observed results, and acceptance evidence. Clearly identify checks not run.

## Outside this issue

Free-form graph layout, more than three levels, and editing the grouping beyond what DL-35 defines.
