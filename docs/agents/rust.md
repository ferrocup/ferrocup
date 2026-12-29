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

## The workspaces under `tools/`

What does not ship is in `tools/`, outside the main workspace, as
[the architecture document](../architecture.md#rules-that-hold-everywhere) says. `just` runs the
same checks on it.

- **`tools/stable` builds on the toolchain that the root pins.** Its `deny.toml` is the root's, but
  for one more license, for a crate that only the signing tool is built from, and for the
  advisories, which only what ships is checked for. Change the rest of both together.
- **`tools/nightly` builds on a dated nightly,** which `tools/nightly/rust-toolchain.toml` pins.
  rustup picks it only inside that folder, so run Cargo from there. Everything else is built with
  the toolchain that the root pins. Moving the nightly is a change of its own. It is never older
  than the `rust-version` of the root `Cargo.toml`, so it moves before that version does, and the
  `rust-version` in `tools/nightly/Cargo.toml` moves with the root one.
- **A workspace has a `Cargo.toml` and a `Cargo.lock` of its own.** The rules above hold in it, with
  its own `Cargo.toml` in place of the root one. Its lints are a copy of the root's, because Cargo
  can't share them: change both together. The release profile of `tools/stable` is a copy too, which
  a test of the benchmarks compares. Clippy finds the root `clippy.toml` by itself, and cargo-deny
  finds the root `deny.toml` unless the workspace has one.
- **`tools/nightly` departs from the root in three places.** Its `deny.toml` allows one more
  license, for the crate that runs a fuzz target alone. It also lacks the root's advisories and its
  list of refused crates, which are there for what ships. Its lints leave out the one for unused
  dependencies. Change the rest of both together.
- **A package is in a folder named for what it does,** and is named `ferrocup_tool_` and that name.
- **A fuzz target is `tools/nightly/fuzz/fuzz_targets/<name>.rs`,** with a `[[bin]]` of that name in
  the package's `Cargo.toml`, and a line in `.github/workflows/nightly.yml`, which runs each one.
  What targets share is in the package's `src/lib.rs`. An input that finds a bug becomes a test of
  the crate that has the bug, reduced by hand. The inputs themselves are not committed.

## Generated code

- **A generated file is in a `src/generated/` folder,** is committed, and names what it is made from
  in its first lines. Never edit one: change what it is made from, and run `just generate`.
- **The kinds of token,** in `ferrocup_java_lexer` and `ferrocup_java_syntax`, and the kinds of node
  and their typed views, in `ferrocup_java_syntax`, are made from
  `crates/ferrocup_java_syntax/java.grammar` by the tool in `tools/stable/grammar`. The top of that
  file describes its format.
- **The table of the characters of a name,** in `ferrocup_java_lexer`, and that of what Markdown
  takes for punctuation, in `ferrocup_java_doc`, are made by the tool in `tools/stable/unicode` from
  its `versions.txt` and Unicode's data files, which are committed beside it. For a new Unicode
  version, run the tool there with `--download <version>`, the only thing that makes it use the
  network.
- **The grammar tool's snapshot tests** take a new expected text with `UPDATE_EXPECT=1 cargo test`,
  run in `tools/stable`. Read the diff before you keep it.

## License notices

- **The lists of license notices** are made by the tool in `tools/stable/notices`, one for each
  target of a release. After a change to the dependencies of a crate that ships, run `just notices`
  and read the diff: it shows what each build now passes on.
- **The notices of the VS Code extension's package,** `editors/vscode/NOTICES.txt`, are made by
  `scripts/notices.ts` there, from what the bundler puts into the package. `just notices` writes
  them too: run it after a change to the npm packages that the extension's code imports, and after a
  new version of the bundler.
- **The notices of the playground,** `playground/NOTICES.txt`, are made by the tool in
  `tools/stable/notices` too, for `ferrocup_wasm` and its target. `just notices` writes them.
- **What the toolchain builds into `ferr`** and into that module is in `toolchain.txt` beside that
  tool, kept by hand. The tool stops when the pinned toolchain moves, until a person has read that
  file again. Its top says where each part of it comes from. A release waits for the items of musl,
  of GCC's start files and of the C runtime of Windows, and `ready.rs` in the release tool finds
  them by their names.
- **A crate that ships no license text** stops the tool. The message says what to commit, and where.

## The playground

- **`playground/` runs `ferrocup_wasm` in a browser.** `just build-playground` builds the module and
  the page, and `just serve-playground` shows the page on this machine. `playground/module/` and
  `playground/dist/` are what it writes, and are not committed.
- **`wasm-bindgen` is pinned twice, to one version:** the crate in the root `Cargo.toml`, and the
  tool that each machine installs. The recipe stops when they differ. Choose a version that the
  pinned `taiki-e/install-action` knows, because CI installs the tool with it.
- **A link of a published format is read forever.** Never change the recorded link in
  `playground/test/link.test.ts`: a change to what a link holds is a new format with a test of its
  own.

## The signing tool

- **`tools/stable/sign` makes the release keys and signs a build.** Never run its `keygen` for a
  real key, and never read a private key. Its tests use the example key that RFC 6979 publishes, or
  make their own.
- **`vectors.json` beside it** holds a signature for each target, by that example key. Its tests
  write it with `UPDATE_EXPECT=1 cargo test`, run in `tools/stable`. The VS Code extension's tests
  check each one, and hold the extension's list of targets to it: after a change to what is signed,
  change `editors/vscode/src/signature.ts` with it.

## The release tool

- **`tools/stable/release` decides what a stage of a release may do.** It signs nothing, reads no
  secret and uses no network: what only GitHub knows is given to it as files. A new check of that
  kind goes there, with a test for each thing it refuses, and not into a workflow.
- **`NOT_WAITED_FOR` in its `ready.rs`** names the workflows that a release does not wait for. A new
  workflow is waited for unless it is added there, with the reason. One that runs at night is in
  `NIGHTLY` beside its tests, and runs for no push.
- **Its `build` command makes each build of a release,** on a machine of the target's own system and
  CPU, but for the x86-64 one for macOS, which is made on ARM64. It refuses to start when
  `RUSTFLAGS` or another variable of a list it has is set. Add one there when it turns out to change
  a build.
- **`names.json` beside it** has the names of a release's files, which the VS Code extension's tests
  read, because the extension asks for a build by its name. The tool's tests write it with
  `UPDATE_EXPECT=1 cargo test`, run in `tools/stable`.
- **`tools/release-run/project` is the fixed set of Java files** that the design document for a
  release describes. Its `ferrocup.toml` files hold a copy of the version, and a test fails when one
  is not the root `Cargo.toml`'s. Git never converts its line endings, and the tests say which kinds
  of file it must hold.
- **`tools/release-run/run.sh` runs a built `ferr` on that set** and keeps what it says. It judges
  nothing, and stays within POSIX `sh`, because it must also run in the shell of a bare Alpine. Its
  test is in `ferrocup_cli`, which has the built `ferr`.
- **`runs.rs` in the release tool names the twelve runs of a release.** The workflow has a job for
  each, and a test holds the two lists equal. `compare.rs` compares them, and has the names of the
  set's files that `ferr` reports or leaves out: change them there with the set.
- **`needs.rs` in the release tool checks what a build needs of a system,** from what a program of
  the runner's prints. Its lists say what is allowed. Add to one only after finding out that the
  systems a build is for have it, and write in the guide what a system can lack. `outputs/` beside
  the tool holds what was printed for real builds: take it from a build and never write it by hand.
- **The tests of the archives run on Linux alone,** and need `zip` and `unzip` there.
- **A test of the command `check` starts the system's own programs:** `readelf` on Linux, and
  `otool`, `nm` and `codesign` on macOS. On Windows it does not run.
- **`.github/workflows/release.yml` runs it.** The tool finds a stage and an earlier run by the
  names that the workflow gives them, so change such a name in both.

## Code

- **A library crate returns typed errors.** An `assert!` that can fail in a build that ships is a
  panic too, and so are a division by zero and an addition that overflows in a debug build. No lint
  finds these.
- **Every public item has a doc comment** that says what a caller needs to know.
- **An exception to a lint is `#[expect(<lint>, reason = "...")]`,** never `#[allow]`, on the
  smallest item that needs it. The reason says why the code is right. A lint is turned off for the
  whole workspace only in the root `Cargo.toml`, with the reason beside it.
- **A function is `const` when a constant uses it, or when it belongs to a small value type,** such
  as an offset or a version. Otherwise leave it off: it makes no ordinary call faster, and it has to
  go again when the body needs something that a `const fn` can't do.
- **One module touches the file system,** of all the code that ships: `disk` in
  `ferrocup_workspace`. `clippy.toml` lists the calls that are banned everywhere else. When the
  standard library gains one, add it there.
- **Nothing that ships uses the network,** or starts a program, which could use it. `clippy.toml`
  bans what is in `std::net` and `std::process::Command`, and the root `deny.toml` refuses a list of
  crates that open connections. Neither list can be complete, so read what a new dependency does.
  The lint is `clippy::disallowed_types`, which guards the file system too: turn it off for one
  statement, never for a module that ships.
- **`unsafe` code needs a yes first,** and each block has a `// SAFETY:` comment.

## Tests

- **Unit tests are in a `tests` module** in the file they test. Tests of a crate's public interface
  as a whole are in its `tests/` folder.
- **A test's name says what must hold,** as in `a_number_outside_the_known_versions_is_refused`.
- **A snapshot is an `expect![[...]]` of `expect-test`,** beside the test it belongs to. To write
  the new output into every snapshot that differs, run
  `UPDATE_EXPECT=1 CARGO_WORKSPACE_DIR="$PWD" cargo test --package <crate>` from the root. Then read
  each one in the diff: a snapshot shows what the code does, and only a reader can say that it is
  right.
- **A test shares nothing with a test of another program,** such as a fixed path or a port: `just`
  runs the test programs side by side.
- **A test may panic.** In a `#[test]` function, and anywhere in a `#[cfg(test)]` module, `unwrap`,
  `expect`, `panic!` and indexing are allowed.
- **Everything else needs an `#[expect]` with a reason,** on the test or on the test module:
  - reading a file, or another call that `clippy.toml` bans: `clippy::disallowed_methods` or
    `clippy::disallowed_types`;
  - printing, slicing a string and `unreachable!`, each by its own lint;
  - `unwrap` and the like in a helper function in a `tests/` folder, which Clippy doesn't count as
    test code. Write the attribute as `#![expect(...)]` at the top of that file.

## Commands

The checks are recipes in the `justfile`, which make every warning an error. `just` runs all of the
default ones, and `just --list` lists each recipe. They need `just` 1.36.0, `cargo-deny` 0.22.3,
`wasm-bindgen` 0.2.130, from `cargo install wasm-bindgen-cli --version 0.2.130 --locked`, Node 26
and `pnpm`, whose version `package.json` names, and a POSIX shell, which on Windows is Git Bash. The
fuzz targets are built with a C++ compiler too, because `libfuzzer-sys` compiles libFuzzer.
`just setup` installs what the checks use from npm and fetches the crates of every target: run it
once in each checkout, and again when `pnpm-lock.yaml` or `Cargo.lock` changes. The workflows in
`.github/` install the same versions, so the two change together.

rustup installs a pinned toolchain the first time it is used, which needs the network. Fuzzing also
needs `cargo-fuzz` 0.13.2, which no default check does and `nightly.yml` installs.

For one crate, call Cargo:

| To                    | Run                                                                               |
| --------------------- | --------------------------------------------------------------------------------- |
| Lint, and check types | `CARGO_BUILD_WARNINGS=deny cargo clippy --package <crate> --all-targets --locked` |
| Test                  | `CARGO_BUILD_WARNINGS=deny cargo test --package <crate> --locked`                 |

- **Run one Cargo command at a time.** They share the `target/` folder, and wait for each other.
- **Leave out `--locked` only in a change that means to change `Cargo.lock`,** and read its diff.
