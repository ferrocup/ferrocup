# Verification: which checks to run, and when

Pick checks based on what the diff touches. Don't re-run everything after every small edit.

Before a change is called done, run `just` once. It runs every default check, and it needs no
network once `just setup` has run, rustup has installed the pinned toolchains and Cargo has fetched
the dependencies of each workspace.

Add a row here in the change that adds a new kind of check. A check that needs nothing but the
repository and its tools joins the recipe `check` in the `justfile` too.

## Checks

| You changed                                                                                                                      | Run                                                                                                                                                                                                              |
| -------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rust code or tests in one crate                                                                                                  | Clippy and the tests for that crate, with [the commands for one crate](rust.md#commands), and then for each crate that uses it (`cargo tree --invert <crate>`)                                                   |
| `java.grammar`, or the tool that reads it                                                                                        | `just generate`, read the diff of the generated files, then `just check-tools stable`, and Clippy and the tests for `ferrocup_java_lexer` and each crate that uses it                                            |
| The table of identifier characters, or its tool                                                                                  | `just generate`, read the diff of the table, then `just check-tools stable`, and Clippy and the tests for `ferrocup_java_lexer`                                                                                  |
| The table of identifier characters, the Unicode version of a Java version, `tools/jdks.txt`, or `IdentifierCharacters.java`      | `just identifiers`, which needs a JDK of every version, as `just javac` finds them                                                                                                                               |
| A package under `tools/stable` or `tools/nightly`                                                                                | `just check-tools stable` or `just check-tools nightly`                                                                                                                                                          |
| The tool that fetches the corpus, or its list of projects                                                                        | `just corpus`, which runs `git` and needs the network. After a change to a project's commit, delete its folder in `target/corpus` first                                                                          |
| A benchmark, or the harness that runs them                                                                                       | `just check-tools stable`, which starts no benchmark. `just bench <part of a name>` and `just bench-compare <commit>` start some, [when a number is asked for](../design/benchmarks.md#a-benchmark-is-asked-for) |
| What a fuzz target covers, or the target itself                                                                                  | `just fuzz <target>`, which runs for 30 seconds, while you write the change. Before it is called done, `just fuzz <target> 180`, for 3 minutes, without a finding                                                |
| The program that drives javac, the code that compares with it, `tools/jdks.txt`, or a hand-written input or its recorded answers | `just javac`, which needs the JDKs of `tools/jdks.txt` and finds each in `JAVA_HOME_<version>_X64` or `JAVA_HOME_<version>_ARM64`. `just record-javac` records the answers: read their diff                      |
| What the lexer or the parser reads, the tree's shape, or what is compared with javac                                             | `just javac-corpus`, which needs the JDKs of the six compared versions, and the network where the corpus is not there                                                                                            |
| What `ferrocup_java_doc` reads, what is compared with the JDK, a file in `tools/doc-comments`, or `tools/jdks.txt`               | `just doc-comments`, which needs JDKs as `just javac` does, and the corpus as `just javac-corpus` does. `just record-doc-comments` records the answers: read their diff                                          |
| The documentation of a public item                                                                                               | `just docs`, and the crate's tests when an example changed                                                                                                                                                       |
| What `ferr` prints, or how it exits                                                                                              | The tests of `ferrocup_cli`, then read each changed snapshot in the diff, and run `cargo run -- <arguments>` yourself                                                                                            |
| A `Cargo.toml`, `Cargo.lock` or `deny.toml`                                                                                      | `just dependencies`, or `just check-tools` with `stable` or `nightly` for the one under `tools/`, and `just advisories` when a dependency was added or moved                                                     |
| `rust-toolchain.toml`, `clippy.toml`, or the lints                                                                               | `just`                                                                                                                                                                                                           |
| The `justfile`                                                                                                                   | Each recipe you changed, once so that it passes and once so that it must fail                                                                                                                                    |
| A workflow or an action in `.github/`                                                                                            | `actionlint` and `zizmor .github`, where they are installed, and `just test-title` for the check of a title. Only a run on GitHub shows that a workflow works, so say when there was none                        |
| `package.json` or `pnpm-workspace.yaml`                                                                                          | `pnpm install`, then read the diff of `pnpm-lock.yaml`, then `just`. A new version of `oxfmt` is a change of its own, with the files it formats differently                                                      |
| Markdown, JSON, YAML or TOML                                                                                                     | `just format`, then read the result back                                                                                                                                                                         |
| Markdown                                                                                                                         | Read the result back, and check that every relative link and anchor you added or moved resolves                                                                                                                  |
| A hook in `.claude/hooks/`                                                                                                       | `bash -n` on the script, then pipe it a sample tool call as JSON and read what it prints                                                                                                                         |
| `.claude/settings.json`                                                                                                          | Parse it as JSON, and read the permission lists back                                                                                                                                                             |

## Rules

- **Reuse a passing result** until something it depends on changes. Making a commit doesn't
  invalidate it.
- **Read the output; don't just check the exit code.** A test run that ran no tests has not passed:
  if a filter matched nothing, it is wrong.
- **Say what you checked.** In your summary, list exactly which checks you ran and how, and which
  you skipped.
- **Check each commit, not just the last one,** when a branch has more than one. Every commit must
  stand alone (see AGENTS.md, "Commits and PRs").
