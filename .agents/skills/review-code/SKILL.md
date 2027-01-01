---
name: review-code
description: Review a diff, branch or pull request the way the owner does, and answer the owner's review comments. Use when asked for a code review, before opening a pull request, or when addressing review comments.
---

# Reviewing code

Read the repository's review rules in AGENTS.md first: they say what blocks a merge there. Projects use different languages, so judge each file by the conventions of its own language and project, never by those of another. Bugs come first. If a bug review such as `/code-review` has already run, use its findings instead of repeating it, then ask the questions below.

Skip what the repository's checks already enforce, such as formatting and size limits.

## Questions to ask

1. **Can I read it?** Would a developer who is new to this language follow it at a glance? Look for ternaries, packed one-liners and unclear names.
2. **Why is this hardcoded?** Look for magic strings, lists in code, and a value that must be changed in two places.
3. **Do we have to maintain this?** Is there a library or platform feature for it? Where does a new dependency come from?
4. **Do we use it?** Look for unused fields, early abstractions, and tests that prove nothing.
5. **What if there are more, or none?** Look at empty input and at how the next entry gets added.
6. **Do the tests cover it?** Name the change that would slip through.
7. **How does it run?** When is something fetched, cached, updated or cleaned up, and who notices when it fails?
8. **Is this how it is done in this language and project?** If not, show the usual way. Explain syntax that a newcomer to the language would not know.

## Reporting

- Order findings by severity: what blocks the merge, what must be fixed, then remarks.
- Each finding names the input or order of events, what happens, and what should happen. If you cannot construct one, ask it as a question.
- Say plainly when something is fine. Do not invent findings.
- A reviewer never merges.

## Answering the owner's comments

- A question gets an answer first. Change code only if the answer shows it should change, or the owner asked. "Just answer" means no changes.
- "Fix", "pls check" or "address" on another reviewer's comment means: check whether it is right, fix it if so, and say why if not.
- Look for the same problem elsewhere in the change and fix it there too.
- When a comment states a general preference, such as "no magic strings", add the rule to AGENTS.md in the same pull request, and a lint for it if one exists.
- Reply on each thread with the commit, what changed and the test that covers it. Update the pull request description to match.
