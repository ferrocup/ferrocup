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
