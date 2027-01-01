# DL-38 validation: A2UI review surface prototype

Date: 2026-12-28. Linux 7.4.0-6-cachyos, cargo and rustc 1.100.1.

**Tested revision:** `21557a5` (branch `issue-38-a2ui-prototype`), clean
working tree. This document and the decision were committed afterwards and
change no code.

Decision: [a2ui.md](../decisions/a2ui.md), proposed.

## Sources

| Source | Version |
|---|---|
| [a2ui-project/a2ui](https://github.com/a2ui-project/a2ui) (specification, schemas, conformance) | `dcc9f1820f6daacb2b8cd78ef2aa630c7f517651`, 2026-12-24 |
| Crates `a2ui`, `a2ui-base`, `a2ui-tui` | 0.3.1 (published 2026-06-18, built from `347c97f`) |
| [Liangdi/a2ui](https://github.com/Liangdi/a2ui) | `97391988e41052240c36c27442912420903f13a8`, 2026-07-05 |
| Crates `a2ui-types`, `a2ui-validation`, `a2ui-core` | 0.3.0 (2026-11-22; vendored upstream `5ff1b05`) |
| [applegrew/a2ui-rs](https://github.com/applegrew/a2ui-rs) | `c9ebbb929637768b9c14e3cf98c8af6dfdc8ae0c`, 2026-11-23 |

Release dates came from the crates.io API. A search there for `a2ui` showed
`a2ui` and `a2ui-tui` as the only results describing a Ratatui renderer.

The other libraries were read from their published `.crate` files, downloaded
on 2026-12-28: `a2ui-runtime` 0.5.2, `a2ui-engine` 0.1.0, `a2ui-rs` 0.5.0,
`rho-a2ui` 0.3.0, `ag-ui-a2ui` 1.0.0 and `agent86-ui` 1.5.0. Each was the
newest release that day. Repository age and contributors of `a2ui-rs` came
from the GitHub API, its owner count from crates.io.

## Commands and results

All exited 0 at the tested revision.

In `experiments/a2ui/`:

| Command | Result |
|---|---|
| `cargo fmt --check` | clean |
| `cargo test --locked` | 53 passed, 0 failed: conformance 2, hostile 17, marked 3, render 9, review findings 16, schema 6 |
| `cargo clippy --locked --all-targets -- -D warnings` | clean |
| `unshare -rn cargo test --locked --offline` | 53 passed |

In `probes/`: `cargo fmt --check`, clippy as above and `cargo run --locked`.
In `probes/libraries/`: `cargo fmt --check`, `cargo clippy --locked --release
-- -D warnings`, `cargo build --release --locked`, then
`ulimit -c 0 -v 6000000; target/release/a2ui-library-probes`.

In the repository root: `cargo fmt --check`, `cargo check --locked`,
`cargo test --locked` (85 passed), `cargo clippy --locked --all-targets -- -D
warnings`, `cargo run --locked -- --help`, and `git diff --check ab325fd HEAD`
(a `.gitattributes` exempts the patch file, whose trailing spaces are part of
the diff format).

## Review findings

An independent review of the prototype at `2c96198` reported eight defects.
`tests/review_findings.rs` was run before the fixes: all 11 tests failed (the
two scrolling tests against a `scroll_by` that did nothing). After the fixes all
pass.

| Finding | Test |
|---|---|
| Parser errors could draw lines of their own | `a_data_error_cannot_draw_lines_of_its_own`, `every_wrapped_line_of_a_notice_is_marked`, `a_flag_reason_is_marked_as_agent_text` |
| Wrong type for `components` or `catalogId` hid the flags | `a_wrong_type_in_the_layout_fields_keeps_the_flags` |
| Long paths lost the file name and lines | `a_long_path_keeps_its_file_name_and_lines` |
| Content below the window was unreachable | `the_end_of_a_long_flag_can_be_reached`, `scrolling_is_clamped_and_works_without_flags` |
| A flag's flow was dropped | `a_flag_names_its_flow` |
| Unreadable data keys passed the `/facts` check | `keys_that_cannot_be_read_reject_the_surface` |
| Problems past 50 vanish | not fixed: code the decision drops |
| Catalog named per component is refused | not fixed: code the decision drops |

The flag placement rule is covered by
`the_flag_list_is_above_the_layout_and_shown_once` and
`a_rejected_surface_still_says_the_flags_are_unavailable`.

### Second review

A review of those fixes reported three more defects. Their tests were run
before the fixes, with `ReviewState::input` given a screen size that nothing
read yet, and failed:

| Finding | Test | Failure before the fix |
|---|---|---|
| `mark` marks a flag that is off screen | `mark_first_brings_a_hidden_flag_into_view` | header said a flag was looked at |
| A long ID pushes out the file or flow | `long_ids_do_not_push_out_the_file_or_the_flow` | flow and path missing |
| Agent text drawn unmarked | the three tests in `tests/marked.rs` | unmarked rows in a valid surface, a layout problem and an unknown catalog |

`a_flag_being_read_is_marked_at_once` guards the other side of the first rule
and passed before and after. A flag counts as on screen when the lines that
name it (level, component, flow, file, source) all are, or when the screen holds
nothing but that flag, as while reading a long reason.

`tests/marked.rs` fills agent fields with `Ω`, which the tool never writes, at
widths 30, 80 and 200, and fails on any row holding one without `┆` before it.

### Where agent text reaches the screen

The view holds agent text only as `AgentText`, which has no `Display` and no
accessor: `AgentText::marked`, which adds `┆`, is how it is drawn. (`{:?}` still
prints it, and the decoder's raw strings exist before the view is built.)

| Path | Drawn as |
|---|---|
| `Text` component, literal or bound (string, number, boolean) | marked block |
| Flag reason | marked block |
| Flag node ID, flow ID, file path, source path and lines | one labelled, marked line each |
| Component IDs, type names, property and reserved key names, child IDs, in notices | marked line under the host sentence |
| Binding paths, in notices | marked line |
| Catalog ID (surface or component), version value | marked line |
| serde and decoder messages (message shape, data model, unreadable keys, duplicate flag ID) | marked line |

Never drawn: surface ID, metadata, generation context, flag IDs, flow, system,
node and edge labels, except where a binding shows one as a `Text` block. The
header holds only counts. Message kinds, property names and limits in host
sentences are constants of the program. Command-line errors quote only the
developer's own arguments. A new library's error messages would need to enter as
`AgentText`; the prototype uses none.

### Pull request review

The review of the published branch (PR #45) reported two defects. Both tests
failed before the fixes; the captures did not change.

| Finding | Test |
|---|---|
| The text export printed an extra blank after a wide character, which moved the border | `wide_characters_keep_every_row_at_the_screen_width` |
| `mark` worked on a screen too narrow to show the flag | `mark_needs_columns_to_show_which_flag_it_is` |

The body now needs 18 columns inside its border for `mark`, a 20-column screen:
the widest field label, the agent mark and one wide character. The test refuses
0, 2, 3 and 19 columns and accepts 20.

## Library probes

`probes/libraries/`, our catalog with `SystemMap` added, every check on. "ok"
means accepted, "no" rejected with a message.

| Input | own | `a2ui-rs` | runtime | rho | engine | agent86 | ag-ui |
|---|---|---|---|---|---|---|---|
| SPEC section 6 | no (no `SystemMap` here) | ok | ok | ok | ok | ok | ok |
| Versions 0.9, 7.0 | no | no | no | no | no | no | no |
| Version `v1.0` | no | no | no | no | **ok** | no | no |
| Old `path` binding | no | no | no | no | no | no | **ok** |
| Unknown component, cycles, duplicate ID | no | no | no | no | no | no | no |
| Missing child | no | no | no | no | no | no | **ok** |
| Depth 51 | no | no | no | no | **ok** | no | no |
| Depth 5000 | no | no | no | no | no | no | no |
| Shared children 4^20 | no | no | no | ok | **no result, 20 s** | **abort** | ok |
| Templates 2000³ | no (data) | no | no | ok | ok | **abort** | ok |
| 2 MiB text | no | ok | no | ok | ok | ok | ok |
| `@accessibility` | ok | ok | **no** | ok | ok | ok | ok |
| Old bare `accessibility` | no | ok | ok | ok | no | ok | ok |
| Catalog named per component | **no** | ok | **no** | ok | ok | ok | ok |
| Escape in a type name | no | no, raw in message | no | no | no, raw in message | no | no |
| Line breaks in a key | no | no, raw in message | no | no | no, raw in message | no | ok |
| `components` is a string | no | no | no | no | no | no | no |
| Lone surrogate key | no | no | no | no | no | no | no |
| 200,000-deep JSON | no | no | no | no | no | no | no |
| `/facts`; flags bound elsewhere | no | ok | ok | ok | ok | ok | ok |

"ok" for rho, ag-ui and engine on expanding input means the message was
accepted; the probe did not resolve their trees.

Through the adapter, `a2ui-rs` gives the renderer the same texts and flag
position as our decoder for the hand-written surface. Binding to nothing gives
empty text, binding to a list gives its JSON, and a child listed twice appears
twice.

Schema revision was found by comparing each crate's wire schemas with every
upstream revision (`jq -S`). `a2ui-rs` builds its schemas in code: its
`common_types_schema()` and `agent_to_renderer_schema()`, with descriptions,
titles and comments removed, have no differences from upstream `dcc9f18`.

## Acceptance criteria

### Pin a version and validate a hand-written surface

1.0, commit above. `tests/schema.rs` validates
[surfaces/review.json](../../experiments/a2ui/surfaces/review.json) against the
published envelope with each component held to our catalog, composed as
upstream's `run_tests.py` does, and validates the catalog against
`catalog_definition.json`. The validator is the `jsonschema` crate 0.68.0, not
upstream's `ajv`.

The schemas accept a cycle, a missing child, a duplicate ID, a `facts` key and
flags bound to another path; a test records this. Code has to catch them.

SPEC section 6: the envelope validates; only the undefined `SystemMap` fails
against our catalog (details in the decision).

### Column, Text, a bound custom component, one local action

`ReviewFlags` bound with `{"@path": "/flags"}`, and `Text` bound to
`/flows/0/label`. `ReviewState::input` returns
`Action::MarkLookedAt(FlagId)`; nothing changes until the host applies it
(`marking_returns_an_action_the_host_applies`). The action is built into the
component. It is not an A2UI `action` property, function or event.

### Readable messages

| Input | Host sentence | Marked lines under it |
|---|---|---|
| Unknown component | `Unknown component, not shown.` | type `SystemMap`, component `map` |
| Missing child | `A component names a child that does not exist.` | component `root`, child `gone` |
| Version 0.9 | `Unsupported A2UI version; Domain Lens reads 1.0 only.` | version `"0.9"` |

Other hostile input, in `tests/hostile.rs`:

| Input | Result |
|---|---|
| Self and two-step cycles | "contains itself", not expanded |
| Duplicate component ID | layout dropped, flags still listed |
| Exponential shared children | each component shown once |
| Depth 50 / 51 / 499 | accepted / refused / refused |
| 501 components; over 1 MiB | refused |
| 200,000-deep JSON | error, no stack overflow |
| Binding to nothing, a list, a relative path | message; a number shows as text |
| Control, escape, bidirectional and zero-width characters | replaced with `�` before drawing |
| `facts` in the data model, also escaped | surface rejected |
| `updateDataModel` to `/facts` | refused: only `createSurface` is read |
| Layout without, orphaning or misbinding the flags | list at the top regardless |
| Invalid, old-version or missing data | "flags unavailable", never "no flags" |

`/facts` and flag hiding, at this scale: the data model is decoded into
`FlowDocument`, which has no `facts` field; the host alone owns the looked-at
state and the header; `ReviewFlags` accepts only `/flags`; and the list is
always first, above the layout.

### Comparison of the options

Run with `probes/` on the same surface:

| | `a2ui-base` 0.3.1 | `a2ui-validation` 0.3.0 | `a2ui-core` 0.3.0 |
|---|---|---|---|
| Surface as written | loads | accepts | accepts |
| Draft `v1.0` with `path` | loads | rejects | rejects the version |
| Version `0.9` | loads | rejects | rejects the version |
| Unknown component | loads, no diagnostic | rejects (`oneOf` message) | rejects |
| Missing child | diagnostic | accepts | accepts |
| Cycle | diagnostic | accepts | accepts |
| Control characters | loads | accepts | accepts |

Binding resolution in `a2ui-base`: `{"@path":"/label"}` is a parse error,
`{"path":"/label"}` resolves.

Trials done by hand outside the repository:

- **Published renderer:** adding `a2ui` 0.3.1 fails in the build script of
  `ratatui-image` 11.1.0: `Failed to find chafa via pkg-config`.
- **Fork:** [fork-trial.patch](../../experiments/a2ui/probes/fork-trial.patch)
  drops that default feature and renames the two keys and the version string
  in the code paths tried. It builds, draws the `Text` binding and shows
  `ReviewFlags (unknown)`. `a2ui-base`'s own tests go from 136 passed to 134
  passed, 2 failed; both failing tests still send the old `path` spelling. No
  custom component was written for it, and the patch is not complete.
- **Fork, hostile input** at 80×12, basic catalog: a self-cycle and a
  5,000-deep chain abort with a stack overflow. Validation, if the host turns it
  on and reads it, reports `SelfReference` and `GlobalDepthExceeded`. Twenty
  levels of four shared children report nothing and draw nothing within 30 s.
  Escape characters did not appear in the buffer.
- **Schema crates against current upstream:** with the current
  `validator_v1_0.yaml`, basic catalog and schemas copied over theirs,
  `a2ui-core`'s and `a2ui-validation`'s tests still pass. Their harness reports
  `ran 2 core validation messages, skipped 49`, before and after, so this says
  little about conformance.

Dependency counts are unique crates from `cargo tree -e normal`, excluding the
measuring package (and `domain-lens` for ours).

### Decision, maintenance cost, out of scope

In [a2ui.md](../decisions/a2ui.md).

## Conformance cases

`tests/conformance.rs` runs two suites from `conformance/core/`. It uses our
envelope check, component graph, binding syntax and reserved-key rule, not the
review catalog, since the cases bring their own. The harness, not the
prototype, merges `updateComponents`. A case passes if "some problem was
reported" matches "an error is expected"; error codes and paths are not
compared, so a case could pass for another reason.

- `validator_v1_0.yaml`: **23 of 50 run**, 26 steps; one `updateDataModel` step
  inside a run case is skipped.
- `reserved_keys.yaml`: **6 of 10 run**.

Skipped from `validator_v1_0.yaml` (27):

| Reason | Cases (`test_v10_` omitted) |
|---|---|
| Needs a case-specific catalog schema (11) | `test_custom_catalog_1_0`; `unknown_component_type`; `unknown_component_property`; `topology_structured_array_item_dangling_child_error`; `topology_component_id_array_` `dangling_reference_error`, `child_reachable`, `partial_dangling_reference_error`, `circular_reference_error`; `validate_at_prefixed_component_envelope_mixins`; `validate_at_checks_on_non_checkable_component_error`; `validate_component_envelope_conflict_at_and_bare_error` |
| List templates (4) | `topology_template_child_reachable`; `topology_template_dangling_reference_error`; `child_list_template_missing_path_error`; `child_list_template_rejects_at_path_error` |
| Functions (8) | `unknown_nested_function`; `function_argument_schema_mismatch_error`; `nested_function_calls_` `within_global_depth`, `at_global_depth_limit`, `past_global_depth_error`; `agent_only_function_` `in_binding_error`, `in_action_error`, `cross_catalog_and_nested_error` |
| `updateDataModel` (3) | `invalid_json_pointer_path_error`; `update_data_model_invalid_path_error`; `data_model_nesting_depth_limit_exceeded_error` |
| **Gap** (1) | `validate_component_metadata_invalid_extension_key_error` |

Skipped from `reserved_keys.yaml` (4): `test_reserved_at_call_valid` and
`_index` (functions); `test_escaped_doubled_at_unescaping` and
`_metadata_unescaping` (need a processor that unescapes literal keys).

Other suites were not run. `message_processor_v1_0`, `data_model`,
`data_deletion`, `data_model_pointers`, `data_context`, `node_resolution`,
`actions`, `functions`, `expressions`, `index_function`, `error_responses`,
`multi_catalog`, `composition_constraints`, `accessibility`, `catalog`,
`rpc_functions`, `agent_function_routing`, `url_security_policy`,
`validation_result`, the schema-only suites, the v0.8 and v0.9 suites and the
agent-side suites target features outside this subset. They were judged by
suite, not case by case; some cases in `data_model_pointers` or
`composition_constraints` may become applicable with DL-39.

## Not checked

- No interactive terminal: no event loop, key or mouse input, real terminal
  emulator or Herdr pane. All screens come from Ratatui's test backend.
- Colour and contrast; only bold and reverse video are used.
- Screen reader behaviour.
- Performance and memory near the limits, beyond the tests finishing quickly.
- Fuzzing.
- Transitive dependency licences and security advisories.
- macOS and Windows; Rust 1.88 and 1.97 themselves (only 1.100.1 was used).
- The second round of fixes and the library evaluation have not been reviewed
  again.
- `a2ui-rs`: its own tests and our conformance subset were not run against it,
  and its relaxed validation rules were not tried.

## Screens

`tests/render.rs` compares these with the files in `experiments/a2ui/captures/`.

### The hand-written surface, 80x24

```text
Domain Lens · flags: 1 look first, 1 check, 0 looked at
┌ surface from the agent ──────────────────────────────────────────────────────┐
│REVIEW FLAGS                                                                  │
│LOOK FIRST · risk · raised by the code review agent                           │
│    file      ┆ examples/ski_flow.py                                          │
│    source    ┆ examples/ski_flow.py:14-14                                    │
│    ┆ The resort name reaches the gateway without a check that it is one we   │
│    ┆ serve.                                                                  │
│CHECK · question · raised by the implementing agent                           │
│    component ┆ service                                                       │
│    source    ┆ examples/ski_flow.py:22-22                                    │
│    ┆ fetch returns a plain int. If a gateway switched to inches, nothing here│
│    ┆ would fail.                                                             │
│                                                                              │
│┆ How a ski report request reads the snowfall.                                │
│                                                                              │
│↑ The review flags are listed at the top.                                     │
│                                                                              │
│┆ Ski report request                                                          │
│                                                                              │
│                                                                              │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
up/down: scroll · next/previous: choose a flag · mark: looked at
```

### The hand-written surface, 140x40

```text
Domain Lens · flags: 1 look first, 1 check, 0 looked at
┌ surface from the agent ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│REVIEW FLAGS                                                                                                                              │
│LOOK FIRST · risk · raised by the code review agent                                                                                       │
│    file      ┆ examples/ski_flow.py                                                                                                      │
│    source    ┆ examples/ski_flow.py:14-14                                                                                                │
│    ┆ The resort name reaches the gateway without a check that it is one we serve.                                                        │
│CHECK · question · raised by the implementing agent                                                                                       │
│    component ┆ service                                                                                                                   │
│    source    ┆ examples/ski_flow.py:22-22                                                                                                │
│    ┆ fetch returns a plain int. If a gateway switched to inches, nothing here would fail.                                                │
│                                                                                                                                          │
│┆ How a ski report request reads the snowfall.                                                                                            │
│                                                                                                                                          │
│↑ The review flags are listed at the top.                                                                                                 │
│                                                                                                                                          │
│┆ Ski report request                                                                                                                      │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
up/down: scroll · next/previous: choose a flag · mark: looked at
```

### Unknown component, missing child, empty binding, 80x24

```text
Domain Lens · flags: 1 look first, 1 check, 0 looked at · problems: 3
┌ surface from the agent ──────────────────────────────────────────────────────┐
│REVIEW FLAGS                                                                  │
│LOOK FIRST · risk · raised by the code review agent                           │
│    file      ┆ examples/ski_flow.py                                          │
│    source    ┆ examples/ski_flow.py:14-14                                    │
│    ┆ The resort name reaches the gateway without a check that it is one we   │
│    ┆ serve.                                                                  │
│CHECK · question · raised by the implementing agent                           │
│    component ┆ service                                                       │
│    source    ┆ examples/ski_flow.py:22-22                                    │
│    ┆ fetch returns a plain int. If a gateway switched to inches, nothing here│
│    ┆ would fail.                                                             │
│                                                                              │
│┆ This layout has mistakes. The flags survive them.                           │
│                                                                              │
│! Unknown component, not shown.                                               │
│!   type ┆ SystemMap                                                          │
│!   component ┆ map                                                           │
│                                                                              │
│! A component names a child that does not exist.                              │
│!   component ┆ root                                                          │
└──────────────────────────────────────────────────────────────────────────────┘
up/down: scroll · next/previous: choose a flag · mark: looked at
```

### Unknown component, missing child, empty binding, 140x40

```text
Domain Lens · flags: 1 look first, 1 check, 0 looked at · problems: 3
┌ surface from the agent ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│REVIEW FLAGS                                                                                                                              │
│LOOK FIRST · risk · raised by the code review agent                                                                                       │
│    file      ┆ examples/ski_flow.py                                                                                                      │
│    source    ┆ examples/ski_flow.py:14-14                                                                                                │
│    ┆ The resort name reaches the gateway without a check that it is one we serve.                                                        │
│CHECK · question · raised by the implementing agent                                                                                       │
│    component ┆ service                                                                                                                   │
│    source    ┆ examples/ski_flow.py:22-22                                                                                                │
│    ┆ fetch returns a plain int. If a gateway switched to inches, nothing here would fail.                                                │
│                                                                                                                                          │
│┆ This layout has mistakes. The flags survive them.                                                                                       │
│                                                                                                                                          │
│! Unknown component, not shown.                                                                                                           │
│!   type ┆ SystemMap                                                                                                                      │
│!   component ┆ map                                                                                                                       │
│                                                                                                                                          │
│! A component names a child that does not exist.                                                                                          │
│!   component ┆ root                                                                                                                      │
│!   child ┆ gone                                                                                                                          │
│                                                                                                                                          │
│! Nothing is at a bound path.                                                                                                             │
│!   component ┆ unit                                                                                                                      │
│!   path ┆ /flows/0/owner                                                                                                                 │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
up/down: scroll · next/previous: choose a flag · mark: looked at
```

### Unsupported version, 80x24

```text
Domain Lens · flags unavailable · problems: 1
┌ surface from the agent ──────────────────────────────────────────────────────┐
│REVIEW FLAGS                                                                  │
│  Unavailable. This does not mean there are none.                             │
│                                                                              │
│! Unsupported A2UI version; Domain Lens reads 1.0 only.                       │
│!   version ┆ "0.9"                                                           │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
│                                                                              │
└──────────────────────────────────────────────────────────────────────────────┘
up/down: scroll · next/previous: choose a flag · mark: looked at
```

### Unsupported version, 140x40

```text
Domain Lens · flags unavailable · problems: 1
┌ surface from the agent ──────────────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│REVIEW FLAGS                                                                                                                              │
│  Unavailable. This does not mean there are none.                                                                                         │
│                                                                                                                                          │
│! Unsupported A2UI version; Domain Lens reads 1.0 only.                                                                                   │
│!   version ┆ "0.9"                                                                                                                       │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
│                                                                                                                                          │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
up/down: scroll · next/previous: choose a flag · mark: looked at
```
