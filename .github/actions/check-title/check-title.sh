#!/usr/bin/env bash
# Checks that $TITLE is a scoped Conventional Commit: `type(scope): subject`. AGENTS.md, "Commits and
# PRs", has the rule, and the pr-writer skill has the types.
set -euo pipefail

# So that a range such as a-z holds the same letters everywhere.
export LC_ALL=C

types='build|chore|ci|docs|feat|fix|perf|refactor|revert|style|test'
scope='[a-z0-9]+([_-][a-z0-9]+)*'
pattern="^($types)\($scope(, ?$scope)*\)!?: [^[:space:][:cntrl:]][^[:cntrl:]]*\$"

if [[ "${TITLE?}" =~ $pattern ]]; then
  exit 0
fi

# The title itself is not printed, because GitHub reads some of what a step prints as commands.
echo "::error title=Pull request title::Write the title as type(scope): subject, such as 'fix(text): count a tab as one column'."
echo "Types: ${types//|/, }"
echo "Scope: lowercase letters, digits, - and _. Separate several with commas: docs(agents,skills)"
echo "Put ! before the colon only for a breaking change to something users depend on."
exit 1
