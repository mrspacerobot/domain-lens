---
name: write-code
description: How code, tests, commits and pull requests should be written. Use before writing or changing code, and when briefing another agent to do so.
---

# Writing code

The repository's own AGENTS.md or CLAUDE.md wins where it differs, above all on size limits.

Projects use different languages. Write each one the way its own community does, and never carry habits over from another. If there is a file for the language here, read it too: [Rust](rust.md). Otherwise follow the repository's linter and the language's official style guide.

Code is good when a developer who is new to the language can follow it on the first read.

## Readable first

- One function, one job, one level of detail. If you need "and" to describe it, split it. If a block wants a comment as a label, make it a function with that name.
- Plain statements over clever expressions. No ternaries, and no chain that unwraps, maps and falls back in one line. Give each step a name.
- Handle the failure first and return early, so the main path stays unindented.
- Names say what, comments say why. No abbreviations. When something is renamed, rename its folder, tests and types too.
- More than three parameters usually means a missing type.
- When a size limit is hit, extract and name. Never raise the limit or silence the check.

## Nothing typed in twice

- No magic strings or numbers. What code compares, sorts or looks up by is an enum, a typed ID or a constant, in one place.
- Typed values, in tests too: a date is built from numbers, not parsed from text.
- Lists and settings that will grow belong in data or configuration, not in code. Ask how the next entry gets added, and what fails if someone forgets.
- Parts likely to be swapped, such as a model, a server or storage, sit behind one interface.
- Parse outside input once, at the edge, into a type that cannot hold a bad value.

## Do not build what exists or is not needed

- Look for a maintained library or a platform feature before writing general-purpose code. Say what you found.
- A new dependency needs the owner's approval: name it, its licence, and why, in the pull request.
- Search the repository before writing a helper. The second copy is the moment to extract.
- Leave out fields, options and layers nobody uses yet.

## Tests

- Write the failing test first. A bug fix starts by reproducing the bug.
- Every rule has a test that fails when the rule breaks. Cover the empty, missing, malformed, repeated and out-of-order cases, not only the normal one.
- Every test earns its place. Drop one that only repeats the code.
- Use fixtures and small builders for test data.
- No test depends on the real clock, network, locale or a model.

## Handing over

- One issue, one branch, one pull request, small enough to review in one sitting. Commit subjects are imperative and end with the issue number, such as `Add streak rules (#4)`.
- Fill in the repository's pull request template. A change to the interface shows screenshots of the running app, not mockups.
- Report checks as they went, including failed and skipped ones.
- If a decision changed, change the rule or document in the same pull request.
- Stop at an open pull request. Only the owner merges.
