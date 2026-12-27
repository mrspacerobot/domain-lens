# DL-37: Package Domain Lens as a Herdr plugin

Status: published as [#37](https://github.com/mrspacerobot/domain-lens/issues/37); implementation has not started.
Milestone: M5 | Suggested size: M | Type: implementation
Depends on: [DL-28](dl-28-refresh-disk-git-and-accepted-flows-without-losing-buffers.md), [DL-32](dl-32-validate-the-complete-workflow-inside-a-herdr-pane.md), [DL-36](dl-36-add-systems-flow-and-code-zoom-levels-to-the-viewer.md), [DL-40](dl-40-let-the-agent-flag-where-the-developer-should-look.md)
Spec: [SPEC.md](../../SPEC.md), sections 4, 5.

## Outcome

Open Domain Lens next to the agent from inside Herdr, on the correct worktree.

## Mockups

Drawn, not a running app. The acceptance criteria win where they differ.

Side pane beside the agent:

![Side pane beside the agent, mockup](../mockups/side-pane.png)

Full tab, with flags on the agent's sidebar row:

![Full tab, with flags on the agent's sidebar row, mockup](../mockups/zoom-1-systems.png)

## Scope

Likely areas: integrations/herdr/herdr-plugin.toml, integrations/herdr/, docs/. These paths are proposed implementation locations, not a claim that those modules already exist. Keep the change within this issue; update the paths if the accepted architecture requires it.

## Acceptance criteria

- [ ] Declare the plugin in herdr-plugin.toml with an action and panes for a side pane and a full tab. Set min_herdr_version to the oldest version actually tested.
- [ ] Open on the worktree of the focused pane, using the context Herdr passes to plugins. Show an explicit message when there is no Git worktree.
- [ ] Show the number of open flags and changed contracts, or an outdated or missing flow, on the agent's sidebar row.
- [ ] Deliver the review's ask-the-agent event by putting a reference to the selected component or flag into the agent's input, without submitting it.
- [ ] Keep the viewer fully usable without the plugin, and report a missing domain-lens executable clearly.

## Validation and evidence

- Link the plugin locally and run it with two agents in separate worktrees; verify that each opens its own review.
- Record the Herdr version and platform tested, and any behavior that differs by platform.
- Report the tested commit/working-tree state, commands, observed results, and acceptance evidence. Clearly identify checks not run.

## Outside this issue

Starting agents, generating flows automatically when an agent finishes, a review across all worktrees, and publishing to the Herdr marketplace.
