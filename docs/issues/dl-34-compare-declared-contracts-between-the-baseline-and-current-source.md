# DL-34: Compare declared contracts between the baseline and current source

Status: published as [#34](https://github.com/mrspacerobot/domain-lens/issues/34); implementation has not started.
Milestone: M3 | Suggested size: M | Type: implementation
Depends on: [DL-11](dl-11-load-baseline-current-staged-and-deleted-file-representations.md), [DL-17](dl-17-extract-rust-declarations-and-candidate-call-sites.md), [DL-18](dl-18-extract-java-declarations-and-candidate-call-sites.md), [DL-19](dl-19-expand-analysis-into-relevant-unchanged-source.md)
Spec: [SPEC.md](../../SPEC.md), sections 2, 4, 9.

## Outcome

Show what changed in declared types, before and after, without relying on the agent's reading.

## Mockup

Drawn, not a running app. The acceptance criteria win where they differ.

Systems level with the list of type changes on the right:

![Systems level with the list of type changes on the right, mockup](../mockups/zoom-1-systems.png)

## Scope

Likely areas: src/analysis/contracts.rs, src/model/, fixtures/contracts/. These paths are proposed implementation locations, not a claim that those modules already exist. Keep the change within this issue; update the paths if the accepted architecture requires it.

## Acceptance criteria

- [ ] Extract facts from the fixed review baseline and the current files with the same analyzer options, then compare them by stable symbol identity.
- [ ] Report changed parameters, return types, and declared fields with both versions. Report new and removed declarations separately.
- [ ] Cover fields of Rust structs and enums and of Java classes and records. DL-17 and DL-18 extract them.
- [ ] List declarations whose body changed while the contract stayed the same.
- [ ] List unchanged components that appear to use a changed contract, based on candidate call sites and type references. Label them as needing a check, not as broken.
- [ ] Report files and languages that could not be compared instead of treating them as unchanged.

## Validation and evidence

- Compare results with hand-checked Rust and Java fixtures: a changed return type, a changed parameter, an added field, a body-only edit, a removed method, a rename, and an overload.
- Verify that a formatting-only or comment-only change produces no contract change.
- Report the tested commit/working-tree state, commands, observed results, and acceptance evidence. Clearly identify checks not run.

## Outside this issue

Detecting changes of meaning under the same type, compiler-backed type inference, and judging whether a change is breaking.
