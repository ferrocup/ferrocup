# Roadmap: the milestones, in order

This document lists what is built, and in what order. Where it disagrees with
[the product document](product.md) or [the architecture document](architecture.md), they are right
and this one changes.

The order is chosen to reach a working `ferr fmt` first. After that come the editor, the first
release, the linter, and last the parts that give rules the names and types of a whole project. A
part is built close to what first uses it: names and types wait for the rules that need them, and a
release waits until there is a formatter to release.

There are no dates.

## The milestones

| No. | Milestone               | What a person can do when it is done                                                                                                       | Needs | State       |
| --- | ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ | ----- | ----------- |
| 1   | Groundwork              | Build Ferrocup and run `ferr --version`                                                                                                    |       | Not started |
| 2   | Java syntax             | Nothing new: the parser is checked, not yet used                                                                                           | 1     | Not started |
| 3   | Configuration and files | See the settings Ferrocup would use for any path                                                                                           | 1     | Not started |
| 4   | Formatter               | Format a project from the command line                                                                                                     | 2, 3  | Not started |
| 5   | Editor                  | Format on save in VS Code                                                                                                                  | 4     | Not started |
| 6   | First release           | Install Ferrocup and follow its guide                                                                                                      | 5     | Not started |
| 7   | Linter                  | Lint a project with the first rules, and fix what can be fixed                                                                             | 5, 6  | Not started |
| 8   | Project analysis        | Nothing new yet: the rules that need names and types are built and checked, and a person can use them once a build tool integration exists | 7     | Not started |

## How a milestone is written

Each has three parts:

- **Decides first:** the open questions it must answer before the code that depends on them. Most
  are answered in design documents. A choice of tool is answered at the start of the change that
  adds the tool. A number that must be measured is set by the change that measures it, and until
  then the code uses a value marked as not final. The list here names the main questions. Others are
  found as the milestone is worked, and each is answered in the same way.
- **Builds:** what it adds.
- **Done when:** what must be true for it to be called done.

## 1. Groundwork

**Decides first**

- What replaces a character that can't be shown as it is, in a line of source that is printed.
- The exit codes of `ferr` when no command runs.

**Builds**

- The Cargo workspace, pinned to the latest stable Rust toolchain, with a strict lint policy.
- One command that runs every default check, run with `just`. `cargo-deny` checks dependencies and
  their licenses.
- CI on GitHub Actions that runs that command on Linux, macOS and Windows, and a custom action that
  checks a pull request's title.
- `oxfmt` for the files that aren't Rust, with its settings in a JSON file at the root of the
  repository. It is pinned in a `package.json` file and installed with `pnpm`.
- `ferrocup_text`, `ferrocup_java_version` and `ferrocup_diagnostics`. Snapshot tests use
  `expect-test`, and property tests use `proptest`. `ferrocup_java_version` is small enough to need
  no design document: it holds the list of Java versions that
  [the product document](product.md#java) names.
- The frame of `ferr`: arguments read with `lexopt`, help, version, exit codes, one layer that all
  output goes through, and a report when Ferrocup itself fails.

**Done when**

- The one command passes in CI on all three platforms.
- `ferr --help` and `ferr --version` run from the built binary.
- Every crate has tests.

## 2. Java syntax

**Decides first**

- The limit on nesting depth and the size of the stack, after measuring what they cost.
- How a comment is classified as leading, trailing or dangling, and which comment is a declaration's
  documentation comment.
- What runs the benchmarks, and on which inputs.

**Builds**

- The lexer: every token of every supported version, Unicode escapes, and whitespace and comments as
  tokens of their own.
- The tree, and a builder that refuses a tree that doesn't cover every byte of the file.
- The parser, with error recovery, and an error that names the version a newer construct needs.
- Comment classification, and the parsers for the inside of documentation comments. Both parsers are
  Ferrocup's own, the one for Markdown comments included. The one for traditional comments starts
  from the JDK's specification of documentation comments. The one for Markdown comments starts from
  CommonMark and takes on the JDK's adjustments to it, which are learned by running the JDK.
- The comparison of both documentation comment parsers with the JDK, which is run on the same
  comments.
- The comparison with javac: on hand-written inputs, on a corpus, and on corpus files broken one
  token at a time. It runs at Java 8, 11, 17, 21 and 25, and at the newest release, now 27. The
  corpus starts as the latest release of Apache Commons Lang, pinned, and is likely to grow.
- Fuzzing for the lexer, the parser and the documentation comment parsers.
- Benchmarks for lexing and parsing.

**Done when**

- Properties 1 to 3 of [the architecture document](architecture.md#how-correctness-is-shown) hold on
  the corpus at every version compared, and each difference from javac is written down.
- The documentation comment parsers are compared with the JDK on the corpus, and each difference is
  written down.
- Each fuzz target runs for 3 minutes without a finding.
- The speed of lexing and parsing is measured and written down.

## 3. Configuration and files

**Decides first**

- The keys of `ferrocup.toml` that this milestone already knows about. Each later milestone adds its
  own: milestone 4 the keys of the `formatter` table, milestone 7 the keys of the `linter` table,
  and milestone 8 the keys for a project.
- What is done when a write to a file stops part way.
- The exit codes of `ferr config`.

**Builds**

- `ferrocup_config`: reads the text, reports every problem with its position, and works out the
  settings for a path.
- `ferrocup_workspace`: finds Java files, skips the ones that `.gitignore` files ignore as
  [the product document](product.md#files) describes, reads them, writes them, and runs work in
  parallel. Each file's result is passed on as soon as it is ready.
- `ferr config`, which prints the settings for a path in TOML, with each default marked by a
  comment, and says whether the path is left out and whether a `.gitignore` file or the
  configuration leaves it out.

**Done when**

- `ferr config` answers for any path in a project, on all three platforms.
- A configuration with several mistakes reports all of them at once.

## 4. Formatter

**Decides first**

- Every departure from the style of google-java-format.
- What each option of the formatter is called, its values and its default. The options are the keys
  of the `formatter` table of `ferrocup.toml`.
- Each rewrite beyond layout, and why it is safe.
- The unit a line's length is counted in.
- The comments that turn formatting off for a region.
- How expected outputs are produced, and how they are compared with the reference tool.
- The exit codes of `ferr fmt`.

**Builds**

- The document model and the printer.
- The layout rules, one area of the language at a time.
- The formatter's options, which [the product document](product.md#the-formatter) lists.
- The ordering of imports and the removal of unused ones.
- The reordering of modifiers, and the reflow of long strings.
- Comments that turn formatting off for a region.
- The reflow of documentation comments.
- Minimal edits, and formatting of a range.
- The checks of properties 4 and 5. The check of property 5 is written apart from the formatter.
- `ferrocup_engine`, and `ferr fmt`, which formats files in place, checks without writing, reads
  standard input and formats a range.
- A benchmark for formatting.

**Done when**

- Properties 4 and 5 hold on the corpus.
- Property 6 holds for `ferr fmt` on all three platforms and at any number of threads. Its editor
  half waits for milestone 5.
- The comparison with the reference tool is measured, and every remaining difference is a listed
  departure.
- `ferr fmt` formats a project in place, and can report unformatted files without writing.
- The speed of formatting is measured and written down.

## 5. Editor

**Decides first**

- Which messages of the editor protocol the language server needs beyond the requests listed below.
- How problems in `ferrocup.toml` reach the editor.
- How the server says that a Java file was not understood, if it says so at all.
- The exit codes of `ferr lsp` beyond 0 and 1.

**Builds**

- `ferr lsp`, over standard input and output: the opening exchange and the shutdown, open documents
  kept in step with the editor as they are opened, changed and closed, formatting of a file and of a
  range, and problems in `ferrocup.toml`. The server never writes a file.
- The VS Code extension.

**Done when**

- Formatting a file in VS Code gives the same bytes as `ferr fmt`, which is the editor half of
  property 6.

## 6. First release

**Decides first**

- How versions are numbered, and what stays the same between them.
- The exit codes of `ferr licenses` when it does not succeed.

**Builds**

- The eight release builds of [the product document](product.md#releases), and the job that runs all
  of them and compares the runs.
- The tool that signs a release, the attestation of each build, and the check of a download in the
  VS Code extension, as [the product document](product.md#how-a-download-is-checked) describes them.
- The last step of the release job, which publishes the builds and the VS Code extension where
  [the product document](product.md#where-a-release-is-published) says.
- The notices for the licenses of what Ferrocup is built from, and `ferr licenses`, which prints
  them with the licenses Ferrocup is offered under.
- The user guide. Its examples are run as tests.

**Done when**

- All twelve runs of the release builds give the same results.
- A person who has only the guide can install Ferrocup and format a project.

## 7. Linter

**Decides first**

- How rules are named, their levels, and which are on by default, with the keys of the `linter`
  table of `ferrocup.toml` that set them.
- How a finding is suppressed in source.
- The shape of the JSON output.
- The exit codes of `ferr lint`.
- The first rules.

**Builds**

- `ferrocup_java_lint`: one walk of the tree per file, suppressions, and safe fixes.
- Fixing in rounds, in `ferrocup_engine`: lint, apply, parse and lint again until no fix is left,
  for up to ten rounds. A round that leaves a syntax error is dropped, and the last text that parsed
  is kept.
- `ferrocup_java_rules`: the first rules, which need only the syntax of one file.
- `ferr lint`, with an option that asks for fixes, and findings and fixes in the editor, which the
  language server gives in answer to requests for diagnostics and for code actions. A fix is applied
  only when asked for.
- `--output-format`, the option of `ferr lint` that chooses the output format: `pretty` by default,
  or `json`.
- A benchmark for linting.

**Done when**

- Each rule agrees with the tool it replaces on the corpus, with every difference explained.
- No fix leaves a syntax error, on the corpus or under fuzzing.
- The speed of linting is measured and written down.

## 8. Project analysis

A person can use the rules that need names and types only when two things are done: this milestone,
and one integration with a build tool. Only a build tool writes a project's model file, and the
integrations come later. Until one exists, the rules run in tests, which write their own model
files.

**Decides first**

- How far type analysis goes.
- How `ferr` is told where a project's model file is, and the keys of `ferrocup.toml` that a project
  needs.
- How results are kept up to date as files change in an editor.

**Builds**

- `ferrocup_java_classfile`, `ferrocup_java_project` and `ferrocup_java_semantic`.
- The reading of a project's model file, which a build tool writes and which describes the project's
  sources, its dependencies and its JDK.
- The rules that need names and types.
- A report of the files whose analysis was incomplete.

**Done when**

- Where Ferrocup gives a name or a type, it agrees with javac on the corpus.
- A rule stays silent where the answer is unknown.

## Later, not ordered

- Integrations with build tools. Each writes a project's model file, so the rules that need names
  and types can be used once milestone 8 is done and one integration exists. Their check of a
  download runs on Java 8 with nothing added.
- A plugin for IntelliJ.
- The rest of the rule catalog.
