# Copies from the A2UI project

Unmodified copies from <https://github.com/a2ui-project/a2ui> at commit
`dcc9f1820f6daacb2b8cd78ef2aa630c7f517651` (2026-12-24), so that tests need no
network. Licence: Apache-2.0, in [LICENSE](LICENSE). The repository has no
`NOTICE` file.

| Here | Upstream |
|---|---|
| `v1_0/agent_to_renderer.json` | `specification/v1_0/json/agent_to_renderer.json` |
| `v1_0/common_types.json` | `specification/v1_0/json/common_types.json` |
| `v1_0/catalog_definition.json` | `specification/v1_0/json/catalog_definition.json` |
| `conformance/validator_v1_0.yaml` | `conformance/core/validator_v1_0.yaml` |
| `conformance/reserved_keys.yaml` | `conformance/core/reserved_keys.yaml` |

To update: copy the same files from a newer commit, record it here and run
`cargo test --locked`. A new upstream case fails the conformance test until it
is run or listed as skipped.
