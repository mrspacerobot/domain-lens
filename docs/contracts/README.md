# Domain Lens contracts

These are the data exchanged across Domain Lens boundaries, defined in `src/model/`, `src/flow/` and `src/review/`. Values in the examples are fixture placeholders, not live repository data. Each example file is decoded by a test, so it cannot drift from the types silently.

The tool produces review contexts and stored selections. Nothing else here is produced by a running tool yet: no analyzer, importer or viewer exists. The Python demo (`prototypes/`, `examples/`, `example-flow.json`) is **not** evidence that Domain Lens can analyse Python. Analyzer support is planned for Rust and Java only.

## Document families

| Family | Version | Written by | Type | Example |
|---|---|---|---|---|
| Review context | 1 | Tool | `model::review::ReviewContext` | [review-context.json](examples/review-context.json) |
| Stored selection | 1 | Tool | `review::Selection` | [selection.json](examples/selection.json) |
| Source facts | 1 | Analyzer | `model::facts::FactDocument` | [facts.json](examples/facts.json) |
| Flow (A2UI data model) | 2 | Agent | `model::flow::FlowDocument` | [flow-v2.json](examples/flow-v2.json) |
| Accepted revision | 1 | Tool | `model::revision::AcceptedRevision` | [accepted-revision.json](examples/accepted-revision.json) |
| Legacy demo flow | 1 | Existing file, read only | `flow::compat::adapt_v1` | [example-flow.json](../../example-flow.json) |

`SnapshotRef` and `FileState` are parts of documents and have no version of their own; see [file-states.json](examples/file-states.json).

## Policies for every family

**Versions.** Each family carries `schema_version` and numbers it separately. Exactly one version is accepted. `model::decode` checks it before the rest of the shape, so a newer document reports, for example, `unsupported flow document version 3 (supported: 2)`. Adding, removing or changing a field or an enum value needs a new version, because older readers reject what they do not know. Versions start to bind when DL-02 is merged.

**Unknown fields** are rejected in every family. For the agent-written flow this also blocks a `facts` key, which the spec reserves for the tool, and any attempt to supply identity, revision or freshness. Unknown enum values and duplicate keys are rejected too.

**Optional fields** and the lists that default to empty may be absent or `null`, which mean the same. Every other field is required.

**Tagged states** name their case in `kind`, `state` or `status`. Nothing is guessed from which fields happen to be present, except a flow node's location (below), whose shape the spec's example fixes.

**Known limit.** The JSON decoder also accepts a nested object written as an array of its field values in declaration order. All value checks still apply and nothing extra can be added, but producers must write objects; this form is not part of the contract.

## Coordinates, newlines and paths

- Source ranges are `{ "path", "line_start", "line_end" }`: **one-based, inclusive** lines of the file, never display rows. Deleted-line annotations are not lines. Parser byte offsets and screen columns need explicit conversion.
- A line ends at LF. CRLF is one line break and the CR is not line content. A lone CR does not end a line. A UTF-8 BOM is not part of line 1's text. A final newline does not start another line.
- Raw bytes are identified by `content_id`, separately from any normalized editor text. BOM, newline style and final-newline metadata are **not** modelled yet; DL-07 adds them. Until then, mixed newlines and unsupported encodings are to be treated as read-only.
- Portable paths are repository-relative, `/`-separated UTF-8. Absolute, drive, UNC, backslash, `:`, empty, `.` and `..` segments are rejected on every host. This is a lexical check: symlink and worktree containment are checked against the filesystem later.
- `repository.common_dir` and `worktree.root` are the tool's canonical absolute directories in host spelling. They are not portable paths and are only checked to be non-blank.

## Review context

| Field | Meaning |
|---|---|
| `context_id` | Opaque ID of this review context. |
| `repository.common_dir` | Canonical shared Git directory: repository identity. |
| `worktree.root` | Canonical worktree root. |
| `worktree.branch` | `{"kind":"named","name":…}` or `{"kind":"detached"}`. |
| `selected_target` | The comparison ref the developer chose. |
| `resolved_baseline` | Merge-base commit held fixed for the review; 40 or 64 lowercase hex digits. |

### Context ID

`context_id` is **opaque to consumers**: compare it for equality and pass it back, but do not parse it or derive it. The tool builds it so that separate processes agree: the lowercase hex SHA-256 of these fields in order, each preceded by its byte length as an 8-byte big-endian integer:

1. `domain-lens context v1`
2. `repository.common_dir`
3. `worktree.root`
4. `named` or `detached`
5. the branch name, empty when detached
6. `selected_target`
7. `resolved_baseline`

The length prefixes keep different field lists from producing the same input. Changing the target or baseline changes the ID; moving `HEAD` does not. The fixture values in the examples are placeholders, not real digests.

`HEAD` is not in the context: it moves without changing the baseline, so it belongs to the snapshot. A snapshot reference is `{ "context_id", "snapshot_id" }`. Holding one does not mean it is current. What a snapshot captured (index, inventory, fingerprints, tool options) is DL-15's manifest.

## Stored selection

The developer's chosen target and the baseline fixed for it, so that the viewer and a later command agree across processes. It is a preference, not cache: cache cleanup must not remove it.

- **Location:** `<state>/selections/<key>.json`, where `<state>` is `$XDG_STATE_HOME/domain-lens`, or `~/.local/state/domain-lens` when that variable is unset, empty or not absolute.
- **Key:** SHA-256, encoded as for the context ID, of `domain-lens selection v1`, `repository.common_dir`, `worktree.root`, `named`, and the branch name. Branch names never appear in file names.
- **Fields:** `schema_version`, `repository`, `worktree`, `selected_target`, `resolved_baseline`, shaped as in the review context. There is no `context_id`; it is derived.
- **Identity check:** `repository` and `worktree` must equal the current ones. Otherwise the file is reported and left alone, which catches a copied or renamed file and a key collision. A moved repository or worktree has a new key, so it simply has no selection.
- **Writing:** a temporary file in the same directory, synced, then renamed over the target. A temporary name that is taken is skipped, never removed. The directory is then synced on a best-effort basis: the save has happened once the rename has. Files are created with mode `0600` and new directories with `0700`. There is no lock: of two writers, the last rename wins.
- **Unreadable files:** malformed, unsupported-version or mismatched files are never overwritten, not even by `--reset-base`. The developer moves or deletes them.
- **Detached `HEAD`:** nothing is stored.

The baseline changes only on `--reset-base` or when a different target string is given (`main` and `refs/heads/main` count as different). A stored baseline that no longer exists, or is not an ancestor of `HEAD`, requires a reset. A different merge base is reported and not adopted.

## File states

One `FileState` keeps four representations: `base`, `head`, `index`, `worktree`. Unsaved editor text is not one of them.

- `base`, `head`, `worktree`: `{"state":"absent"}`, `{"state":"present","file":…}` or `{"state":"unreadable","path":…,"reason":…}`.
- `index`: the same three, or `{"state":"conflicted","ancestor","ours","theirs"}`, each of which is one of the three above. At least one side of a conflict exists.
- A `file` is `{ "path", "content_id", "mode", "content" }`. `mode` is `regular`, `executable`, `symlink` or `submodule`; `content` is `text`, `binary`, `unsupported_encoding` or `not_examined`. The last claims nothing: it is used for a submodule, which has no content of its own, and for content too large to look at. A producer must use one ID scheme for all four.
- `content_id` identifies content **as Git stores it**. For a `base`, `head` or `index` file it is the object ID. For a `worktree` file it is the ID of the bytes Git would store, after line ending conversion and configured clean filters, so equal IDs do not mean equal bytes on disk. `content` describes the bytes that were read: on disk for `worktree`, the stored object otherwise. A submodule or nested repository has its checked-out commit, followed by `-dirty` when its own files have changes.
- The inventory does not examine content over 8 MiB.
- An unreadable file exists but its content could not be read. It has no `content_id`, mode or content kind, and a non-blank reason. Nothing can be concluded about whether it changed.
- The file exists in at least one representation.

| Situation | How it reads |
|---|---|
| Staged plus unstaged | `index` differs from `head`, and `worktree` differs from `index`. |
| Changes cancel out | `worktree` equals `base` while `head` or `index` differs. |
| Deletion | Present in `base`, absent in `worktree`. |
| Rename | The representations carry different `path` values. A path can be the base path of one entry and the current path of another, such as a new file at the old path of a renamed one, so looking a path up can find two entries. |
| Conflict | `index` is `conflicted`. |
| Cannot be read | That representation is `unreadable`. |
| Untracked | `index` absent and `worktree` present or unreadable. An intent-to-add entry reads this way, since nothing of it is staged. |

A path is `{"kind":"portable","path":…}` or `{"kind":"unrepresentable","display","raw_hex","reason"}` with reason `not_utf8` or `not_portable`. The reason must agree with the bytes: `not_utf8` bytes are not valid UTF-8, and `not_portable` bytes are UTF-8 that is not a portable path. `InventoryPath::from_bytes` picks the case from Git's bytes. An unrepresentable path stays in the inventory but cannot be linked from a flow or flag. `display` is lossy and must never be used to open a file; `raw_hex` holds Git's bytes.

## Source facts

`snapshot`, `side` (`baseline` or `current`), `analyzer` (`name`, `version`) and `files`. Only the analyzer writes this; agents read it.

Each file has `path`, `coverage`, `language` (`rust`, `java` or `null`), `package` (Java only: `name`, `range`), `declarations`, `imports` (`path` as written, `range`) and `call_sites`.

**Coverage** is `analyzed`, or `partial`, `unsupported`, `failed` or `skipped` with a required `reason`. It says what the analyzer did. Whether a flow shows the path (graph coverage) is a separate question: an unmapped changed path is one in the inventory that no node links to, and it is derived, not stored.

A file's facts must agree with the file. Every declaration, import, package and call-site range, and every caller, is in that file; declarations and callers are in its `language`; `package` needs `java`. Candidates and resolved targets may be elsewhere. `analyzed` and `partial` need a language. `unsupported`, `skipped` and `failed` carry no declarations, imports, package or call sites; a `failed` file got nothing usable, so an analyzer that recovered some facts reports `partial` instead. Every reason, and `resolved_by`, is non-blank.

**Declarations** are `symbol`, `range` and `detail`. A range starts at the declaration's first token, including attributes, annotations and modifiers, excludes doc comments, and ends at its last token. `symbol.path` is the range's path.

| `detail.kind` | Other fields |
|---|---|
| `function` | `callable` |
| `method` | `receiver` (Rust text such as `&mut self`, else `null`), `callable` |
| `constructor` | `type_parameters`, `parameters` |
| `struct` | `type_parameters`, `fields` |
| `enum` | `type_parameters`, `supertypes`, `variants` (`name`, `fields`), `fields` (Java enum fields) |
| `record` | `type_parameters`, `supertypes`, `components`, `fields` (other body fields) |
| `class` | `type_parameters`, `supertypes`, `fields` |
| `trait` | `type_parameters`, `supertypes` |
| `interface` | `type_parameters`, `supertypes`, `fields` (constants) |
| `implementation` | `blocks` (`range`, `type_parameters`), `trait_name` |

- `blocks` lists every `impl` block that shares the symbol, at least one, in source order, each with its own generic parameters and `where` predicates. A block may start on the line where the previous one ends, but not earlier. The declaration's `range` is the first block's. A changed bound on any block is therefore visible.
- `callable` is `type_parameters` (each generic parameter and `where` predicate as written), `parameters` (`name`, `declared_type`; a Rust receiver is not a parameter) and `return_type`.
- `fields` entries are `name` and `declared_type`; tuple fields are named `"0"`, `"1"`, …. Java `static` fields are listed with the others.
- `supertypes` is `extends` and `implements`, as written and unresolved. Java class: superclass and interfaces. Java record and enum: `implements`. Java interface and Rust trait: parents in `extends`.
- A **type** is `{"status":"declared","text":…}` (written in source, including Java `void`), `{"status":"language_implicit","text":…}` (a return type the language fixes, such as Rust `()`) or `{"status":"unknown","reason":…}`. `text` and `reason` are non-blank. A type is never inferred from a name.

Not carried: modifiers and visibility, annotations and attributes, `throws` clauses, Rust associated types and constants, type aliases, `const`/`static` items, modules and Java annotation types. A record's implicit constructor and accessors are not declared, so they are not listed.

**Calls.** `call_sites` are syntax: `range` (the line of the called name), `caller` (symbol or `null`), `callee`, `candidates` and `resolved`. `callee` is the called expression up to its argument list, with whitespace removed and argument lists inside a receiver chain written `()`, for example `seen.stream().filter`. `candidates` are declarations whose name matches; they prove nothing about the target, overload or dynamic dispatch. `resolved` stays `null` unless something stronger than parsing established the target, and then names it in `resolved_by`.

### Symbol identity

A symbol is `{ language, path, scope, kind, name, signature }`. It never contains line numbers.

- `scope` lists enclosing declarations, outermost first. The file's own module and Java package are not repeated: `path` covers them. Segments are type, trait or module names; a Rust inherent `impl` contributes the self type as written (`SnowGauge`), a trait `impl` contributes `<SnowGauge as Measure>`.
- `kind` equals the declaration's `detail.kind`.
- `name` is the declared name. An implementation is named after its `impl` segment: `SnowGauge` or `<SnowGauge as Measure>`.
- `signature` is **always present** for Java methods and constructors: the declared parameter types as written, in order, comma-separated in parentheses, without names, `final` or annotations, with no space beside `<>,[]` and single spaces elsewhere, for example `(Map<String,Integer>,String...)` or `()`. It is **always `null`** for everything else, including all Rust symbols. It never depends on which siblings exist. Decoding checks this for every symbol, including callers, candidates and resolved targets.

The same unchanged declaration keeps the same symbol. Renames and moves do not. Several inherent `impl` blocks for one type in one file share one implementation symbol: list it once, with every block in `blocks`. If any other two declarations collide (for example `cfg` alternatives), the analyzer marks the file `partial` and says so.

**Matching for DL-34** (to be implemented there): match on the full symbol first. Then pair leftovers that are equal apart from `signature` when exactly one remains on each side, and report that as a changed parameter list. Otherwise report removed plus added.

## Flow document, version 2

This is the `dataModel` of an A2UI surface (SPEC section 6). The A2UI envelope, components and catalog are DL-38 and DL-39. The agent writes all of it. Computed contract changes (DL-34) and the developer's "looked at" marker are not part of any payload.

| Object | Fields |
|---|---|
| document | `schema_version`, `generation_context`, `flags`, `flows` |
| flow | `id`, `label`, `systems` (defaults to empty), `nodes`, `edges` |
| system | `id`, `label`, `kind` (`internal`, `external`) |
| node | `id`, `label`, `role?` (`component`), `system?`, `source?`, `external?` |
| edge | `from`, `to`, `kind` (`request`, `call`, `return`), `interface?`, `inputs?`, `output?`, `confidence`, `evidence` (defaults to empty), `data?` |
| flag | `id`, `level`, `kind`, `origin`, `flow?`, `node?`, `path?`, `source?`, `reason` |

IDs are non-blank strings. Node IDs are unique within their flow, and edge endpoints use that scope. **A system ID names one system across the whole document**: flows that share it mean the same system, with the same label and kind; it does not repeat within one flow. A node without `system` is ungrouped and must still be shown.

**Node location.** Exactly one of:

| JSON | Meaning |
|---|---|
| `source` with `path`, `symbol`, `line_start`, `line_end` | Local source. |
| `source` with `path`, `symbol` only | Symbol-only link, as in version 1. |
| `"external": true`, no `source` | External component. |
| neither | Unavailable. Not a claim that it is external. |

**Edges.** Direction is `from` to `to`. `inputs` is a list of `{name, type}`; absent means unknown, `[]` means none. `output` is `{type}`; absent means unknown. A type is the declared text, or the string `unknown`; blank text is rejected. `confidence` is `evidenced`, `inferred` or `unknown`; `evidenced` requires at least one evidence range. It remains the agent's source-backed claim, not proof of runtime behaviour. `data` is version 1 free text and is never read as a type.

**Flags.** `level` is `look_first` or `check`; `kind` is `risk`, `question`, `duplication` or `pattern`; `origin` is `implementing_agent` or `code_review_agent`. A flag needs `node`, `path` or both. `flow` qualifies `node` and is not allowed without it; it is needed when the node ID occurs in more than one flow. `reason` is non-blank.

## Accepted revision

Only the tool writes this. The agent payload is its `flow` field and can supply none of the others.

| Field | Meaning |
|---|---|
| `revision_id` | Opaque ID of this revision. |
| `expected` | `{"kind":"first_publication"}` or `{"kind":"existing","revision_id":…}`: what had to be current. |
| `context` | The authoritative review context. |
| `snapshot` | `snapshot_id` and `head`; its context is `context`. |
| `inventory` | Every changed path as file states. |
| `producer` | `harness?`, `agent?`: provenance only, never a cache key. |
| `accepted_at_unix_seconds` | Time of acceptance. |
| `flow` | The accepted flow document. |

Freshness (`missing`, `current`, `stale`, `incomplete`, `unknown`) is `model::revision::Freshness`. Only tool checks establish `current`, so it appears in no document.

## Legacy version 1

`adapt_v1` wraps the graph as one flow with ID `legacy-v1`, labelled with the file's description. Node IDs, labels, edge direction, kind and `data` text are preserved. Sources become symbol-only links; a `null` source becomes unavailable. There are no ranges, systems, roles, interfaces, inputs or outputs; confidence is `unknown`, evidence is empty, freshness is unknown and there is no generation context. The result is not a version 2 document and cannot be accepted as one.

## What decoding checks, and what DL-22 must check

Decoding checks what one value knows about itself: version, required fields, known enum values, non-blank IDs and reasons, commit ID shape, ranges, portable paths, path bytes against their reason, a file that exists somewhere, a conflict with at least one side, non-blank types and reasons, evidence for `evidenced`, a flag's target, a node's location, a symbol's signature, a declaration's kind, path and first block, and one file's facts against its path, language and coverage.

**Left to DL-22** and not implemented here:

- duplicate flow, node, system (within a flow) and flag IDs;
- conflicting label or kind for one system ID across flows;
- edge endpoints missing from their flow, and nodes naming an undefined system;
- flag targets: unknown flow or node, a node ID ambiguous without `flow`, a `path` that is not in the review;
- a flag whose `path` and `source.path` differ, or whose `source` lies in a different file than its node;
- `generation_context` against the active context, `expected` against the current revision, and snapshot consistency;
- that files and lines exist, and that paths stay inside the worktree, including through symlinks.
