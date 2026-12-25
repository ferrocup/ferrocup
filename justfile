# The recipes that check Ferrocup. `just` alone runs every default check. `just --list` lists the
# recipes. They need a POSIX shell: on Windows, run them from Git Bash.

# Every warning of rustc, Clippy and rustdoc is an error.
export CARGO_BUILD_WARNINGS := "deny"

# Run every default check
check: check-format lint test docs dependencies test-title

# Install what the checks need from npm, as pnpm-lock.yaml has it
setup:
    pnpm install --frozen-lockfile

# Format Rust with rustfmt, and Markdown, JSON, YAML and TOML with oxfmt
format:
    cargo fmt --all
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
