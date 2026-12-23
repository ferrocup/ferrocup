# Verification: which checks to run, and when

Pick checks based on what the diff touches. Don't re-run everything after every small edit.

Add a row here in the change that adds a new kind of check.

## Checks

| You changed                | Run                                                                                             |
| -------------------------- | ----------------------------------------------------------------------------------------------- |
| Markdown                   | Read the result back, and check that every relative link and anchor you added or moved resolves |
| A hook in `.claude/hooks/` | `bash -n` on the script, then pipe it a sample tool call as JSON and read what it prints        |
| `.claude/settings.json`    | Parse it as JSON, and read the permission lists back                                            |

## Rules

- **Reuse a passing result** until something it depends on changes. Making a commit doesn't
  invalidate it.
- **Read the output; don't just check the exit code.**
- **Say what you checked.** In your summary, list exactly which checks you ran and how, and which
  you skipped.
- **Check each commit, not just the last one,** when a branch has more than one. Every commit must
  stand alone (see AGENTS.md, "Commits and PRs").
