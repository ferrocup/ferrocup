#!/bin/sh
# Runs a built `ferr` on the fixed set of Java files beside this script, and keeps what it says.
#
#     sh tools/release-run/run.sh <ferr> <folder>
#
# The folder must not be there. It gets three files for each command: `<name>.out` with standard
# output, `<name>.err` with standard error, and `<name>.code` with the exit code. In `files` is the
# copy of the set that the commands ran on, as the last of them left it.
#
# The script judges nothing, so a command that fails does not stop it. It runs in any POSIX shell:
# the one of a bare Alpine, and Git Bash on Windows.
set -eu
unset CDPATH

if [ "$#" -ne 2 ]; then
    echo "usage: run.sh <ferr> <folder>" >&2
    exit 2
fi
project=$(cd "$(dirname "$0")/project" && pwd)
# An assignment ends as the last command in it does, so with the `basename` in this one, a `cd` that
# fails would not stop the script.
folder=$(cd "$(dirname "$1")" && pwd)
ferr=$folder/$(basename "$1")
mkdir "$2"
out=$(cd "$2" && pwd)

cp -R "$project" "$out/files"
cd "$out/files"
# It makes the copy a root of its own, so no `.gitignore` file above it has a say.
mkdir .git

# record <name> <argument>...: runs `ferr` with the arguments, and keeps what it says under the name.
record() {
    name=$1
    shift
    code=0
    "$ferr" "$@" > "$out/$name.out" 2> "$out/$name.err" || code=$?
    echo "$code" > "$out/$name.code"
}

record version --version < /dev/null
record help --help < /dev/null
record licenses licenses < /dev/null

record config config java-8/Inventory.java < /dev/null
record config-left-out config java-25/Generated.java < /dev/null

for file in */*.java */*/*.java; do
    mkdir -p "$out/alone/$(dirname "$file")"
    record "alone/$file" fmt --stdin-filepath "$file" < "$file"
done

record check fmt --check < /dev/null
record format fmt < /dev/null
record check-formatted fmt --check < /dev/null
