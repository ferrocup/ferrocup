# Roadmap: the milestones, in order

This document lists what is built, and in what order. Where it disagrees with
[the product document](product.md) or [the architecture document](architecture.md), they are right
and this one changes.

The order is chosen to reach a working `ferr fmt` first. After that come the editor, the first
release, the linter, then the names declared in one file, and last the parts that give rules the
names and types of a whole project. A part is built close to what first uses it: names and types
wait for the rules that need them, and a release waits until there is a formatter to release.

There are no dates.

## The milestones

| No. | Milestone               | What a person can do when it is done                                                                                                                          | Needs | State       |
| --- | ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----- | ----------- |
| 1   | Groundwork              | Build Ferrocup and run `ferr --version`                                                                                                                       |       | In progress |
| 2   | Java syntax             | Nothing new: the parser is checked, not yet used                                                                                                              | 1     | Not started |
| 3   | Configuration and files | See the settings Ferrocup would use for any path                                                                                                              | 1     | In progress |
| 4   | Formatter               | Format a project from the command line                                                                                                                        | 2, 3  | In progress |
| 5   | Editor                  | Format on save in VS Code                                                                                                                                     | 4     | Not started |
| 6   | First release           | Install Ferrocup and follow its guide                                                                                                                         | 5     | Not started |
| 7   | Linter                  | Lint a project with the first rules, and fix what can be fixed                                                                                                | 5, 6  | Not started |
| 8   | Names in one file       | Lint with rules that need to know what a name in a file refers to                                                                                             | 7     | Not started |
| 9   | Project analysis        | Nothing new yet: the rules that need names and types of a whole project are built and checked, and a person can use them once a build tool integration exists | 8     | Not started |

## How a milestone is written

Each has three parts:

- **Decides first:** the open questions it must answer before the code that depends on them. Most
  are answered in design documents. A choice of tool is answered at the start of the change that
  adds the tool. A number that must be measured is set by the change that measures it, and until
  then the code uses a value marked as not final. The list here names the main questions. Others are
  found as the milestone is worked, and each is answered in the same way.
- **Builds:** what it adds. A crate's design document is written at the start of the milestone that
  builds the crate, and approved before the crate's code. So the crates of milestones 7, 8 and 9
  have no design document yet.
- **Done when:** what must be true for it to be called done.

## 1. Groundwork

**Decides first**

- Nothing is left to decide here. What replaces a character that can't be shown as it is, in a line
  of source that is printed, is answered in
  [the design document for diagnostics](design/diagnostics.md).

**Builds**

- The Cargo workspace, pinned to the latest stable Rust toolchain, with a strict lint policy. Its
  version starts at 0.0.1.
- One command that runs every default check, run with `just`. `cargo-deny` checks dependencies and
  their licenses.
- CI on GitHub Actions that runs that command on Linux and Windows for every pull request and every
  push to `main`, and on macOS by hand, and every night when the newest commit on `main` has not
  passed there yet. The checks that are not default ones run at the same times: on Linux or Windows
  for changes, and those that are made on macOS too in the nightly run there. The fuzz targets run
  on Linux, at night as on macOS. A custom action checks a pull request's title.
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

How a comment is classified as leading, trailing or dangling, and which comment is a declaration's
documentation comment, is answered in
[the design document for where a comment belongs](design/comments.md). The inputs of the benchmarks
are answered in [the design document for the benchmarks](design/benchmarks.md).

**Builds**

- The lexer: every token of every supported version, Unicode escapes, and whitespace and comments as
  tokens of their own.
- The tree, and a builder that refuses a tree that doesn't cover every byte of the file.
- The parser, with error recovery, and an error that names the version a newer construct needs.
- The note that says how many syntax errors of one file are not shown, in the text form of a
  diagnostic, since the parser is the first thing that can report thousands of problems for one
  file.
- Comment classification, and the parsers for the inside of documentation comments. Both parsers are
  Ferrocup's own, the one for Markdown comments included. The one for traditional comments is
  written from what the JDK gives when it is run. The one for Markdown comments starts from
  CommonMark and takes on the JDK's adjustments to it, which are learned by running the JDK.
- The comparison of both documentation comment parsers with the JDK, which is run on the same
  comments.
- The comparison with javac: on hand-written inputs, on a corpus, and on corpus files broken one
  token at a time. It runs at Java 8, 11, 17, 21 and 25, and at the newest release, now 27, and at
  each version it runs that version's own javac, on a pinned JDK of that version. A hand-written
  input may also be compared at other versions, where a reading changes between two of these. The
  corpus starts as the latest release of Apache Commons Lang, pinned, and is likely to grow.
- The two workspaces under `tools/`, each made with its first member.
- The generator of the tree's typed views, the tool that makes the identifier tables from Unicode's
  data files, and the tool that fetches the corpus.
- The check of each identifier table against a JDK of every Java version from 8 to the newest. In CI
  the JDKs come from the `actions/setup-java` action: the Eclipse Temurin build, then Azul Zulu,
  then Amazon Corretto, whichever first has the version, also for macOS on ARM64 where one of them
  does.
- Fuzzing for the lexer, the parser and the documentation comment parsers.
- Benchmarks for lexing, for parsing, and for the parsing of documentation comments, run by a
  harness of Ferrocup's own. Memory is measured with time.

**Done when**

- Properties 1 to 3 of [the architecture document](architecture.md#how-correctness-is-shown) hold on
  the corpus at every version compared, and each difference from javac is written down.
- The documentation comment parsers are compared with the JDK on the corpus, and on hand-written
  comments for a form the corpus lacks, and each difference is written down.
- Each fuzz target runs for 3 minutes without a finding.
- The speed of lexing, of parsing and of the parsing of documentation comments, and the memory each
  uses, are measured and written down.

## 3. Configuration and files

**Decides first**

The codes that an editor shows for the problems of a `ferrocup.toml` are in
[the design document for the configuration](design/config.md). What is done when a write to a file
stops part way is answered in [the design document for the workspace](design/workspace.md).

**Builds**

- `ferrocup_config`: reads the text, reports every problem with its position, and works out the
  settings for a path. TOML is read with the `toml` crate, its parser alone, and a path is matched
  against a pattern with the `globset` crate. The keys of this milestone are `ferrocup-version`,
  `java-version`, `include` and `exclude`. Each later milestone adds its own: milestone 4 the keys
  of the `formatter` table, which [the product document](product.md#the-formatter) lists, milestone
  7 the keys of the `linter` table, and milestone 9 the keys for a project.
- `ferrocup_workspace`: finds Java files, skips the ones that `.gitignore` files ignore as
  [the product document](product.md#files) describes, reads them, writes them, and runs work in
  parallel. Each file's result is passed on as soon as it is ready. It also takes a stop flag from a
  command, and starts no write once the flag is set. Milestone 4 sets the flag when an interrupt is
  caught.
- The tool that records what Git ignores for a set of cases written for Ferrocup, so that the
  matching of `.gitignore` patterns is tested against Git's own answers with no Git in the default
  tests.
- `ferr config`, which prints the settings for a path in TOML, with each default marked by a
  comment, and says whether the path is left out and whether a `.gitignore` file or the
  configuration leaves it out.
- Fuzzing for the text of a configuration file and for the text of a `.gitignore` file.

**Done when**

- `ferr config` answers for any path in a project, on all three platforms.
- Each fuzz target runs for 3 minutes without a finding.
- A configuration with several mistakes reports all of them at once. Two mistakes are the
  exceptions, and each is reported alone: one in the TOML itself, because no key can be checked
  until the text can be read, and a `ferrocup-version` that names another version than the `ferr`
  that reads it.

## 4. Formatter

**Decides first**

- Every departure from the style of google-java-format that is not yet in the table of
  [the design document for the formatter's style](design/format-style.md).

Each rewrite beyond layout, and why it is safe, is answered in that design document. How expected
outputs are produced, and how they are compared with the reference tool, is answered in
[the design document for the formatter](design/formatter.md).

**Builds**

- The document model and the printer.
- The layout rules, one area of the language at a time.
- The formatter's options, which [the product document](product.md#the-formatter) lists.
- The ordering of imports and the removal of unused ones.
- The reordering of modifiers, and the reflow of long strings.
- The removal of tokens that add nothing, and the move of a text block's content.
- Four of the six rewrites that the guide asks for and the reference tool does not make: the order
  of a module's directives, braces, the uppercase `L`, and the order of block tags.
- Comments that turn formatting off for a region.
- The reflow of documentation comments.
- Minimal edits, and formatting of a range.
- The checks of properties 4 and 5. The check of property 5 is a crate of its own,
  `ferrocup_java_format_check`, which the formatter does not depend on.
- `ferrocup_engine`, and `ferr fmt`, which formats files in place, checks without writing, reads
  standard input and formats a range.
- The limit on the syntax errors shown for one file, which `ferrocup_engine` applies.
- The catching of an interrupt, so that `ferr fmt` finishes the file it is writing and starts no
  other.
- A test of the built `ferr` on deeply nested input, which shows that the threads it starts have the
  large stack.
- The tool that fetches the reference formatter and checks its hash, with the `sha2` crate.
- Fuzzing for the formatter and for `ferrocup_engine`.
- A benchmark for formatting, and one that times `ferr fmt` itself. Memory is measured.

**Done when**

- Properties 4 and 5 hold on the corpus.
- Property 6 holds for `ferr fmt` on all three platforms and at any number of threads. Its editor
  half waits for milestone 5.
- The comparison with the reference tool is measured, and every remaining difference is a listed
  departure.
- `ferr fmt` formats a project in place, and can report unformatted files without writing.
- Each fuzz target runs for 3 minutes without a finding.
- The speed of formatting, and the memory it uses, are measured and written down.

## 5. Editor

**Decides first**

- Nothing is left to decide here. Which messages of the editor protocol the language server needs
  beyond the requests listed below is answered in
  [the design document for the language server](design/language-server.md).

**Builds**

- `ferr lsp`, over standard input and output: the opening exchange and the shutdown, open documents
  kept in step with the editor as they are opened, changed and closed, formatting of a file and of a
  range, and the problems of an open `ferrocup.toml`. The server never writes a file. The types of
  the protocol's messages come from the `gen-lsp-types` crate, pinned to one version, and its JSON
  is read and written with `serde` and `serde_json`.
- The VS Code extension, written in TypeScript, checked with the TypeScript compiler and bundled
  with Rolldown. It is built on the language client library that VS Code's makers publish, with the
  type packages for VS Code's interface and for the runtime.
- Fuzzing for the language server: its framing, and whole sessions.
- A test of the built `ferr lsp` on deeply nested input, which shows that its workers have the large
  stack.
- A benchmark for the language server.

**Done when**

- The language server's edits for a text give the bytes of `ferr fmt` for the same text, and
  formatting a file in VS Code saves those bytes when the file is UTF-8 with no byte-order mark and
  the configured line ending is LF or CRLF. That is the editor half of property 6.
- Each fuzz target runs for 3 minutes without a finding.
- The speed of the language server is measured and written down.

## 6. First release

**Decides first**

- Nothing is left to decide here. How versions are numbered, and what stays the same between them
  before 1.0.0, is answered in [the design document for a release](design/release.md).

**Builds**

- The eight release builds of [the product document](product.md#releases), and the job that runs all
  of them and compares the runs.
- The tool that signs a release, with the `p384` crate, the tool that checks and packs one, the
  attestation of each build, and the check of a download in the VS Code extension, as
  [the product document](product.md#how-a-download-is-checked) describes them.
- The last two stages of the release job. One publishes the builds, and the next sends the VS Code
  extension to its registries, each where
  [the product document](product.md#where-a-release-is-published) says. It publishes with each
  registry's own tool, `@vscode/vsce` and `ovsx`, each pinned to one version.
- The checks that refuse a build that needs too much. They read a glibc build with the runner's own
  `readelf`, a macOS build with the runner's own `otool`, `nm` and `codesign`, and a Windows build
  with `llvm-readobj`, from the `llvm-tools` component of the pinned toolchain. Archives are made
  and opened with the runner's own `tar`, `zip` and `unzip`.
- The release notes, and the checks that `ferr` never uses the network. One of them runs `ferr`
  under `strace` on Linux.
- A dry run of the release job, which goes through every stage that publishes nothing.
- The tool that lists the notices for the licenses of what Ferrocup is built from, the notices, and
  `ferr licenses`, which prints them with the licenses Ferrocup is offered under.
- The user guide. Its examples are run as tests.

**Done when**

- All twelve runs of the release builds give the same results.
- A dry run of the release job passes, and the maintainer has published the first release.
- A person who has only the guide can install Ferrocup and format a project.

## 7. Linter

**Decides first**

- How rules are named, their levels, and which are on by default, with the keys of the `linter`
  table of `ferrocup.toml` that set them.
- The shape of the JSON output.
- The exit codes of `ferr lint`.
- The first rules.
- How the language server tells an extension the state of each document, such as why a file was not
  formatted or linted.

**Builds**

- `ferrocup_java_lint`: one walk of the tree per file, suppressions, and safe fixes.
- Fixing in rounds, in `ferrocup_engine`: lint, apply, parse and lint again until no fix is left,
  for up to ten rounds. A round that leaves a syntax error, or a text of more bytes than a `u32` can
  count, is dropped, and the last text that parsed is kept.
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

## 8. Names in one file

A name is resolved to its declaration where the file alone shows which one it is. Where another file
could change the answer, there is none. A project needs no model file and no new key of
`ferrocup.toml` for this.

**Decides first**

- What counts as shown by one file alone.
- The first rules that need it.

**Builds**

- `ferrocup_java_semantic`: the declarations and scopes of one file, and the resolving of a name to
  one of them.
- The rules that need only that.

**Done when**

- Where Ferrocup says what a name refers to, it agrees with javac on the corpus.
- A rule stays silent where the answer is unknown.

## 9. Project analysis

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

- `ferrocup_java_classfile` and `ferrocup_java_project`.
- `ferrocup_java_semantic`, extended to the names of a whole project and to types.
- The reading of a project's model file, which a build tool writes and which describes the project's
  sources, its dependencies and its JDK.
- The rules that need names and types.
- A report of the files whose analysis was incomplete.

**Done when**

- Where Ferrocup gives a name or a type, it agrees with javac on the corpus.
- A rule stays silent where the answer is unknown.

## Beside the milestones: the playground

The playground is a page on Ferrocup's site that formats Java in the browser, as
[its design document](design/playground.md) describes. It is built now, before the site exists, so
that a change that would keep the formatter from running in a browser is seen when it is made. It
needs milestone 4.

**Builds**

- `ferrocup_wasm`, with the `wasm-bindgen` crate, and its tool of the same version.
- The page, in `playground/`, with links that hold the code and the configuration.
- The checks that the engine builds for the browser, and that the module gives the bytes of
  `ferr fmt`. They are default checks.
- The tests of the page with Playwright, in Chromium, Firefox and WebKit, which CI runs for each
  change.
- The list of the module's license notices.

**Done when**

- The tests with Playwright pass in all three browsers, on a page built from the checkout.

The site is published after milestone 6, because the published page is built from a release.

## Beside the milestones: the extension on the web

The VS Code extension gets a web version beside the desktop one, as
[its design document](design/vscode-extension.md#a-desktop-and-a-web-version) plans. The module
ships inside the package, as the maintainer decided. The rest of the plan is proposed; not yet
approved by the maintainer. It needs milestone 5 and the playground.

**Decides first**

- The open questions about the web version in that document.

**Builds**, in this order

- The extension's code divided into what both versions share, what needs Node and what needs a
  browser, with no change in what the extension does.
- What an editor needs of `ferrocup_wasm`: edits, a range, and the problems of a `ferrocup.toml`.
- The web version, in the same package, with its entry in the manifest and its notices.
- The test in VS Code in a browser, which CI runs too.

**Done when**

- The module's edits are those of `ferr lsp` for every Java file in the repository.
- Formatting and saving works in VS Code in Chromium, Firefox and WebKit.
- The tests of the desktop version pass, with no expectation changed.

## Beside the milestones: commands in the editor

The VS Code extension gets three commands that run `ferr` for a person who has only the extension,
as [its design document](design/vscode-extension.md#commands-that-run-ferr) plans. The maintainer
approved them. They need milestones 5 and 6.

**Builds**, in this order

- Starting the checked `ferr` of a project for something other than a server.
- Create ferrocup.toml, and its button in the message that no `ferrocup.toml` applies.
- Format Project and Show Settings for This File.
- With each, its part of the user guide.

**Done when**

- The checks of the commands in that document pass in a real VS Code on all three platforms.

## Beside the milestones: settings by path

A `ferrocup.toml` sets keys for some of its paths in `overrides`, as
[the design document for the configuration](design/config.md#overrides) describes. The maintainer
approved them. They need milestones 5 and 6, and the playground.

**Builds**

- The `overrides` list in `ferrocup_config`, with its problems, and its part of the fuzz target
  `config`.
- The settings of each path in `ferr fmt`, `ferr config`, the language server and the playground.
- Their part of the user guide.

**Done when**

- A file that an override matches is formatted with its settings, by `ferr fmt` and from an editor,
  and `ferr config` prints them.

## Beside the milestones: a plugin for IntelliJ

A plugin formats Java in IntelliJ IDEA with `ferr`, and gives the bytes of `ferr fmt`. The
maintainer wants it before the official release. It needs milestones 5 and 6.

**Decides first**, in a design document of its own

- How the plugin runs `ferr`: as the language server, or to format standard input.
- Which IDEs and which of their versions it supports.
- How it gets the version of `ferr` that the project's `ferrocup.toml` names, and checks the
  download.
- Its identifier, and where it is published.

**Builds**

- The plugin, which formats a file and a selection.
- Its part of the release job, and of the user guide.

**Done when**

- Formatting and saving a file in IntelliJ IDEA saves the bytes of `ferr fmt`, on all three
  platforms.

## Beside the milestones: a pre-commit hook

A project that uses [pre-commit](https://pre-commit.com/) can add a hook that formats the Java files
of a commit with `ferr fmt`. The maintainer wants it before the official release. It needs
milestone 6.

**Decides first**, in a design document of its own

- Which repository defines the hook.
- How the hook gets `ferr` and checks the download, and how the version it runs is kept the same as
  the one `ferrocup.toml` names.
- The identifier of the hook.

**Builds**

- The hook.
- Its part of the user guide.

**Done when**

- With the hook in a project, a commit with an unformatted Java file is stopped and the file is
  formatted, on all three platforms.

## Later, not ordered

- Integrations with build tools. Each writes a project's model file, so the rules that need names
  and types can be used once milestone 9 is done and one integration exists. Their check of a
  download runs on Java 8 with nothing added. Each reads the version of Ferrocup that the project's
  `ferrocup.toml` names, as an editor's extension does, so that every person and CI run the same
  one.
- What 1.0.0 promises, above all for the formatter's output. It is decided before the first release
  whose first number is 1.
- The other two rewrites that the guide asks for: a special escape in place of an octal or a Unicode
  one in a literal, and one variable in a declaration with no C-style arrays. Each is built once its
  key, and whether it is on by default, is decided.
- The rest of the rule catalog.
