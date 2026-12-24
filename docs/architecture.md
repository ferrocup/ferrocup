# Architecture: the parts and the rules between them

This document names the parts Ferrocup is built from and the rules that hold across all of them.
Where it disagrees with [the product document](product.md), that one is right and this one changes.

Nothing described here is built yet. [The roadmap](roadmap.md) gives the order it is built in. Each
part is covered by a design document before its code is written, unless the roadmap says why it
needs none, and that document holds the detail. A design document is `docs/design/<component>.md`.

## The crates

Each crate depends only on crates above it in this table.

| Crate                     | What it is for                                                                                                        | Milestone |
| ------------------------- | --------------------------------------------------------------------------------------------------------------------- | --------- |
| `ferrocup_text`           | Offsets and ranges, source text, the index of lines, text edits                                                       | 1         |
| `ferrocup_java_version`   | The Java versions Ferrocup knows                                                                                      | 1         |
| `ferrocup_diagnostics`    | One form for every error and finding, and how it is shown                                                             | 1         |
| `ferrocup_java_lexer`     | Java source text to tokens                                                                                            | 2         |
| `ferrocup_java_syntax`    | The syntax tree, how it is read, and where each comment belongs                                                       | 2         |
| `ferrocup_java_parser`    | Tokens to a tree, with error recovery                                                                                 | 2         |
| `ferrocup_java_doc`       | The inside of documentation comments                                                                                  | 2         |
| `ferrocup_config`         | Reads the text of `ferrocup.toml` and works out the settings for a path                                               | 3         |
| `ferrocup_workspace`      | Finds, reads and writes files, and runs work in parallel                                                              | 3         |
| `ferrocup_java_format`    | The formatter                                                                                                         | 4         |
| `ferrocup_java_classfile` | Reads declarations from compiled classes                                                                              | 8         |
| `ferrocup_java_project`   | What a project is made of: its sources, its dependencies and its JDK, read from a model file that a build tool writes | 8         |
| `ferrocup_java_semantic`  | Names and types                                                                                                       | 8         |
| `ferrocup_java_lint`      | Runs rules, and handles suppressions and fixes                                                                        | 7         |
| `ferrocup_java_rules`     | The rules                                                                                                             | 7         |
| `ferrocup_engine`         | Every decision about one file's result                                                                                | 4         |
| `ferrocup_lsp`            | The language server                                                                                                   | 5         |
| `ferrocup_cli`            | The `ferr` binary                                                                                                     | 1         |

The crates are not published. Their names are internal and may change.

The maintainer approves the crates in this table by approving this document, so the change that adds
one does not ask again. A crate that is not in the table needs the maintainer's yes first.

Three boundaries in this table carry most of the design:

- **A reader of the tree depends on `ferrocup_java_syntax` alone,** never on the parser. The
  formatter and every rule read a tree; none of them cares how it was made.
- **`ferrocup_workspace` is the only crate that touches the file system.** Every other crate takes
  text and returns values, so it gives the same answer in a test, on the command line and in an
  editor that holds unsaved text.
- **`ferrocup_engine` is shared by `ferrocup_cli` and `ferrocup_lsp`.** Whether a file is formatted,
  skipped or reported is decided once, so the two cannot drift apart.

## Rules that hold everywhere

- **Positions are byte offsets.** A position is a `u32` offset into UTF-8 text. Other units are
  worked out at the edges.
- **A file is checked before it is read as Java.** A file that isn't UTF-8, starts with a byte-order
  mark, or has more bytes than a `u32` can count is refused: it is reported and left as it is.
- **A file may use any line ending.** A line feed, a carriage return, and a carriage return followed
  by a line feed each end a line, and one file may hold more than one of them. A line terminator
  written as a Unicode escape ends a line too, where the lexer translates Unicode escapes, as
  sections 3.3 and 3.4 of the Java Language Specification say. The escape itself stays in the file's
  text, and the tree gives it back unchanged. It does not start a new line for a line number: a line
  number counts the line endings in the file's bytes, as javac's does. The formatter writes the line
  ending the configuration names, whatever the file used.
- **A column has no single unit.** Each place that shows or sends a column uses the unit that place
  needs, and `ferrocup_text` gives each unit.
  - **The marker under a line of source in a terminal** is placed by display cells of the line as it
    is printed. Before the line is printed, each tab becomes four spaces, and a control or
    bidirectional character becomes something visible. The width of each character comes from the
    `unicode-width` crate, with its default features off, and the widths are added up.
  - **A line and column that a terminal or editor can open** counts UTF-16 code units from 1, and a
    tab counts as one.
  - **An editor** is answered in the unit its protocol asks for.
- **The tree is lossless and immutable.** Every byte of a file is in exactly one token, whitespace
  and comments included, so the file can be written back exactly. A tree is never changed after it
  is built.
- **Every change to a file is an edit to its text.** The formatter and a rule's fix each give text
  edits, and none of them builds or changes a tree. A new tree comes only from parsing the new text
  from the start, so every position in a tree is an offset into the one text it was parsed from.
- **Fixes are applied in rounds.** `ferrocup_engine` lints a file, applies the fixes of that round,
  parses the new text and lints it again, until no fix is left or ten rounds are done. Within a
  round, fixes are taken in the order they start, and one that overlaps, touches or sits inside a
  fix already taken waits for the next round. If a round leaves a syntax error, that round is
  dropped and the last text that parsed is kept. `ferrocup_java_lint` never parses: it reads a tree
  and gives findings and fixes.
- **The tree is flat.** Its nodes and tokens live in arrays, and are named by index. Walking a tree
  or dropping one never recurses, so deep nesting cannot overflow the stack there.
- **Typed views are generated.** One description of the grammar produces the kinds of node and the
  typed accessors over them. The description is one file in the repository, in a format of
  Ferrocup's own. It says what shape the tree has, and is not the parser. The generator is written
  in Rust and lives in `tools/`. The generated code is committed, and a check fails when it is out
  of date.
- **Identifier characters come from Unicode's data files.** The table for a Java version is made
  from the Unicode version that the JDK of that version ships with. Section 3.1 of that version's
  Java Language Specification gives it: it names the version, or points to the documentation of the
  class `Character`, which does. A tool written in Rust, in `tools/`, makes the tables from the data
  files. The data files and the tables are both committed, with Unicode's license text beside them.
  The tool downloads a data file only when an option asks it to, so a new file never arrives by
  accident.
- **Tooling lives in `tools/`.** What is not part of what ships lives there, and is not part of the
  main workspace: the generator, the tool that makes the identifier tables, the tool that signs a
  release, the tool that fetches the corpus, the fuzz targets, and the small Java programs that run
  a JDK for a check. `tools/` has two workspaces: one for everything that builds on stable Rust,
  which holds the generator and the three tools, and one for everything that needs nightly Rust,
  which holds the fuzz targets. The one command that runs every default check runs them on both, as
  well as on the main workspace.
- **The parser is written by hand.** It is recursive descent with error recovery. It does not
  backtrack, and its work grows linearly with the size of the file.
- **Deep nesting has a limit.** Code that recurses over nested Java, such as the parser, runs on a
  thread with a large stack, and the stack is not grown as it runs. Nesting deeper than a fixed
  limit is reported as an error and not followed.
- **No `unsafe` code.**
- **Library crates never panic, print or exit.** They return typed errors. Only `ferrocup_cli` and
  `ferrocup_lsp` write to standard output or standard error.
- **Configuration is a function of text.** The settings for a path follow from the path and the text
  of the configuration files alone.
- **Files are processed in parallel.** Each file's result is the same at any number of threads. The
  order in which files are reported may differ from one run to the next, so no result is held back
  to wait for another file. What is reported for one file stays together. There is no async runtime.
- **Default tests are self-contained.** They need no network, no JVM and no fetched files.
  Comparisons with outside tools are separate checks that are asked for.
- **Dependencies are few.** Each is approved by the maintainer before it is added. A dependency that
  this document, the product document or the roadmap names is approved by the maintainer's approval
  of that document, so the change that adds it does not ask again.

## How correctness is shown

What Ferrocup must get right is written as numbered properties, each with a check. Where an outside
tool can give the answer, the check asks it. Property 5 is how the product document's promise that
formatting keeps the program is checked.

| No. | Property                                                                                                                                                                                                                                                                 | Checked by                                                                                                     |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------- |
| 1   | A tree's text is the file's text, byte for byte. The tree of a documentation comment gives back the comment's text in the same way                                                                                                                                       | Property tests, fuzzing, and a run over the corpus                                                             |
| 2   | No input makes Ferrocup crash or hang                                                                                                                                                                                                                                    | Fuzzing, tests of deep nesting                                                                                 |
| 3   | The parser accepts what javac's parser accepts and rejects what it rejects. Where both accept, their tokens and the shapes of their trees agree. The documentation comment parsers are compared with the JDK's on the same comments, and each difference is written down | Running javac, and the JDK's reading of documentation comments, on the same inputs and comparing               |
| 4   | Formatting a formatted file changes nothing                                                                                                                                                                                                                              | Formatting the result again and comparing, and fuzzing                                                         |
| 5   | Formatting keeps the program and its comments, apart from the safe rewrites the style lists                                                                                                                                                                              | Parsing the result and comparing the two trees, comments included, in a check written apart from the formatter |
| 6   | Each file's result is the same from the command line and an editor, on every platform, at any number of threads                                                                                                                                                          | Tests that run both and compare, whatever order the files are reported in                                      |

Later milestones add properties for rules, names and types. A property keeps its number once code
cites it.

- **An outside tool is run, never read.** What javac or another tool does is learned by running it,
  on inputs written for Ferrocup and on fetched test input.
  [The provenance rules](agents/provenance.md) say what else may be used.
- **Every known difference is written down,** one case at a time, with the reason Ferrocup differs.
- **An outside tool is pinned to a version,** fetched when a check needs it, and never committed.
- **Fetched test input comes from an unrelated project, and is never committed.** Code of a project
  that is not related to lexing, parsing, formatting or linting may be fetched and used as test
  input, so long as that project's license allows it, and the corpus is made of such code. A fetched
  file may be read, to find out why Ferrocup differs on it. When a test needs to be added from a
  fetched file, it is first reduced to a minimal case that is not related to the source it came
  from, and the reduced case does not name that source.

## How fuzzing is done

Fuzz targets are built on `libfuzzer-sys` and run by `cargo-fuzz`, on a pinned nightly toolchain.
They are in the workspace for nightly Rust under `tools/`, so the crates that ship stay on stable
Rust. Each fuzz target that covers a feature runs for 30 seconds while the feature is first written
or is changed, and for 3 minutes, without a finding, before the feature or the change is called
done. A fuzz target arrives in the first change of what it covers, so that it is there while the
feature is first written.

## How speed is measured

Lexing, parsing, formatting and linting each have a benchmark, run on a fixed set of inputs. The
numbers are written down, so that a change that makes Ferrocup slower can be seen. No threshold is
set. A benchmark is a check that is asked for, and not a default test.

## Open questions

Each is answered in the milestone named: in a design document, or, for a number that must be
measured, by the change that measures it. When one is answered, the answer is written into this
document and the question is deleted.

| Question                                                                                                     | Decided in  |
| ------------------------------------------------------------------------------------------------------------ | ----------- |
| What is the limit on nesting depth, and how large is the stack? Both are set after measuring what they cost. | Milestone 2 |
