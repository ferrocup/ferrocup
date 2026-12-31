# The recipes that check Ferrocup. `just` alone runs every default check. `just --list` lists the
# recipes. They need a POSIX shell: on Windows, run them from Git Bash.

# Every warning of rustc, Clippy and rustdoc is an error.
export CARGO_BUILD_WARNINGS := "deny"

# Each line below is recipes that run one after another, and the lines run side by side. Recipes that
# build in the same folder share a line, but for `docs`, which builds while the tests run. A recipe
# that is not on a line is not a default check. ci.yml shares these lines out among its jobs, and a test
# of the release tool fails when the two differ.

# Run every default check
check:
    #!/bin/sh
    set -eu
    # rustup installs a toolchain that is missing when it is first used, so that is done before the rest.
    cargo --version > /dev/null
    (cd tools/nightly && cargo --version > /dev/null)
    # A folder of its own for each run, because two may run in one checkout.
    out=$(mktemp -d)
    trap 'rm -r "$out"' EXIT
    status=0
    xargs -P 8 -I "{}" "{{ just_executable() }}" run-checks "$out" "{}" <<'END' || status=1
    lint test
    docs
    check-format dependencies test-title
    check-extension
    check-playground
    check-tools nightly
    check-tools stable check-generated check-notices
    END
    # The output of what failed may be far above, under that of the others.
    for failed in "$out"/*.failed; do
        [ -e "$failed" ] || continue
        echo "failed: just $(cat "$failed")" >&2
        status=1
    done
    exit $status

# The output comes in one piece, so that it is not mixed with that of what runs beside it.
[private]
run-checks out recipes:
    #!/bin/sh
    set -eu
    name={{ quote(out) }}/$(echo {{ quote(recipes) }} | tr -s ' ' '-')
    status=0
    "{{ just_executable() }}" {{ recipes }} > "$name.txt" 2>&1 || status=$?
    [ "$status" -eq 0 ] || echo {{ quote(recipes) }} > "$name.failed"
    echo "=== just {{ recipes }}"
    cat "$name.txt"
    exit $status

# Install what the checks need from npm, as pnpm-lock.yaml has it, and fetch the crates of every target
setup:
    pnpm install --frozen-lockfile
    cargo fetch --locked

# Format Rust with rustfmt, and Markdown, JSON, YAML, TOML and TypeScript with oxfmt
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

# Cargo runs one test program after another, and most of them use one core for most of their time.

# Run the tests, the programs side by side
test:
    #!/bin/sh
    set -eu
    # A folder of its own for each run, because two may run in one checkout.
    out=$(mktemp -d)
    trap 'rm -r "$out"' EXIT
    cargo test --workspace --locked --no-run --message-format json-render-diagnostics > "$out/built"
    # What Cargo built as a test says so in its profile, which stands before its features.
    # The folder of the package and the program, with `>` between them, which is in no path on Windows.
    sed -n -e 's|\\\\|/|g' \
        -e 's|.*"manifest_path":"\([^"]*\)/Cargo\.toml".*"test":true},"features".*"executable":"\([^"]*\)".*|\1>\2|p' \
        "$out/built" > "$out/programs"
    # A program that was built and is not in the list would not be run, and nothing would say so.
    built=$(grep -c '"test":true},"features".*"executable":"' "$out/built") || true
    listed=$(wc -l < "$out/programs")
    if [ "$built" -eq 0 ] || [ "$built" -ne "$listed" ]; then
        echo "$built test programs were built, and $((listed)) are in the list" >&2
        exit 1
    fi
    status=0
    { echo examples; cat "$out/programs"; } | tr '\n' '\0' |
        xargs -0 -n 1 -P {{ num_cpus() }} "{{ just_executable() }}" run-tests "$out" || status=1
    # Each one that ran says so, and one that passed says that too.
    passed=$(cat "$out"/*.passed 2> /dev/null | wc -l)
    if [ "$status" -ne 0 ] || [ "$passed" -ne $((built + 1)) ]; then
        echo "$((built + 1 - passed)) of $((built + 1)) test programs failed" >&2
        exit 1
    fi
    echo "$((passed)) test programs passed"

# One test program, in the folder of its package as Cargo runs it, or the examples in the documentation.
# Of what Cargo sets while a program runs, it gets CARGO_MANIFEST_DIR alone. An `[env]` table in a
# `.cargo/config.toml` at the root would not reach it.
[private]
run-tests out program:
    #!/bin/sh
    set -eu
    out={{ quote(out) }}
    program={{ quote(program) }}
    name=$(basename "${program#*>}")
    log=$out/$name.txt
    status=0
    if [ "$program" = examples ]; then
        cargo test --workspace --locked --doc > "$log" 2>&1 || status=$?
    else
        export CARGO_MANIFEST_DIR="${program%%>*}"
        (cd "$CARGO_MANIFEST_DIR" && "${program#*>}") > "$log" 2>&1 || status=$?
    fi
    if [ "$status" -ne 0 ]; then
        echo "=== $name failed"
        cat "$log"
        exit 1
    fi
    echo passed > "$out/$name.passed"
    grep "^test result" "$log" | sed "s|^|$name: |"

# Build the documentation of the crates
docs:
    cargo doc --workspace --no-deps --locked

# Check the licenses and the sources of the dependencies
dependencies:
    cargo deny --locked check bans licenses sources

# Test the check of a pull request's title
test-title:
    bash .github/actions/check-title/test.sh

# Check the types of the VS Code extension, run its tests, build it, and make its package file
check-extension: && package-extension
    cd editors/vscode && pnpm run check-types
    cd editors/vscode && pnpm run test

# Build the VS Code extension and make its package file, in target/extension
package-extension:
    cd editors/vscode && pnpm run build
    LC_ALL=C node editors/vscode/scripts/package.ts "$(git show -s --no-show-signature --format=%ct)" "${CARGO_TARGET_DIR:-target}/extension"

# It fetches VS Code into target/vscode the first time. On macOS its window comes to the front. On
# Linux without a display, run it with `xvfb-run -a just test-in-editor`.

# Test the VS Code extension in a real VS Code, with the ferr of this checkout
test-in-editor:
    cargo build --locked --package ferrocup_cli
    cd editors/vscode && pnpm run build
    node editors/vscode/test/editor/run.ts "${CARGO_TARGET_DIR:-target}/debug/ferr{{ if os_family() == "windows" { ".exe" } else { "" } }}"

# It needs a target folder of its own: `just` runs it beside the recipes that use the usual one.

# Build the page of the playground, in playground/dist, with the module that it runs
build-playground:
    #!/bin/sh
    set -eu
    # The tool refuses a module made for another version of its crate, and here it is said what to do.
    wanted=$(sed -n 's/^wasm-bindgen = "=\(.*\)"$/\1/p' Cargo.toml)
    [ -n "$wanted" ] || { echo "Cargo.toml has no exact version of wasm-bindgen" >&2; exit 1; }
    found=$(wasm-bindgen --version 2> /dev/null) || found="none"
    if [ "$found" != "wasm-bindgen $wanted" ]; then
        echo "the playground needs wasm-bindgen $wanted, and what is installed is: $found" >&2
        echo "run: cargo install wasm-bindgen-cli --version $wanted --locked" >&2
        exit 1
    fi
    target=${CARGO_TARGET_DIR:-target}/playground
    cargo clippy --locked --package ferrocup_wasm --target wasm32-unknown-unknown --target-dir "$target"
    cargo build --locked --package ferrocup_wasm --target wasm32-unknown-unknown \
        --profile playground --target-dir "$target"
    # A file that an earlier version of the tool wrote would be bundled too.
    rm -rf playground/module
    wasm-bindgen --target web --remove-name-section --remove-producers-section \
        --out-dir playground/module "$target/wasm32-unknown-unknown/playground/ferrocup_wasm.wasm"
    cd playground
    pnpm run check-types
    pnpm run build

# Build the playground, and compare what its module gives with what `ferr fmt` does
check-playground: build-playground
    cargo build --locked --package ferrocup_cli --target-dir "${CARGO_TARGET_DIR:-target}/playground"
    cd playground && FERR="$(cd .. && cd "${CARGO_TARGET_DIR:-target}/playground/debug" && pwd)/ferr{{ if os_family() == "windows" { ".exe" } else { "" } }}" pnpm run test

# It downloads three browsers the first time, into a folder of the person's own.

# Test the page of the playground in Chromium, Firefox and WebKit
test-playground: build-playground
    cd playground && pnpm exec playwright install
    cd playground && pnpm run test-in-browsers

# Show the playground on this machine, at the address that it prints
serve-playground: build-playground
    node playground/scripts/serve.ts

# `pnpm audit` has no `--locked`, so the lock file is checked first. It says nothing of pnpm itself.

# Check what ships, in ferr and in the extension, for security advisories, which needs the network
advisories:
    cargo deny --locked --manifest-path crates/ferrocup_cli/Cargo.toml --exclude-dev check advisories
    pnpm install --frozen-lockfile --lockfile-only
    pnpm audit --prod

# Each line runs in the folder of the workspace, so that rustup picks the toolchain pinned there.
# `cargo fmt` has no `--all`, which would format the crates of the main workspace too.

# Run the default checks on Rust of one workspace under tools/, stable or nightly
check-tools workspace:
    cd tools/{{ workspace }} && cargo fmt --check
    cd tools/{{ workspace }} && cargo clippy --workspace --all-targets --locked
    cd tools/{{ workspace }} && cargo test --workspace --locked
    cd tools/{{ workspace }} && cargo doc --workspace --no-deps --locked
    cd tools/{{ workspace }} && cargo deny --locked check bans licenses sources

# cargo-fuzz has no `--locked`, so the lock file is checked first. An input that takes a minute has failed:
# libFuzzer would wait for 20 or more, and the limit on a job in CI could come first and lose the input.

# Run one fuzz target, which needs cargo-fuzz, for 30 seconds or the number given
fuzz target seconds="30":
    cd tools/nightly && cargo metadata --locked --format-version 1 > /dev/null
    cd tools/nightly && cargo fuzz run --fuzz-dir fuzz --debug-assertions {{ target }} -- -max_total_time={{ seconds }} -timeout=60

# Format two copies of a folder of Java files, at one thread and at many, and compare them. The copies
# are made in the system's folder for temporary files, and the folder itself is only read.

# Check on a folder of Java files that the number of threads changes nothing that `ferr fmt` does
compare-threads folder threads="16":
    #!/bin/sh
    set -eu
    # The first run is at one thread, so the second one would show nothing.
    if [ "{{ threads }}" = 1 ]; then
        echo "one thread is compared with many: name another number than 1" >&2
        exit 1
    fi
    cargo build --quiet --release --locked --package ferrocup_cli
    ferr=${CARGO_TARGET_DIR:-$PWD/target}/release/ferr
    copies=$(mktemp -d)
    trap 'rm -r "$copies"' EXIT
    for threads in 1 "{{ threads }}"; do
        copy=$copies/$threads/project
        mkdir "$copies/$threads"
        cp -R "{{ folder }}" "$copy"
        # Most folders to try this on have no settings.
        if [ ! -e "$copy/ferrocup.toml" ]; then
            printf 'java-version = 27\nferrocup-version = "%s"\n' "$("$ferr" --version | cut -d ' ' -f 2)" \
                > "$copy/ferrocup.toml"
        fi
        code=0
        (cd "$copy" && "$ferr" fmt --threads "$threads") 2> "$copies/$threads/reports" || code=$?
        echo "exit code $code at $threads threads: $(tail -n 1 "$copies/$threads/reports")"
        # The reports come in any order. Their lines are the same.
        sort "$copies/$threads/reports" > "$copies/$threads/sorted"
        echo "$code" >> "$copies/$threads/sorted"
        # A run that formatted nothing, or that failed, has not passed.
        case $code in 0 | 3) ;; *) exit 1 ;; esac
        if ! grep -Eq '^[1-9][0-9]* files? written' "$copies/$threads/reports"; then
            echo "no file was written, so nothing was compared" >&2
            exit 1
        fi
    done
    diff -r "$copies/1/project" "$copies/{{ threads }}/project"
    diff "$copies/1/sorted" "$copies/{{ threads }}/sorted"

# Write the generated code again, after a change to what it is made from
generate:
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_grammar
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_unicode

# Write the lists of license notices again, after a change to what `ferr` or the extension is built from
notices:
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_notices
    cd editors/vscode && pnpm run notices

# Ask Git again what it ignores, and write its answers into the file of cases
record-git-ignore:
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_git_ignore

# Check that Git still gives the recorded answers, which needs the version of Git that gave them
check-git-ignore:
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_git_ignore -- --check

# Fetch the reference formatter that `pin.txt` pins, unless it is there already
fetch-reference:
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_reference -- --fetch

# Run the reference formatter on the inputs of the cases, and write the reference files
record-reference: fetch-reference
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_reference -- --record

# Check that the reference files are what the reference formatter gives, which needs JAVA_HOME
check-reference: fetch-reference
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_reference -- --check

# Compare Ferrocup with the reference formatter on every file of the corpus, which needs JAVA_HOME. With
# `afresh`, what the reference formatter gave before is not used
compare-corpus afresh="": fetch-reference
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_corpus
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_reference -- --corpus {{ afresh }}

# Check that the generated code is up to date, and change nothing
check-generated:
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_grammar -- --check
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_unicode -- --check

# The versions at which each hand-written input is compared with a JDK. An input may have more.
compared_versions := "8 11 17 21 25 27"

# The hand-written inputs of the two comparisons with a JDK. Each has its recorded answers beside it.
javac_inputs := "crates/ferrocup_java_parser/tests/javac"
doc_inputs := "tools/doc-comments/comments"

# Each JDK is found as GitHub's Java setup action leaves it: `JAVA_HOME_21_X64` or
# `JAVA_HOME_21_ARM64` holds the folder of the JDK for Java 21. `tools/jdks.txt` has the builds.

# Compare Ferrocup with the javac of each version on the hand-written inputs, which needs JDKs
javac: javac-answers (compare-recorded javac_inputs "target/javac/recorded")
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
    cp target/javac/recorded/*.txt {{ javac_inputs }}

[private]
javac-answers input="" versions="": (answers "run-javac" javac_inputs "target/javac" input versions)

# Format every file of the corpus, and check that the program stays and that a second run changes nothing
format-corpus:
    #!/bin/sh
    set -eu
    # It fetches nothing that is there, and refuses files that are not what the list of projects names.
    (cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_corpus)
    result=$PWD/target/format-corpus.txt
    FERROCUP_CORPUS="$PWD/target/corpus" cargo test --locked --package ferrocup_java_format --test corpus \
        -- --ignored --exact --nocapture \
        every_file_of_the_corpus_keeps_its_program_and_stays_formatted > "$result" ||
        { cat "$result"; exit 1; }
    cat "$result"
    # A test that was renamed would check nothing, and pass.
    grep -q "1 passed" "$result"

# Compare what `ferr lsp` and `ferr fmt` make of every file of the corpus, and of some lines of each
lsp-corpus:
    #!/bin/sh
    set -eu
    # It fetches nothing that is there, and refuses files that are not what the list of projects names.
    (cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_corpus)
    result=$PWD/target/lsp-corpus.txt
    FERROCUP_CORPUS="$PWD/target/corpus" cargo test --locked --package ferrocup_cli --test lsp \
        -- --ignored --exact --nocapture \
        corpus::every_file_of_the_corpus_gets_the_bytes_of_ferr_fmt > "$result" ||
        { cat "$result"; exit 1; }
    cat "$result"
    # A test that was renamed would compare nothing, and pass.
    grep -q "1 passed" "$result"

# Compare how Ferrocup and each JDK read documentation comments: the hand-written ones, and the corpus
doc-comments: doc-answers (compare-recorded doc_inputs "target/doc-comments/recorded") doc-comments-corpus
    # The recorded answers are the JDK's, so the default test compares Ferrocup with the JDK.
    cargo test --locked --package ferrocup_java_doc --test comparison -- --nocapture

# Compare Ferrocup with each JDK on every documentation comment of the corpus
[private]
doc-comments-corpus:
    #!/bin/sh
    set -eu
    # It fetches nothing that is there, and refuses files that are not what the list of projects names.
    (cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_corpus)
    export FERROCUP_CORPUS="$PWD/target/corpus"
    export FERROCUP_DOC_ANSWERS="$PWD/target/doc-comments/corpus"
    mkdir -p "$FERROCUP_DOC_ANSWERS"
    # An earlier run's answers would stand in for a JDK that is not run, so they go first.
    rm -f "$FERROCUP_DOC_ANSWERS"/answers-*
    for version in {{ compared_versions }}; do
        "{{ just_executable() }}" run-doc-answers "$version" "$FERROCUP_CORPUS" \
            "$FERROCUP_CORPUS/files.txt" "$FERROCUP_DOC_ANSWERS/answers-$version"
    done
    result=$FERROCUP_DOC_ANSWERS/result
    cargo test --locked --package ferrocup_java_doc --test comparison -- --ignored --exact --nocapture \
        corpus::every_comment_of_the_corpus_is_read_as_the_jdk_of_each_version_reads_it > "$result" ||
        { cat "$result"; exit 1; }
    cat "$result"
    # A test that was renamed would compare nothing, and pass.
    grep -q "1 passed" "$result"

# Record how the JDKs read those comments, and at more versions for one file, as in `name "15 16"`
record-doc-comments input="" versions="": (doc-answers input versions)
    cp target/doc-comments/recorded/*.txt {{ doc_inputs }}

# A file that a JDK refuses has no comments to compare, and each of these is made to be read.
[private]
doc-answers input="" versions="": (answers "run-doc-answers" doc_inputs "target/doc-comments" input versions)
    @! grep "^F " target/doc-comments/recorded/*.txt | grep -v ":F ok "

# The JDK of each version reads the inputs, and the folder `recorded` gets one file for each input.
[private]
answers run inputs out input versions:
    #!/bin/sh
    set -eu
    inputs={{ inputs }}
    out={{ out }}
    mkdir -p "$out/recorded"
    # An input that is gone may have left a file from an earlier run.
    rm -f "$out"/recorded/*.txt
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
        "{{ just_executable() }}" {{ run }} "$version" "$inputs" "$list" "$out/answers-$version"
        # The records of the JDK and of the version stand before those of each input.
        awk -v out="$out/recorded/" '
            NR <= 2 { head = head $0 "\n"; next }
            /^F / { file = $3; sub(/java$/, "txt", file); printf "%s", head >> (out file) }
            { print >> (out file) }
        ' "$out/answers-$version"
        echo "Java $version: $(wc -l < "$list" | tr -d ' ') inputs"
    done < tools/jdks.txt

# Compile programs before and after each rewrite of the formatter, and compare, which needs JDKs. With
# `afresh`, what javac gave before is not used
compile-rewrites afresh="":
    FERROCUP_COMPILE_AFRESH="{{ afresh }}" FERROCUP_COMPARED_VERSIONS="{{ compared_versions }}" cargo test --locked \
        --package ferrocup_java_format --test compile -- --include-ignored --nocapture

# The recorded answers beside the inputs are what the JDKs gave just now.
[private]
compare-recorded inputs fresh:
    #!/bin/sh
    set -eu
    status=0
    count=0
    for fresh in "{{ fresh }}"/*.txt; do
        count=$((count + 1))
        diff -u "{{ inputs }}/$(basename "$fresh")" "$fresh" || status=1
    done
    for recorded in "{{ inputs }}"/*.txt; do
        if [ ! -e "${recorded%.txt}.java" ]; then
            echo "$recorded has no input" >&2
            status=1
        fi
    done
    echo "$count inputs were compared with their recorded answers"
    # A run that compared nothing has not passed.
    [ "$count" -gt 0 ] || exit 1
    [ "$status" -eq 0 ] || exit 1

# The folder of the JDK for a version, as GitHub's Java setup action leaves it.
[private]
jdk version:
    #!/bin/sh
    set -eu
    jdk=${JAVA_HOME_{{ version }}_X64:-${JAVA_HOME_{{ version }}_ARM64:-}}
    if [ -z "$jdk" ]; then
        echo "set JAVA_HOME_{{ version }}_X64 or JAVA_HOME_{{ version }}_ARM64 to a JDK {{ version }}" >&2
        exit 1
    fi
    echo "$jdk"

# Answers must come from the build that tools/jdks.txt names for the version.
[private]
check-build version answers:
    #!/bin/sh
    set -eu
    build=$(sed -n "s/^{{ version }} //p" tools/jdks.txt)
    if [ "$(head -n 1 "{{ answers }}")" != "J $build" ]; then
        head -n 1 "{{ answers }}" >&2
        echo "is not the JDK {{ version }} of tools/jdks.txt, which is: $build" >&2
        exit 1
    fi

# The JDK reads the documentation comments of the files of a list, which are in a folder.
[private]
run-doc-answers version folder list answers: && (check-build version answers)
    #!/bin/sh
    set -eu
    version={{ version }}
    jdk=$("{{ just_executable() }}" jdk "$version")
    classes=target/doc-comments/classes-$version
    mkdir -p "$classes"
    set -- -cp "$classes"
    [ "$version" -ne 8 ] || set -- -cp "$classes:$jdk/lib/tools.jar"
    "$jdk/bin/javac" "$@" -d "$classes" tools/doc-comments/DocAnswers.java
    if [ "$version" -lt 23 ]; then
        "$jdk/bin/java" "$@" DocAnswers "{{ folder }}" "{{ list }}" > "{{ answers }}"
        exit
    fi
    # With all of its modules, a JDK from 23 gives a link in Markdown no place, but what it refers to.
    out=target/doc-comments/markdown-$version
    "$jdk/bin/java" "$@" DocAnswers "{{ folder }}" "{{ list }}" > "$out-links"
    "$jdk/bin/java" "$@" --limit-modules jdk.compiler \
        DocAnswers "{{ folder }}" "{{ list }}" > "$out"
    exported=--add-exports=jdk.internal.md/jdk.internal.org.commonmark
    set -- "$@" --add-modules jdk.internal.md "$exported.node=ALL-UNNAMED" \
        "$exported.parser=ALL-UNNAMED" "$exported.ext.gfm.tables=ALL-UNNAMED" \
        "$exported=ALL-UNNAMED"
    "$jdk/bin/javac" "$@" -d "$classes" tools/doc-comments/MarkdownAnswers.java
    "$jdk/bin/java" "$@" MarkdownAnswers "{{ folder }}" "$out" "$out-links" > "{{ answers }}"

# The JDK's own javac reads the files of a list, which are in a folder, and the answers go to a file.
[private]
run-javac version folder list answers: && (check-build version answers)
    #!/bin/sh
    set -eu
    version={{ version }}
    jdk=$("{{ just_executable() }}" jdk "$version")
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

# The stack is measured in three builds: with no optimization, for development, and as `ferr` is released.
# Each overflow ends a process, and macOS may write a crash report for it.

# Measure how deep the corpus is, the parser's looks on it, and the stack that code at the limit uses
parser-limits:
    #!/bin/sh
    set -eu
    # It fetches nothing that is there, and refuses files that are not what the list of projects names.
    (cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_corpus)
    export FERROCUP_CORPUS="$PWD/target/corpus"
    mkdir -p target/parser-limits
    result=target/parser-limits/result
    unset CARGO_PROFILE_DEV_OPT_LEVEL

    # Runs a command that runs one test, and shows what it printed.
    show() {
        "$@" > "$result" || { cat "$result"; exit 1; }
        cat "$result"
        # A test that was renamed would measure nothing, and pass.
        grep -q "1 passed" "$result"
    }

    # One test of the parser, which the default tests skip.
    run_test() {
        name=$1
        shift
        show cargo test --locked --package ferrocup_java_parser --test nesting "$@" \
            -- --ignored --exact --nocapture "$name"
    }

    run_test corpus::no_file_of_the_corpus_is_near_a_limit
    stack=stack::the_stack_is_twice_what_code_at_the_limit_uses
    echo "With no optimization:"
    (export CARGO_PROFILE_DEV_OPT_LEVEL=0; run_test "$stack")
    echo "The build for development:"
    run_test "$stack"
    echo "The release build:"
    run_test "$stack" --release

    # The default tests run this one too, but an optimized build passes it on a thread of the default size.
    # With no optimization it shows that the threads `ferr fmt` starts have the large stack.
    echo "The built ferr fmt, with no optimization:"
    (
        export CARGO_PROFILE_DEV_OPT_LEVEL=0
        show cargo test --locked --package ferrocup_cli --test fmt \
            -- --exact --nocapture nesting::code_is_formatted_at_the_limit_of_nesting_and_reported_past_it
    )

    # The same of the workers that `ferr lsp` starts.
    echo "The built ferr lsp, with no optimization:"
    (
        export CARGO_PROFILE_DEV_OPT_LEVEL=0
        show cargo test --locked --package ferrocup_cli --test lsp \
            -- --exact --nocapture nesting::a_document_is_formatted_at_the_limit_of_nesting_and_left_past_it
    )

# What a result of the benchmarks says of the machine. Name one whose numbers are written down.
bench_machine := env("FERROCUP_BENCH_MACHINE", "unnamed")

# A time from a busy machine says nothing, so nothing else heavy may run beside it. The benchmarks on the
# corpus need `just corpus` first. Without it they are left out, or are an error where the environment
# variable FERROCUP_BENCH_REQUIRE_CORPUS is set.

# Run the benchmarks with this text in their names, or all, which needs a quiet machine
bench filter="":
    #!/bin/sh
    set -eu
    mkdir -p target/bench
    tree=clean
    [ -z "$(git status --porcelain)" ] || tree=dirty
    "{{ just_executable() }}" build-bench .
    "{{ just_executable() }}" run-bench . "$(git rev-parse HEAD)" "$tree" \
        target/bench/result.txt {{ quote(filter) }}
    echo "The result is in target/bench/result.txt"

# It starts the benchmarks, on one unit of each shape and not on the corpus, so it is asked for and is
# no default check.

# Run one iteration of each benchmark of a shape, without a clock, and check what it gives
bench-once:
    #!/bin/sh
    set -eu
    mkdir -p target/bench
    result=$PWD/target/bench/once.txt
    cd tools/stable
    cargo test --locked --package ferrocup_tool_bench --lib -- --ignored --exact \
        stages::tests::one_iteration_of_each_benchmark_does_its_work_on_one_unit > "$result" ||
        { cat "$result"; exit 1; }
    cat "$result"
    # A test that was renamed would run nothing, and pass.
    grep -q "1 passed" "$result" || { echo "the test was not found" >&2; exit 1; }

# Without a second commit, the later build is the working tree. A commit compared with itself shows the
# noise of the machine. `first` is `earlier` or `later`, and says which build runs first in each turn.

# Compare the benchmarks of two commits, five runs of each in turn, which needs a quiet machine
bench-compare earlier later="" filter="" first="earlier":
    #!/bin/sh
    set -eu
    first={{ quote(first) }}
    case $first in
    earlier) second=later ;;
    later) second=earlier ;;
    *)
        echo "the build that runs first is \`earlier\` or \`later\`, and not \`$first\`" >&2
        exit 1
        ;;
    esac

    # The files of a commit go into a folder of their own, and the working tree stays as it is.
    check_out() {
        commit=$(git rev-parse --verify --quiet --end-of-options "$1^{commit}") || {
            echo "\`$1\` is no commit here" >&2
            exit 1
        }
        folder=target/bench/commits/$commit
        if [ ! -d "$folder" ]; then
            mkdir -p "$folder.part"
            git archive --output "$folder.tar" "$commit"
            tar -xf "$folder.tar" -C "$folder.part"
            rm "$folder.tar"
            mv "$folder.part" "$folder"
        fi
        if [ ! -d "$folder/tools/stable/bench" ]; then
            echo "\`$1\` has no benchmarks" >&2
            exit 1
        fi
        echo "$commit"
    }

    earlier_commit=$(check_out {{ quote(earlier) }})
    earlier_folder=target/bench/commits/$earlier_commit
    earlier_tree=clean
    later={{ quote(later) }}
    if [ -n "$later" ]; then
        later_commit=$(check_out "$later")
        later_folder=target/bench/commits/$later_commit
        later_tree=clean
    else
        later_commit=$(git rev-parse HEAD)
        later_folder=.
        later_tree=clean
        [ -z "$(git status --porcelain)" ] || later_tree=dirty
    fi
    # The comparison refuses two compilers, and it would do so only after the last run.
    if [ "$(cd "$earlier_folder/tools/stable" && rustc -vV)" != "$(cd "$later_folder/tools/stable" && rustc -vV)" ]; then
        echo "the two commits pin two toolchains, and their times do not compare" >&2
        exit 1
    fi
    "{{ just_executable() }}" build-bench "$earlier_folder"
    "{{ just_executable() }}" build-bench "$later_folder"

    out=target/bench/compare
    mkdir -p "$out"
    # A result of an earlier comparison would be read as one of this.
    rm -f "$out"/earlier-*.txt "$out"/later-*.txt
    for turn in 1 2 3 4 5; do
        for side in "$first" "$second"; do
            echo "Turn $turn of 5: $side" >&2
            eval "folder=\$${side}_folder commit=\$${side}_commit tree=\$${side}_tree"
            # The table of one run is not for reading: the comparison is.
            "{{ just_executable() }}" run-bench "$folder" "$commit" "$tree" \
                "$out/$side-$turn.txt" {{ quote(filter) }} > /dev/null
        done
    done
    "$later_folder/tools/stable/target/release/ferrocup_tool_bench" compare \
        --earlier "$out"/earlier-*.txt --later "$out"/later-*.txt

# Settings of a person could send the program elsewhere, and an old one would then be run in its place.
[private]
build-bench checkout:
    #!/bin/sh
    set -eu
    unset CARGO_BUILD_TARGET
    cd {{ quote(checkout) }}
    # An earlier commit may have no benchmark that starts `ferr`.
    [ ! -f tools/stable/bench/src/ferr_fmt.rs ] ||
        cargo build --quiet --release --locked --target-dir target --package ferrocup_cli
    cd tools/stable
    cargo build --quiet --release --locked --target-dir target --package ferrocup_tool_bench

# The program that was built in a checkout measures it, and writes the result to a file.
# An earlier commit's program is started this way too, so the options here do not change lightly.
[private]
run-bench checkout commit tree output filter:
    #!/bin/sh
    set -eu
    # The toolchain is the one that the checkout pins, so rustc is asked in it.
    rustc=$(cd {{ quote(checkout) }}/tools/stable && rustc -vV)
    set -- --commit {{ quote(commit) }} --tree {{ quote(tree) }} \
        --rustc "$(echo "$rustc" | sed -n 's/^rustc //p')" \
        --target "$(echo "$rustc" | sed -n 's/^host: //p')" \
        --machine {{ quote(bench_machine) }} --output {{ quote(output) }} \
        --corpus target/corpus ${FERROCUP_BENCH_REQUIRE_CORPUS:+--require-corpus}
    # The program of such a commit does not know the option.
    [ ! -f {{ quote(checkout) }}/tools/stable/bench/src/ferr_fmt.rs ] ||
        set -- "$@" --ferr {{ quote(checkout) }}/target/release/ferr
    filter={{ quote(filter) }}
    [ -z "$filter" ] || set -- "$@" "$filter"
    {{ quote(checkout) }}/tools/stable/target/release/ferrocup_tool_bench run "$@"

# Check that the lists of license notices are up to date, and change nothing
check-notices:
    cd tools/stable && cargo run --quiet --locked --package ferrocup_tool_notices -- --check
    cd editors/vscode && pnpm run notices --check
