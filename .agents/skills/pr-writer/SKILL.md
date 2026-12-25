---
name: pr-writer
description:
  Write or revise a Ferrocup pull request title and description, with a scoped Conventional Commit
  title, evidence of before and after behavior, verification results, provenance notes and the AI
  disclosure.
---

# Writing a Ferrocup pull request

Use this skill before you open or update a PR, or when asked for a PR title. Writing a description
doesn't authorize you to push or open the PR. Do those only when the human asks.

## Title

`type(scope): subject`.

- **Types:** `build`, `chore`, `ci`, `docs`, `feat`, `fix`, `perf`, `refactor`, `revert`, `style`,
  `test`.
- **Scope:** the area the change is about, such as `agents` or `docs`. Use comma-separated scopes
  for independent areas: `docs(agents,skills): ...`.
- Add `!` before the colon only for a breaking change to something users depend on.
- The subject states what changes, not the file name:
  `docs(agents): say when a change needs a second review`.

CI checks the form of the title, with `.github/actions/check-title/check-title.sh`. A new type is
added there and here.

Base the title on the final diff against the base branch.

## Description

Fill in every section of `.github/pull_request_template.md`. In addition:

**Changes in behavior** start with the problem and an example captured by actually running the
change. Never write the output by hand:

````markdown
### Example

Command:

```bash
<the command you ran>
```

Before (at the base commit):

```text
...real output or error...
```

After (with this change):

```text
...real output...
```
````

Then explain the difference. Where the change follows what an upstream tool does, say what that tool
produces for the same input, found by running it, and name the test that records it.

**Performance changes** report before and after numbers measured the same way: same machine, same
command, several runs. State the command.

**Refactors** state what must stay identical, and how you compared it.

**Verification:** list the checks you ran (see `docs/agents/verification.md`). Say plainly which
checks you skipped and why.

**Provenance:** name any other project's source you read or copied from, with the file and its
license, as `docs/agents/provenance.md` requires. The source of a test case reduced from fetched
test input is the exception: it is not named. Write "None" if there is none.

**AI disclosure:** the exact model name and version, and the reasoning effort. If you don't know the
exact model or effort, say so; don't guess. For a change in a high-risk area, say who did the second
review.
