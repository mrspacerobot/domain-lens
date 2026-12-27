# DL-40: Let the agent flag where the developer should look

Status: published as [#40](https://github.com/mrspacerobot/domain-lens/issues/40); implementation has not started.
Milestone: M4 | Suggested size: M | Type: implementation
Depends on: [DL-36](dl-36-add-systems-flow-and-code-zoom-levels-to-the-viewer.md), [DL-39](dl-39-define-the-review-catalog-and-import-a2ui-surfaces.md)
Spec: [SPEC.md](../../SPEC.md), sections 1, 2, 4, 6, 9.

## Outcome

Direct the developer to the risky parts of a branch first, with a reason for each.

## Mockups

Drawn, not a running app. The acceptance criteria win where they differ.

Flags at the top of the review and on their systems:

![Flags at the top of the review and on their systems, mockup](../mockups/zoom-1-systems.png)

A flag's reason beside its source line:

![A flag's reason beside its source line, mockup](../mockups/zoom-3-code.png)

## Scope

Likely areas: src/model/, src/ui/flags.rs, src/review/flags.rs. These paths are proposed implementation locations, not a claim that those modules already exist. Keep the change within this issue; update the paths if the accepted architecture requires it.

## Acceptance criteria

- [ ] Define flags with a level of look first or check, a target component or changed file, an optional source range, a reason, a kind of risk, question, duplication, or pattern, and an origin of implementing agent or code review agent. Reject a flag without a reason or a valid target.
- [ ] Show open code review findings as flags from the review agent. Do not show findings that were fixed, and state when no code review was recorded.
- [ ] List flags at the top of the review, look first before check, and separate them from contract changes found by Domain Lens.
- [ ] Mark flagged systems, components, and source lines at every zoom level without relying on color alone.
- [ ] Open the source from a flag and show the reason as a read-only annotation. Provide a key for the next flag.
- [ ] Let the developer mark a flag as looked at. Keep that state across flow refreshes, and reopen the flag when its source changes.
- [ ] State that the agent raised no flags when there are none, without implying that the branch is safe.

## Validation and evidence

- Test flags on a changed component, an unchanged component, an unmapped file, and a deleted file.
- Generate a flow after a code review with one fixed and one open finding; verify that only the open one appears.
- Edit flagged source and verify that the flag reopens; save and verify that annotations never enter the file.
- Report the tested commit/working-tree state, commands, observed results, and acceptance evidence. Clearly identify checks not run.

## Outside this issue

Running the code review, finding duplication or pattern problems, risk scores, blocking a merge, automatic risk detection, and comment threads.
