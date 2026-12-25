#!/usr/bin/env bash
# PreToolUse hook (Edit|Write|MultiEdit|NotebookEdit).
# Blocks edits to lock files, license files, generated code, build output, installed packages and
# the prototypes in ref/, and asks before edits to deny.toml, lint config, the rules for npm
# packages, the toolchain pins and Claude Code's own settings and hooks. A guard may be here before
# the file it guards exists, and before AGENTS.md has a rule for it (AGENTS.md, "Commits and PRs").
# Add a generated file here in the change that adds its generator, unless it is in a src/generated/
# folder.
set -euo pipefail

input="$(cat)"

if command -v jq >/dev/null 2>&1; then
  file="$(printf '%s' "$input" | jq -r '.tool_input.file_path // .tool_input.notebook_path // empty')"
elif command -v python3 >/dev/null 2>&1; then
  file="$(printf '%s' "$input" | python3 -c 'import json,sys; t=json.load(sys.stdin).get("tool_input",{}); print(t.get("file_path") or t.get("notebook_path") or "")')"
else
  echo "protect-files: neither jq nor python3 found; skipping checks" >&2
  exit 0
fi

[ -z "$file" ] && exit 0

root="${CLAUDE_PROJECT_DIR:-$PWD}"
file="${file//\\//}"   # normalize Windows separators
root="${root//\\//}"
rel="${file#"$root"/}"

# A file in a worktree is judged by its path inside that worktree.
case "$rel" in
  .claude/worktrees/*/*)
    rel="${rel#.claude/worktrees/}"
    rel="${rel#*/}" ;;
esac

decide() { # $1 = deny|ask, $2 = reason (no double quotes)
  printf '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"%s","permissionDecisionReason":"%s"}}\n' "$1" "$2"
  exit 0
}

case "$rel" in
  ref/*)
    decide deny "ref/ holds the earlier prototypes, for reference only. Nothing there is edited." ;;
  Cargo.lock | */Cargo.lock)
    decide deny "Cargo.lock is generated. Change it with cargo (cargo add, cargo update) after asking the human." ;;
  pnpm-lock.yaml | */pnpm-lock.yaml)
    decide deny "pnpm-lock.yaml is generated. Change it with pnpm after asking the human." ;;
  LICENSE-* | NOTICE)
    decide deny "License and notice files are never edited by agents." ;;
  target/* | */target/* | node_modules/* | */node_modules/* | .git/*)
    decide deny "Build output, installed packages and git internals are not edited." ;;
  src/generated/* | */src/generated/*)
    decide deny "A generated file. Change what it is made from, and run its generator." ;;
  deny.toml | tools/*/deny.toml | clippy.toml | tools/*/clippy.toml)
    decide ask "Dependency checks and lint config. Ask the human first." ;;
  pnpm-workspace.yaml | */pnpm-workspace.yaml)
    decide ask "The rules for which npm packages may be installed. Ask the human first." ;;
  rust-toolchain.toml | tools/*/rust-toolchain.toml)
    decide ask "This moves the Rust toolchain pin. Ask the human first." ;;
  .claude/settings.local.json)
    exit 0 ;; # personal overrides, gitignored (CLAUDE.md)
  .claude/*)
    decide ask "Claude Code settings and hooks. CLAUDE.md says not to loosen them without the human." ;;
esac

exit 0
