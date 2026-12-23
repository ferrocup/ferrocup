@AGENTS.md

## Claude Code specifics

The instructions above are the source of truth. This section only covers Claude Code features.

- **Settings:** `.claude/settings.json` holds the shared permissions and hooks. Do not edit it to
  loosen permissions. Personal overrides go in `.claude/settings.local.json`, which is gitignored.
- **Hooks:**
  - `.claude/hooks/protect-files.sh` blocks edits to files agents never edit, and asks before edits
    to guardrail files and to `.claude/`. The script has the list.
  - `.claude/hooks/format-file.sh` runs `rustfmt` on each `.rs` file you edit. Expect a file to be
    reformatted right after you edit it. If you read it again, work from the formatted version.
  - If a hook blocks or questions an edit, do not route around it (shell redirection, `sed -i`,
    writing a copy). Ask the human.
- **Subagents:** use one for read-only exploration, and for the second review of a high-risk change.
  Give a reviewer the diff, not your conclusion, and never run it on a weaker model than the one
  that wrote the change.
- **Plan mode:** use it when the design is open or the task needs an "Ask first" decision. A task
  that follows a written plan needs none, high-risk or not.
- **Skills:** the repo's skills live in `.agents/skills/`, so every agent tool can share them. Read
  the matching `SKILL.md` yourself when a task fits the table in AGENTS.md; don't wait for it to be
  loaded for you.
