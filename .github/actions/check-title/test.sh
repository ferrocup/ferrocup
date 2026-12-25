#!/usr/bin/env bash
# Tests check-title.sh.
# shellcheck disable=SC2016 # Some titles hold text that a shell would read as a command.
set -euo pipefail

script="$(dirname "$0")/check-title.sh"
failures=0

expect() { # $1 = accepted|refused, $2 = title
  local result=refused
  if TITLE="$2" bash "$script" >/dev/null; then result=accepted; fi
  if [ "$result" != "$1" ]; then
    printf 'should be %s: %q\n' "$1" "$2"
    failures=$((failures + 1))
  fi
}

expect accepted 'feat(text): add offsets and ranges'
expect accepted 'docs(agents,skills): say when a change needs a second review'
expect accepted 'docs(agents, skills): say when a change needs a second review'
expect accepted 'fix(java-lexer)!: read a text block'
expect accepted 'fix(java_lexer): read é and `code`'
expect accepted 'test(cli): $(false) "quoted" (#12)'

expect refused ''
expect refused 'add offsets and ranges'
expect refused 'feat: add offsets and ranges'
expect refused 'feat(): add offsets and ranges'
expect refused 'feature(text): add offsets and ranges'
expect refused 'Feat(text): add offsets and ranges'
expect refused 'feat(Text): add offsets and ranges'
expect refused 'feat(text,): add offsets and ranges'
expect refused 'feat (text): add offsets and ranges'
expect refused 'feat(text) add offsets and ranges'
expect refused 'feat(text):add offsets and ranges'
expect refused 'feat(text): '
expect refused 'feat(text):  add offsets and ranges'
expect refused 'feat(text)!!: add offsets and ranges'
expect refused 'WIP feat(text): add offsets and ranges'
expect refused $'WIP\nfeat(text): add offsets and ranges'
expect refused $'feat(text): add offsets\n::warning::and ranges'

# Nothing in a title is run.
folder="$(mktemp -d)"
trap 'rm -f "$folder/ran"; rmdir "$folder"' EXIT
for title in "x; touch $folder/ran" "\$(touch $folder/ran)" "\`touch $folder/ran\`"; do
  expect refused "$title"
  if [ -e "$folder/ran" ]; then
    printf 'was run: %q\n' "$title"
    rm "$folder/ran"
    failures=$((failures + 1))
  fi
done

if [ "$failures" -gt 0 ]; then
  exit 1
fi
echo "check-title: every title was judged as expected"
