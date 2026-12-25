# Rust: how code is written, and how Cargo is run

[The architecture document](../architecture.md#rules-that-hold-everywhere) has the rules on what
code may do, such as that a library crate never panics, prints or exits. The lints in the root
`Cargo.toml`, with their settings in `clippy.toml`, check most of them. This page holds what the
lints can't say.

## Crates

- **A crate lives in `crates/<name>/`,** and is one of
  [the architecture document's crates](../architecture.md#the-crates).
- **It takes its settings from the workspace:** each field of `[workspace.package]` as
  `<field>.workspace = true`, and the lints with `[lints] workspace = true`.
- **A dependency is declared once,** in `[workspace.dependencies]` in the root `Cargo.toml`, with a
  comment that says what it is for. A crate names it with `<name>.workspace = true`. That holds for
  Ferrocup's own crates too.
- **`Cargo.lock` is written by Cargo** and committed.
- **The toolchain is pinned** in `rust-toolchain.toml`. Moving it is a change of its own, which also
  moves `rust-version` in the root `Cargo.toml`.

## Code

- **A library crate returns typed errors.** An `assert!` that can fail in a build that ships is a
  panic too, and so are a division by zero and an addition that overflows in a debug build. No lint
  finds these.
- **Every public item has a doc comment** that says what a caller needs to know.
- **An exception to a lint is `#[expect(<lint>, reason = "...")]`,** never `#[allow]`, on the
  smallest item that needs it. The reason says why the code is right. A lint is turned off for the
  whole workspace only in the root `Cargo.toml`, with the reason beside it.
- **`unsafe` code needs a yes first,** and each block has a `// SAFETY:` comment.

## Tests

- **Unit tests are in a `tests` module** in the file they test. Tests of a crate's public interface
  as a whole are in its `tests/` folder.
- **A test's name says what must hold,** as in `a_number_outside_the_known_versions_is_refused`.
- **A test may panic.** In a `#[test]` function, and anywhere in a `#[cfg(test)]` module, `unwrap`,
  `expect`, `panic!` and indexing are allowed.
- **Everything else needs an `#[expect]` with a reason,** on the test or on the test module:
  - reading a file, or another call that `clippy.toml` bans: `clippy::disallowed_methods` or
    `clippy::disallowed_types`;
  - printing, slicing a string and `unreachable!`, each by its own lint;
  - `unwrap` and the like in a helper function in a `tests/` folder, which Clippy doesn't count as
    test code. Write the attribute as `#![expect(...)]` at the top of that file.

## Commands

Run these from the root of the repository. `CARGO_BUILD_WARNINGS=deny` makes every warning an error.

| To                     | Run                                                                               |
| ---------------------- | --------------------------------------------------------------------------------- |
| Format                 | `cargo fmt --all`                                                                 |
| Check the format       | `cargo fmt --all --check`                                                         |
| Lint, and check types  | `CARGO_BUILD_WARNINGS=deny cargo clippy --workspace --all-targets --locked`       |
| Test                   | `CARGO_BUILD_WARNINGS=deny cargo test --workspace --locked`                       |
| Build the docs         | `CARGO_BUILD_WARNINGS=deny cargo doc --workspace --no-deps --locked`              |
| Work on one crate only | The same commands, with `--package <crate>` in place of `--workspace` and `--all` |

- **Run one Cargo command at a time.** They share the `target/` folder, and wait for each other.
- **A test run that ran no tests has not passed.** If a filter matched nothing, it is wrong.
- **Leave out `--locked` only in a change that means to change `Cargo.lock`,** and read its diff.
