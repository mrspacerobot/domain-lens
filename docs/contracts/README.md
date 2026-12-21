# Domain Lens contract examples

The examples in this directory document the data exchanged across Domain Lens boundaries. Values below are fixture-only placeholders, not live repository data. The exact wire names and representation remain subject to review before Rust types or JSON decoding are implemented.

## Review context (draft)

A review context identifies the worktree and the comparison being reviewed. `HEAD` is snapshot metadata and is intentionally not part of this context example; it can move without changing the selected review baseline.

```json
{
  "schema_version": 1,
  "context_id": "fixture-context-001",
  "repository": {
    "common_dir": "C:/fixture/domain-lens/.git"
  },
  "worktree": {
    "root": "C:/fixture/domain-lens",
    "branch": {
      "kind": "named",
      "name": "feature/example-review"
    }
  },
  "selected_target": "main",
  "resolved_baseline": "0123456789abcdef0123456789abcdef01234567"
}
```

`context_id` is an opaque identifier for this review context. Repository identity comes from the canonical shared Git directory; the worktree root and its named or detached branch state distinguish the checked-out workspace. `selected_target` records the explicitly chosen comparison ref, and `resolved_baseline` records the merge-base commit held fixed for this review. The version belongs to the review-context document family; it is independent of the flow payload's version.

This shape is a documentation draft. Before implementation, review whether the branch state should use a tagged named/detached representation and whether the target and baseline fields need stronger identifier types. A detached worktree has `"branch": { "kind": "detached" }`; its current `HEAD` still belongs to snapshot metadata.
