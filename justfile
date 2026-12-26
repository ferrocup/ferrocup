# The recipes that check Ferrocup. `just` alone runs every default check. `just --list` lists the
# recipes. They need a POSIX shell: on Windows, run them from Git Bash.

# Every warning of rustc, Clippy and rustdoc is an error.
export CARGO_BUILD_WARNINGS := "deny"

# Run every default check
check: check-format lint test docs dependencies test-title (check-tools "nightly") (check-tools "stable") check-generated

# Install what the checks need from npm, as pnpm-lock.yaml has it
setup:
    pnpm install --frozen-lockfile

# Format Rust with rustfmt, and Markdown, JSON, YAML and TOML with oxfmt
format:
    cargo fmt --all
    cd tools/nightly && cargo fmt
    cd tools/stable && cargo fmt
    pnpm exec oxfmt --disable-nested-config

# Check the format, and change nothing
check-format:
    cargo fmt --all --check
    pnpm exec oxfmt --disable-nested-config --check

# Check types, and run Clippy
lint:
    cargo clippy --workspace --all-targets --locked

# Run the tests
test:
    cargo test --workspace --locked

# Build the documentation of the crates
docs:
    cargo doc --workspace --no-deps --locked

# Check the licenses and the sources of the dependencies
dependencies:
    cargo deny --locked check bans licenses sources

# Test the check of a pull request's title
test-title:
    bash .github/actions/check-title/test.sh

# Check the dependencies for security advisories, which needs the network
advisories:
    cargo deny --locked check advisories
    cd tools/nightly && cargo deny --locked check advisories
    cd tools/stable && cargo deny --locked check advisories

# Each line runs in the folder of the workspace, so that rustup picks the toolchain pinned there.
# `cargo fmt` has no `--all`, which would format the crates of the main workspace too.

# Run the default checks on Rust of one workspace under tools/, stable or nightly
check-tools workspace:
    cd tools/{{ workspace }} && cargo fmt --check
    cd tools/{{ workspace }} && cargo clippy --workspace --all-targets --locked
    cd tools/{{ workspace }} && cargo test --workspace --locked
    cd tools/{{ workspace }} && cargo doc --workspace --no-deps --locked
    cd tools/{{ workspace }} && cargo deny --locked check bans licenses sources

# cargo-fuzz has no `--locked`, so the lock file is checked first.

# Run one fuzz target, which needs cargo-fuzz, for 30 seconds or the number given
fuzz target seconds="30":
    cd tools/nightly && cargo metadata --locked --format-version 1 > /dev/null
    cd tools/nightly && cargo fuzz run --fuzz-dir fuzz --debug-assertions {{ target }} -- -max_total_time={{ seconds }}

# Write the generated code again, after a change to what it is made from
generate:
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_grammar
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_unicode

# Check that the generated code is up to date, and change nothing
check-generated:
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_grammar -- --check
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_unicode -- --check

# The versions at which each hand-written input is compared with javac. An input may have more.
compared_versions := "8 11 17 21 25 27"

# Each JDK is found as GitHub's Java setup action leaves it: `JAVA_HOME_21_X64` or
# `JAVA_HOME_21_ARM64` holds the folder of the JDK for Java 21. `tools/jdks.txt` has the builds.

# Compare Ferrocup with the javac of each version on the hand-written inputs, which needs JDKs
javac: javac-answers
    #!/bin/sh
    set -eu
    inputs=crates/ferrocup_java_parser/tests/javac
    status=0
    count=0
    for fresh in target/javac/recorded/*.txt; do
        name=$(basename "$fresh" .txt)
        # An input that is gone may have left a file from an earlier run.
        [ -e "$inputs/$name.java" ] || continue
        count=$((count + 1))
        diff -u "$inputs/$name.txt" "$fresh" || status=1
    done
    for recorded in "$inputs"/*.txt; do
        if [ ! -e "${recorded%.txt}.java" ]; then
            echo "$recorded has no input" >&2
            status=1
        fi
    done
    echo "$count inputs were compared with their recorded answers"
    # A run that compared nothing has not passed.
    [ "$count" -gt 0 ] || exit 1
    [ "$status" -eq 0 ] || exit 1
    # The recorded answers are javac's, so the default test compares Ferrocup with javac.
    cargo test --locked --package ferrocup_java_parser --test comparison -- --nocapture

# Compare Ferrocup with the javac of each version on the corpus, and on its files with a token changed
javac-corpus:
    #!/bin/sh
    set -eu
    # It fetches nothing that is there, and refuses files that are not what the list of projects names.
    (cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_corpus)
    export FERROCUP_CORPUS="$PWD/target/corpus"

    # One test, which the default tests skip.
    run_test() {
        cargo test --locked --package ferrocup_java_parser --test comparison \
            -- --ignored --exact --nocapture "corpus::$1" > "$FERROCUP_JAVAC_OUTPUT/result" ||
            { cat "$FERROCUP_JAVAC_OUTPUT/result"; exit 1; }
        cat "$FERROCUP_JAVAC_OUTPUT/result"
        # A test that was renamed would compare nothing, and pass.
        grep -q "1 passed" "$FERROCUP_JAVAC_OUTPUT/result"
    }

    # An earlier run's answers would stand in for a JDK that is not run, so they go first.
    export FERROCUP_JAVAC_OUTPUT="$PWD/target/javac/corpus"
    mkdir -p "$FERROCUP_JAVAC_OUTPUT"
    rm -f "$FERROCUP_JAVAC_OUTPUT"/answers-*
    for version in {{ compared_versions }}; do
        "{{ just_executable() }}" run-javac "$version" "$FERROCUP_CORPUS" \
            "$FERROCUP_CORPUS/files.txt" "$FERROCUP_JAVAC_OUTPUT/answers-$version"
    done
    run_test every_file_of_the_corpus_is_read_as_the_javac_of_each_version_reads_it

    export FERROCUP_JAVAC_OUTPUT="$PWD/target/javac/broken"
    mkdir -p "$FERROCUP_JAVAC_OUTPUT"
    rm -f "$FERROCUP_JAVAC_OUTPUT"/answers-* "$FERROCUP_JAVAC_OUTPUT"/files-*
    run_test a_broken_file_is_made_from_every_file_of_the_corpus
    for version in {{ compared_versions }}; do
        "{{ just_executable() }}" run-javac "$version" "$FERROCUP_JAVAC_OUTPUT/$version" \
            "$FERROCUP_JAVAC_OUTPUT/files-$version.txt" "$FERROCUP_JAVAC_OUTPUT/answers-$version"
    done
    run_test every_broken_file_is_read_as_the_javac_of_each_version_reads_it

# Record what javac gives for each input, and at more versions for one, as in `name "15 16"`
record-javac input="" versions="": (javac-answers input versions)
    #!/bin/sh
    set -eu
    inputs=crates/ferrocup_java_parser/tests/javac
    for input in "$inputs"/*.java; do
        name=$(basename "$input" .java)
        cp "target/javac/recorded/$name.txt" "$inputs/$name.txt"
    done

# Each version's own javac reads the inputs, and target/javac/recorded gets one file for each input.
[private]
javac-answers input="" versions="":
    #!/bin/sh
    set -eu
    inputs=crates/ferrocup_java_parser/tests/javac
    out=target/javac
    mkdir -p "$out/recorded"
    for input in "$inputs"/*.java; do
        : > "$out/recorded/$(basename "$input" .java).txt"
    done
    if [ -n "{{ input }}" ] && [ ! -e "$inputs/{{ input }}.java" ]; then
        echo "$inputs/{{ input }}.java does not exist" >&2
        exit 1
    fi
    for version in {{ compared_versions }} {{ versions }}; do
        if ! grep -q "^$version " tools/jdks.txt; then
            echo "tools/jdks.txt has no JDK for Java $version" >&2
            exit 1
        fi
    done
    while read -r version build; do
        case $version in "" | "#"*) continue ;; esac
        list=$out/inputs-$version
        : > "$list"
        for input in "$inputs"/*.java; do
            name=$(basename "$input" .java)
            wanted=" {{ compared_versions }} "
            [ "$name" != "{{ input }}" ] || wanted="${wanted}{{ versions }} "
            case $wanted in
            *" $version "*) ;;
            *) grep -qsx "V $version" "$inputs/$name.txt" || continue ;;
            esac
            echo "$name.java" >> "$list"
        done
        [ -s "$list" ] || continue
        "{{ just_executable() }}" run-javac "$version" "$inputs" "$list" "$out/answers-$version"
        # The records of the JDK and of the version stand before those of each input.
        awk -v out="$out/recorded/" '
            NR <= 2 { head = head $0 "\n"; next }
            /^F / { file = $3; sub(/java$/, "txt", file); printf "%s", head >> (out file) }
            { print >> (out file) }
        ' "$out/answers-$version"
        echo "Java $version: $(wc -l < "$list" | tr -d ' ') inputs"
    done < tools/jdks.txt

# The JDK's own javac reads the files of a list, which are in a folder, and the answers go to a file.
[private]
run-javac version folder list answers:
    #!/bin/sh
    set -eu
    version={{ version }}
    build=$(sed -n "s/^$version //p" tools/jdks.txt)
    jdk=${JAVA_HOME_{{ version }}_X64:-${JAVA_HOME_{{ version }}_ARM64:-}}
    if [ -z "$jdk" ]; then
        echo "set JAVA_HOME_${version}_X64 or JAVA_HOME_${version}_ARM64 to a JDK $version" >&2
        exit 1
    fi
    classes=target/javac/classes-$version
    exported=--add-exports=jdk.compiler/com.sun.tools.javac
    mkdir -p "$classes"
    if [ "$version" -ge 27 ]; then range=range-27
    elif [ "$version" -ge 23 ]; then range=range-23
    else range=range-none
    fi
    if [ "$version" -eq 8 ]; then
        set -- -cp "$classes:$jdk/lib/tools.jar"
    else
        set -- -cp "$classes" "$exported.api=ALL-UNNAMED" "$exported.parser=ALL-UNNAMED" \
            "$exported.util=ALL-UNNAMED"
    fi
    "$jdk/bin/javac" "$@" -d "$classes" \
        tools/javac/JavacAnswers.java "tools/javac/$range/CommentRange.java"
    "$jdk/bin/java" "$@" JavacAnswers "{{ folder }}" "{{ list }}" > "{{ answers }}"
    if [ "$(head -n 1 "{{ answers }}")" != "J $build" ]; then
        head -n 1 "{{ answers }}" >&2
        echo "is not the JDK $version of tools/jdks.txt, which is: $build" >&2
        exit 1
    fi

# Check the table of identifier characters against the JDK of every version, which needs JDKs
identifiers:
    #!/bin/sh
    set -eu
    out=$PWD/target/identifiers
    mkdir -p "$out"
    # An earlier run's answers would stand in for a JDK that is not run.
    rm -f "$out"/*.txt "$out/result"
    while read -r version build; do
        case $version in "" | "#"*) continue ;; esac
        eval "jdk=\${JAVA_HOME_${version}_X64:-\${JAVA_HOME_${version}_ARM64:-}}"
        if [ -z "$jdk" ]; then
            echo "set JAVA_HOME_${version}_X64 or JAVA_HOME_${version}_ARM64 to a JDK $version" >&2
            exit 1
        fi
        mkdir -p "$out/classes-$version"
        "$jdk/bin/javac" -d "$out/classes-$version" tools/stable/unicode/IdentifierCharacters.java
        "$jdk/bin/java" -cp "$out/classes-$version" IdentifierCharacters > "$out/$version.txt"
        if [ "$(head -n 1 "$out/$version.txt")" != "J $build" ]; then
            head -n 1 "$out/$version.txt" >&2
            echo "is not the JDK $version of tools/jdks.txt, which is: $build" >&2
            exit 1
        fi
    done < tools/jdks.txt
    test=identifiers::tests::the_table_is_what_the_jdk_of_each_version_says
    FERROCUP_IDENTIFIERS="$out" cargo test --locked --package ferrocup_java_lexer --lib \
        -- --ignored --exact --nocapture "$test" > "$out/result" || { cat "$out/result"; exit 1; }
    # A test that was renamed would compare nothing, and pass.
    grep "code points agree" "$out/result"

# Fetch the corpus into target/corpus with git, after the tests of the tool that does it
corpus:
    cd tools/stable && cargo test --locked --package ferrocup_tool_corpus -- --ignored
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_corpus
