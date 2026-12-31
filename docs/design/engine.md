# Design: the engine and `ferr fmt`

This document covers `ferrocup_engine`, the crate that makes every decision about one file's result,
and `ferr fmt`, the command that formats the files of a project. Both are built in
[milestone 4, Formatter](../roadmap.md#4-formatter). Where it disagrees with
[the product document](../product.md) or [the architecture document](../architecture.md), they are
right and this one changes.

## What it is for

A person can reach the formatter in three ways: `ferr fmt` on files, `ferr fmt` on standard input,
and an editor through the language server. Each must give the same bytes for the same text, and each
must agree on which files are left alone. That holds only if the decision is made once.

`ferrocup_engine` is where it is made. Given what is known about a path, the file's text, its Java
version and its settings, it says one of three things: the file is skipped, the file is reported and
left as it is, or the file is formatted, with the edits that format it. A fourth answer is not about
the file: Ferrocup itself failed on it. The engine does nothing else. It reads no file, writes no
file, prints nothing and has no mode.

`ferr fmt` is the first caller. It finds the files, hands each to the engine, and does what the
person asked with each result: writes the file, says that it would change, or prints the new text.
The language server is the second caller, in milestone 5. It does the same with an open document.

The formatter, the workspace, the configuration and the frame of `ferr` each have a design document
of their own. This one says only what the engine and the command need from them.

## Already decided

| Decision                                                                                                                                                                                                                                                                                                                                                                 | Recorded in                                                                        |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------- |
| `ferrocup_engine` is shared by `ferrocup_cli`, `ferrocup_lsp` and `ferrocup_wasm`. Whether a file is formatted, skipped or reported is decided once, so they cannot drift apart                                                                                                                                                                                          | The architecture document                                                          |
| `ferrocup_workspace` is the only crate that touches the file system. Library crates never panic, print or exit, and only `ferrocup_cli` and `ferrocup_lsp` write to standard output or standard error                                                                                                                                                                    | The architecture document                                                          |
| A file's result depends only on the file, the Java version and the configuration. It is the same from the command line and from an editor, on every platform, at any number of threads                                                                                                                                                                                   | The product document                                                               |
| A file with a syntax error is reported and left as it is. In an editor, the syntax errors of a Java file are not marked on its text                                                                                                                                                                                                                                      | The product document                                                               |
| A file that is not UTF-8, starts with a byte-order mark, or has more bytes than a `u32` can count is refused: it is reported and left as it is                                                                                                                                                                                                                           | The product document, and the architecture document                                |
| The formatter writes the line ending the configuration names, whatever the file used. It never works out which one a file uses                                                                                                                                                                                                                                           | The product document                                                               |
| A file that a `.gitignore` file ignores is skipped. Which files are skipped depends only on the files, and is the same from the command line and from an editor. A command-line argument turns the skipping off                                                                                                                                                          | The product document                                                               |
| A walk differs in three ways from a file that is named, or open in an editor. It passes over symbolic links, it does not enter a folder named `.git`, and it does not look inside a folder that is left out, so it never reaches a repository or a `ferrocup.toml` nested there, while a file inside it that is named, or open in an editor, is judged from its own root | The product document                                                               |
| The closest `ferrocup.toml` applies to a file, and the Java version is a required key of it                                                                                                                                                                                                                                                                              | The product document                                                               |
| 0 means success and 101 means Ferrocup itself failed, from every command. Each command numbers its own codes from 1 up                                                                                                                                                                                                                                                   | The product document                                                               |
| `ferr fmt` exits 1 when the arguments can't be used, 2 when a check found a file that would change, 3 when a file was reported, 4 when its output could not be written, and 5 when it was interrupted. When more than one code applies to a run, the highest is given                                                                                                    | [The product document](../product.md#exit-codes)                                   |
| `ferr fmt` formats files in place, checks without writing, reads standard input and formats a range                                                                                                                                                                                                                                                                      | The roadmap                                                                        |
| Files are processed in parallel. Each file's result is the same at any number of threads. The order files are reported in may differ from one run to the next, so no result is held back to wait for another. What is reported for one file stays together                                                                                                               | The architecture document                                                          |
| Every change to a file is an edit to its text, and a position is a byte offset. Other units are worked out at the edges                                                                                                                                                                                                                                                  | The architecture document                                                          |
| Code that recurses over nested Java runs on a thread with a large stack. The size of that stack is one constant, and every thread that such code runs on is started with it. A test of the built binary on deeply nested input shows that it is                                                                                                                          | The architecture document                                                          |
| That constant lives in `ferrocup_java_syntax`                                                                                                                                                                                                                                                                                                                            | Decided by the maintainer; recorded in the design document for the syntax tree     |
| The check of property 5 is a crate of its own, `ferrocup_java_format_check`, and the formatter does not depend on it                                                                                                                                                                                                                                                     | The architecture document                                                          |
| Property 6: each file's result is the same from the command line and an editor, on every platform, at any number of threads. Its editor half waits for milestone 5                                                                                                                                                                                                       | The architecture document, and the roadmap                                         |
| From milestone 7, `ferrocup_engine` also applies a linter's fixes in rounds                                                                                                                                                                                                                                                                                              | The architecture document                                                          |
| For text from standard input, the option `--stdin-filepath` of `ferr fmt` names the path the text belongs to, and that path decides which `ferrocup.toml` applies                                                                                                                                                                                                        | The product document                                                               |
| A file that a person names is skipped when it is ignored, like an ignored file that a walk finds. A Java file with no `ferrocup.toml` is an error that says so. A file is written in place                                                                                                                                                                               | Decided by the maintainer; the design document for the workspace holds them        |
| A file that a person names is not formatted when `include` does not take its name, as with a name that does not end in `.java` under the default. The same holds for `--stdin-filepath` and for a document open in an editor                                                                                                                                             | Decided by the maintainer; recorded here                                           |
| The other files of a run are finished first when Ferrocup itself fails on one file, by a panic or by a `Failed` result. The failure is then reported, and the run ends with exit code 101                                                                                                                                                                                | Decided by the maintainer; recorded here                                           |
| The formatter's `TooLarge`, a result of more bytes than a `u32` can count, is a report on the file, with a reason of its own. The file is left as it is                                                                                                                                                                                                                  | Decided by the maintainer; recorded here                                           |
| `--lines` is given at most once                                                                                                                                                                                                                                                                                                                                          | Decided by the maintainer; recorded here                                           |
| A command-line option sets the number of threads that `ferr fmt` uses, and `ferr lint` when it exists. It is not a key of `ferrocup.toml`. The language server sets its number another way, which its design document decides                                                                                                                                            | Decided by the maintainer; recorded here                                           |
| The option is `--threads <N>`, a whole number. `0` means the same as leaving the option out: the number the system says it can run at once. A value that is not a whole number is a mistake in the arguments, with exit code 1                                                                                                                                           | Decided by the maintainer; recorded here                                           |
| In an editor, a request to format a document that is skipped or reported is answered with no edits. A `Failed` result is answered with an error, and the server stays up                                                                                                                                                                                                 | Decided by the maintainer; recorded in the design document for the language server |
| Findings and the rounds of fixes join the engine as a second function beside `format`, with the same `admit` in front of it. A file is skipped or reported for linting by the same order of decisions as for formatting                                                                                                                                                  | Decided by the maintainer; recorded here                                           |
| The check of property 5, `ferrocup_java_format_check`, runs in tests only, until what it costs on the corpus is measured with the benchmarks. If it is then turned on, the engine calls it and the formatter never does, and a file that fails it is reported and left as it is                                                                                          | Decided by the maintainer; recorded here                                           |
| The option that asks for a check is `--check`, and the one that turns off the skipping of ignored files is `--no-gitignore`                                                                                                                                                                                                                                              | Decided by the maintainer; recorded here                                           |
| `ferr fmt` gives exit code 1 for a path that names a drive and no root, and 3 for each other error of the workspace: facts that could not be given, a folder that cannot be listed, a path to a pipe or a device, and a run that can start no thread. None of them is 101                                                                                                | Decided by the maintainer; recorded here                                           |
| The engine applies the limit on the syntax errors shown for one file: it words the first of the parser's errors, up to the limit, and its result holds how many were left out                                                                                                                                                                                            | Decided by the maintainer; recorded in the design document for diagnostics         |

## Decisions

### The engine takes values and gives a value

The engine has two steps, because the first can be taken before a file is read.

```rust
pub enum Admission<'a> {
    Skip(Skipped),
    Report(Reported),
    Read(&'a Settings),
}

/// `PathFacts` is what is known about a path before its text is looked at.
pub fn admit<'a>(facts: &'a PathFacts<'_>) -> Admission<'a>;

pub enum Part {
    WholeFile,
    Range(TextRange),
}

pub fn format(
    text: Result<&Arc<SourceText>, &Refusal>,
    settings: &Settings,
    part: Part,
) -> FileResult;

pub enum FileResult {
    /// The path is left out. Nothing is said about it.
    Skipped(Skipped),
    /// The text was formatted. No edits means that the part was formatted already.
    Formatted { edits: Vec<TextEdit> },
    /// The file is left as it is, and these diagnostics say why.
    Reported(Reported),
    /// Ferrocup itself failed on this text. The file is left as it is.
    Failed(Failure),
}
```

`PathFacts` and `Settings` are the types of `ferrocup_config`, and the design document for the
configuration defines them. `PathFacts` holds the settings for a path, or why it has none, the
folder of the `ferrocup.toml` that applies, and what leaves the path out. This document defines no
such type of its own. `Refusal`, `SourceText`, `TextRange`, `TextEdit` and `Diagnostic` stand for
types that the design documents for the text crate and for diagnostics own. The names here are
placeholders for theirs. The text comes in the shared form the parser takes, as the design document
for the parser says.

`Reported` holds the diagnostics, how many more syntax errors were left out, and one of four
reasons, so that a caller can choose an exit code or an answer without reading a message: the path
has no settings, the text was refused, the text has an error, or the formatted text is too large for
a `u32` to count. It also says what the diagnostics are about, because a range is a place in one
text: the Java file, or the `ferrocup.toml` whose problems left the path with no settings. For the
second it holds the path and the text that `NoSettings` carries.

`Failed` is never about the file. It means a part of Ferrocup returned an error that should not be
possible: the parser's, when the builder refused the tree it described, or the formatter's, when its
own count of what it wrote did not come out. `Failure` holds what the report of such a failure
needs: which part failed, and what it said. A caller never shows it as a problem of the file.

**Why:** a function from values to a value gives the same answer in a test, on the command line and
in an editor that holds unsaved text. Two steps, and not one, let a walk leave an ignored file
unread, and let standard input be handled exactly as a file is.

### What the engine never does

- **It never touches the file system.** It takes text that a caller already holds. This goes one
  step further than the rule asks: the manifest of `ferrocup_engine` does not name
  `ferrocup_workspace` at all, so the compiler keeps the promise. That is possible because
  `PathFacts` is a type of `ferrocup_config`, which the engine and the workspace both depend on.
- **It never writes output,** and never decides an exit code or an editor's answer. Those are how a
  result is shown, and each caller shows it its own way.
- **It has no mode.** Writing in place, checking and printing are three things a caller does with
  the same `FileResult`. The engine cannot tell them apart, so they cannot give different results.
- **It reads nothing but its arguments:** no environment variable, no clock, no locale, no current
  folder, no number of threads. It keeps no state between calls.
- **It starts no thread.** `format` runs the parser and the formatter, which recurse. So every
  caller runs it on a thread that was started with `STACK_SIZE` bytes of stack, the one constant of
  `ferrocup_java_syntax`. `ferr fmt` hands that number to the workspace's runner for its workers,
  and formats standard input on such a thread too.

**Why:** each of these is a way for two callers to get different results from the same file.
Removing the means is stronger than testing for the difference.

### The order of the decisions

`admit` asks these in order, and the first that applies is the answer:

1. **A `.gitignore` file ignores the path.** `Skip`.
2. **The path is not a Java file.** `include` does not take it: the `include` of its settings, or
   the default `include` when the path has no settings. `Skip`.
3. **The path has no settings.** No `ferrocup.toml` applies to it, the one that applies has an
   error, or the one that applies was refused as text. `Report`, with the diagnostics that say why.
4. **`exclude` of its settings leaves the path out.** `Skip`.
5. **Otherwise** `Read`, with the settings.

The facts of a path hold the answer to each of these, worked out by `ferrocup_config`, and a walk of
the workspace leaves files out in the same order, as their design documents say. So a walk, a named
file, standard input and an open document cannot differ, apart from the three exceptions that the
product document records.

`format` then asks these in order:

1. **The text was refused.** `Reported`, with a diagnostic that the engine makes from the typed
   refusal of `ferrocup_text`. The engine is the one place that words the refusal of a Java file's
   text, so a file, standard input and an open document get the same words. The refusal of a
   `ferrocup.toml` is worded by `ferrocup_config`.
2. **The parser returned its own error.** `Failed`.
3. **The text has an error at the Java version the settings name.** A syntax error, a construct
   newer than that version, or nesting deeper than the limit. `Reported`, with the parser's errors
   worded as diagnostics: the first of them, up to the limit of 100 syntax errors shown for one
   file, and the count of the rest. The parser gives every error, ordered by where each starts. The
   maintainer decided that the engine makes this cut, so that every output is cut at the same place
   and no message is worded only to be dropped. The design document for diagnostics says what the
   limit covers. The formatter is not called. The engine decides this on the errors the parser
   returned, never on the tree's mark alone: some errors, such as a construct newer than the
   version, leave no mark on the tree, and the formatter relies on the engine for those.
4. **Otherwise** the formatter is called with the tree, the formatter's options from the settings
   and the part asked for, and its edits are the result. If the formatter returns `TooLarge`, the
   result is `Reported`, with the fourth reason. If the formatter returns its internal error, the
   result is `Failed`.

**Why this order:** an ignored file is skipped before its settings are asked for, so a generated
folder under a broken or missing `ferrocup.toml` stays quiet. Whether a path is a Java file is asked
before its settings are, so a named `notes.txt` that no `ferrocup.toml` applies to is left out, as
it is under a `ferrocup.toml`, and nothing is said about a file that Ferrocup would never read.
Where the settings could not be read, their `include` could not be either, so the default stands in
for it. A Java file with no settings is then reported, before `exclude` is asked, because `exclude`
is part of the settings it does not have. The text is looked at last, so a skipped file is never
reported for its encoding or its syntax. The product document says the same of the linter: a file
that is left out is not a skip that is reported.

**A file's result never depends on another file.** A `ferrocup.toml` with an error stops the files
it applies to, and no others. The alternative, stopping the whole run at the first configuration
error, loses: an editor formats one document and knows nothing of an unrelated project's
configuration, so the command line would give a different result for the same file.

### What the engine needs from other crates

| From                   | What                                                                                                                                                                                                                                                                                       |
| ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `ferrocup_text`        | The one check that turns bytes into source text or a refusal, as the only way to make source text. Then no caller can hand the engine text that skipped the check. The refusal is a typed error, which the engine words                                                                    |
| `ferrocup_config`      | The type that holds the facts of a path, and the settings in it: the Java version, the formatter's options, whether `include` takes the path and whether `exclude` leaves it out                                                                                                           |
| `ferrocup_workspace`   | For any path, whether its text is on disk or not, the same answer a walk would give: which `.gitignore` file ignores it, if one does, and its settings. The switch that turns the skipping off is an input of that answer, so the engine sees an ignored path only when the skipping is on |
| `ferrocup_java_parser` | A tree and its diagnostics, for text at a Java version                                                                                                                                                                                                                                     |
| `ferrocup_java_format` | The edits for a tree with no errors, for the whole file or a range, from the formatter's options alone                                                                                                                                                                                     |
| `ferrocup_diagnostics` | The one form for each diagnostic. The lexer, the parser and the configuration word their own, and the engine words the refusal of a Java file's text, so both callers show the same words                                                                                                  |

A walk may leave out a folder that a `.gitignore` file ignores without asking the engine about each
file in it. That is the one decision applied before the engine. It is sound only because the walk
and the answer for a single path come from one function of the workspace, and a check below compares
the two.

The product document's exception follows from it. A walk does not look inside a folder that is left
out, so it never reaches a repository or a `ferrocup.toml` nested there. A file inside that folder
that is named, given as `--stdin-filepath` or open in an editor is judged from its own root, as the
design document for the workspace describes.

### Formatted means byte for byte

A file is formatted when the formatter's edits for it are empty. Nothing is normalized before the
comparison. So a file whose line endings differ from the one the configuration names is not
formatted, even when nothing else differs: `ferr fmt` rewrites it, and a check counts it.

**Why:** the configuration names the line ending, so a file with another one is not what the
formatter would write. A comparison that ignored line endings would let a check pass on a file that
the next `ferr fmt` rewrites, so a check and a write would disagree about the same file.

Such a file looks formatted to the person reading it. So the summary of a check says how many of the
files that would change differ only in their line endings. The engine does not need to say so: the
command has both texts and compares them.

### What `ferr fmt` accepts

```text
ferr fmt [--check] [--no-gitignore] [--threads <N>] [PATH]...
ferr fmt [--check] [--no-gitignore] [--threads <N>] --lines <FIRST>:<LAST> <FILE>
ferr fmt [--check] [--no-gitignore] [--threads <N>] [--lines <FIRST>:<LAST>] --stdin-filepath <PATH>
```

- **Each `PATH` is a file or a folder.** A folder is walked for Java files, as the design document
  for the workspace describes. With no `PATH`, the current folder is walked.
- **No option changes a file's result.** The options choose which files are formatted, which part,
  and what is done with the result. Every setting comes from `ferrocup.toml`, so a shell, CI and an
  editor cannot differ.
- **A file is written only when its result has edits.** A file that is skipped, reported or already
  formatted is not opened for writing, so its modification time stays. The new text is whole in
  memory before the write starts.
- **`--stdin-filepath <PATH>` alone asks for standard input.** No `PATH` may be given with it. The
  path is never read and need not exist. It is made absolute as a named path is, and is taken as it
  is typed. It then answers the same questions a file at that path would: which `ferrocup.toml`
  applies, and whether it is left out.
- **`--threads <N>` is taken in every form.** Where one file is formatted it changes nothing, and it
  is not a mistake there, so a script can always pass it.
- **`-` is not a path.** `ferr fmt -` is a mistake in the arguments, and its help names
  `--stdin-filepath`, and `./-` for a file of that name.

**Why standard input needs no `-`:** the text cannot be formatted without a path, because the Java
version comes from the `ferrocup.toml` that the path finds. The option is always needed, so it is
enough. Refusing `-` now leaves room to give it a meaning later without breaking a script.

### The names of the options

Each name is a permanent public name, and the maintainer has decided all five.

| Option                   | What it does                                                     | Why this name                                                                                                                                                                          |
| ------------------------ | ---------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `--check`                | Writes no file. Reports each file that would change              | It says what is done and not how. rustfmt uses the same word for the same thing                                                                                                        |
| `--lines <FIRST>:<LAST>` | Formats only lines `FIRST` to `LAST` of one file                 | The unit is in the name, so a range in another unit can be added later as another option. A person and a script that reads a diff both have line numbers, and neither has byte offsets |
| `--no-gitignore`         | Turns off the skipping of files that a `.gitignore` file ignores | It names exactly what is turned off. `--no-ignore` would suggest that the patterns of `ferrocup.toml` are turned off too, and they are not                                             |
| `--threads <N>`          | Sets the number of threads the command uses                      | It is the plain word for what is set, and `ferr lint` takes the same option                                                                                                            |
| `--stdin-filepath`       | Names the path that the text from standard input belongs to      | Already decided                                                                                                                                                                        |

`--no-gitignore` is one name for every command that formats or lints. `ferr config` has no such
option, as its design document says.

### A range

- **`FIRST` and `LAST` are line numbers, counted from 1, and both lines are included.** A line is
  counted as a line number in a message is: by the line endings in the file's bytes.
- **The command turns the lines into a byte range** with the line index of `ferrocup_text`: from the
  start of line `FIRST` to the end of line `LAST`, without its line ending. The engine takes only
  byte ranges, as the language server will give it. How the formatter widens a range to whole
  constructs belongs to the design document for the formatter.
- **A range needs exactly one file:** one `PATH` that is a file, or standard input. Anything else is
  a mistake in the arguments. So is a `FIRST` or `LAST` that is not a whole number above zero, and a
  `FIRST` above `LAST`.
- **A `LAST` past the end of the file is the last line.** A `FIRST` past the end formats nothing:
  the file is unchanged, and a warning says that the file has fewer lines. No number is too large
  for that.
- **A syntax error anywhere in the file stops a range too.** The file is reported and left as it is,
  as the product document says of every file with a syntax error.
- **With `--check`, the file would change when the range gives any edit.**
- **One range for each run.** The option is given at most once. Allowing more later breaks no
  script.

### Standard input and an open document are skipped like a file

Text from standard input, and a document open in an editor, are skipped when a `.gitignore` file
ignores their path, and when the configuration leaves the path out.

**Why:** the product document says that which files are skipped depends only on the files, and is
the same from the command line and from an editor. A named file that is ignored is skipped already.
The alternative, formatting because a person asked for this one file, loses: format on save would
rewrite a file that `ferr fmt --check` in CI never looks at, and the result would depend on how the
text reached Ferrocup. `--no-gitignore` is there for the person who does want it.

What standard output gets, without `--check`:

| Result of the text               | Standard output                      | Exit code |
| -------------------------------- | ------------------------------------ | --------- |
| Formatted, with or without edits | The whole text, as formatted         | 0         |
| Skipped                          | The bytes that came in, as they came | 0         |
| Reported                         | Nothing                              | 3         |
| Failed                           | Nothing                              | 101       |

**Why:** exit code 0 then always means that standard output is the text to use, so a caller that
pipes a buffer through `ferr fmt` never empties it by formatting an ignored file. On an error
nothing is written, because Ferrocup has no text to offer and does not guess. The alternative,
writing the input back on an error too, makes a failed run look like a run that changed nothing to a
caller that reads only standard output.

The bytes of a skipped text are written back without the check of `ferrocup_text`, since a skipped
file is never looked at. Standard input is read whole before anything is decided.

### What `ferr fmt` reports

All of it goes through the one output layer of the frame of `ferr`.

- **Without `--check`, standard output gets nothing,** except the text when standard input is read.
- **With `--check`, standard output gets one line for each file that would change: its path.** That
  holds for standard input too, where the path is the one `--stdin-filepath` names. The path is
  written as a diagnostic writes it. This list is the command's result, and a script may read it.
- **Standard error gets the diagnostics** of each reported file, with the note for the syntax errors
  that were left out, and one last line that counts the files: how many were written or would
  change, how many of those differ only in their line endings, how many were formatted already, and
  how many were reported. A run on standard input has no such line. The line is written for a
  person, and its wording is not something a script should read.
- **A skipped file is not reported.** When no file at all reached the formatter in a run over paths,
  and nothing was reported, a warning says that there was nothing to format, and that `ferr config`
  shows why a path is left out. The exit code is still 0.
- **A diagnostic about a `ferrocup.toml` is printed once in a run,** however many Java files it
  stops. Each of those files is still counted as reported.
- **Facts that could not be given, a path that does not exist, a file that cannot be read and a
  write that fails** never reach the engine. The workspace gives each as a typed error.
  `ferrocup_config` words the first, and the command words the others. Each goes through the one
  output layer and is reported for that file alone, and the run goes on.
- **A `Failed` result is handed to the frame of `ferr`** as an error that should not be possible. It
  gets the frame's report that Ferrocup itself failed, and the run ends with exit code 101, as it
  does after a panic. The file is not written. The other files of the run are finished first.

### The words of `ferr fmt`

The messages of the arguments that every command shares are in the design document for the command
line.

| When                                                                 | Message                                                                                                         | Note                                                                                                                    |
| -------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `-` as a path                                                        | `` `-` is not a path ``                                                                                         | ``help: use `--stdin-filepath <PATH>` for standard input, or write `./-` for a file of that name``                      |
| A value of `--threads` that is not digits alone                      | ``option `--threads` takes a whole number, and this is `x` ``                                                   | ``help: write `0`, or leave the option out, for as many as the system can run at once``                                 |
| A value of `--lines` that is not two numbers above zero              | ``option `--lines` takes two line numbers, and this is `x` ``                                                   | ``help: write the first line and the last, such as `3:10`, counted from 1``                                             |
| A `FIRST` above `LAST`                                               | ``option `--lines` takes the first line and then the last, and this is `4:3` ``                                 | `help: write the smaller number first`                                                                                  |
| `--lines` with no path, with more than one, or with a folder         | ``option `--lines` needs exactly one file``                                                                     | ``help: name one file and no folder, or use `--stdin-filepath <PATH>` ``                                                |
| A `FIRST` past the end of the file                                   | `line 4 is past the end of this file, so nothing was formatted`, a warning                                      | `note: its last line is 3`                                                                                              |
| Nothing is at a named path                                           | `nothing is at this path`                                                                                       |                                                                                                                         |
| A named path that is something else, or that the system won't show   | `cannot use this path: `, and why                                                                               |                                                                                                                         |
| A folder that cannot be listed                                       | `cannot list this folder: `, and why                                                                            |                                                                                                                         |
| A file that cannot be read                                           | `cannot read this file: `, and why                                                                              |                                                                                                                         |
| A file that was saved since it was read                              | `this file was changed while Ferrocup formatted it, so it was not written`                                      | ``help: run `ferr fmt` again``                                                                                          |
| A file that cannot be written                                        | `cannot write this file: `, and why                                                                             | `note: the file is as it was`, unless it is gone or is no file                                                          |
| A write that stopped part way and could not be undone                | `this file may be damaged: it could be written only in part, and its old text could not be put back: `, and why | `note: it may hold a part of the new text and a part of the old one`, and `help: restore the file from version control` |
| A formatted text that is too large                                   | `once formatted, this file would have more than 4294967295 bytes, which is the most that Ferrocup reads`        |                                                                                                                         |
| A run that was interrupted                                           | `the run was interrupted`                                                                                       | `note: the interrupt cut no write short`                                                                                |
| The system refuses the handler of an interrupt                       | `the system lets Ferrocup catch no interrupt, so nothing was done`                                              | `note: an interrupt could then leave a file part written`                                                               |
| An empty value of `--stdin-filepath`                                 | `the path is empty`                                                                                             | `help: write the path of the file that the text belongs to`                                                             |
| Standard input that fails before its end                             | `Ferrocup could not read standard input`, and exit code 3                                                       |                                                                                                                         |
| No file of the paths reached the formatter, and nothing was reported | `there was nothing to format`, a warning                                                                        | ``help: run `ferr config <PATH>` to see what leaves a path out``                                                        |
| The system starts no thread                                          | `the system starts no thread, so nothing was done`                                                              |                                                                                                                         |

The last line of a run is such as
`2 files written (1 only for line endings), 5 already formatted, 1 reported`. When Ferrocup itself
failed on a file, `1 not formatted because Ferrocup failed` follows. A check says `would change` in
the place of `written`. It is not written beside the warning that there was nothing to format.

- **An option is given at most once,** `--check`, `--no-gitignore`, `--threads` and
  `--stdin-filepath` included. A repeat can be given a meaning later.
- **Standard input that was closed before `ferr` started is an empty text,** so standard output is
  empty and the exit code is 0. The standard library hides the difference, as it does for a closed
  standard output.
- **A `PATH` beside `--stdin-filepath` is an unexpected argument,** whichever comes first.
- **The warning that there was nothing to format is not given for standard input.** A text whose
  path is left out comes back as it was, or gives no output with `--check`, and the exit code is 0.
  The maintainer decided it, because an editor that formats on save would show the warning for each
  save of such a file. A warning about a `.gitignore` file is still given.
- **A file whose lines were all past its end** is counted as formatted already, and the exit code
  is 0. Standard output gets the text of standard input as it came. The empty line after a last line
  ending is a line, as it is in a message.
- **A folder given with `--lines`** is a mistake that is found when the path is looked at. A path
  where nothing is, or that is left out, is told as it is without `--lines`.
- **A number of threads that is too large to count** means as many as the system will start.
- **A file that already held its new text when it was to be written** is counted as formatted
  already. Two paths can lead to one file, and the counts are then the same whichever comes first.
  That holds when both paths have the same settings. When they differ, under two `ferrocup.toml`
  files or under an override that matches one path alone, each path has a result of its own, and the
  file ends up with one of them. It may be reported as changed while Ferrocup formatted it too.
  Which result it is, the counts and the exit code can then differ from one run to the next.
- **An interrupted run is reported once,** and not for each file that was not written. Its last line
  counts what was done until then. The exit code is 5 also when the interrupt came while the last
  file was written.
- **An interrupt stops a run that was started with interrupts ignored too,** as a shell starts a job
  in the background. No write is cut short by it.
- **A check stops when its list cannot be written.** The list is what was asked for. Nothing is
  counted then, because the counts would be those of a part of the project.
- **A check counts and lists each path of a file that two paths lead to.** Nothing is written, so
  each path would change.
- **A report that is word for word the same as an earlier one is written once,** when it is about a
  `ferrocup.toml`, a `.gitignore` file or a folder that other paths depend on.
- **Facts that cannot be given count as one reported for each such file or folder,** and not for
  each path below it. A walk meets the error for every entry there, whether it is a Java file or
  not, so a count of them would say nothing.

### Reports when files are processed in parallel

- **A worker does everything for one file:** it asks the engine, reads the file through the
  workspace, formats, and writes the file when there is something to write. It then passes one value
  on: the path, the text it read, the `FileResult`, what the write came to, and for a file that
  changes, whether only its line endings differ. The text goes along, in its shared form, because an
  excerpt of a Java file is made from it. After an interrupt the workspace refuses a write that has
  not begun, and the worker passes that on with the file left as it is.
- **One thread receives those values and is the only one that writes output.** It builds the whole
  report of a file as one piece for each stream, and gives each piece to the output layer in one
  call. The piece for standard error is what `ferrocup_diagnostics` gives: the text, with the places
  of its colored parts. So the lines of two files never mix.
- **A report is written as soon as its file is done.** Nothing waits for an earlier path, and
  nothing is sorted.
- **What is added up is added in any order:** the counts of the last line, the set of
  `ferrocup.toml` diagnostics already printed, and the exit code, which is the highest that any file
  asked for.

**Why:** the architecture document asks for all three: the same result at any number of threads, no
result held back, and one file's report kept together. Sorting the reports by path would give the
same output on every run, but the first report could then wait for the slowest file.

The number of threads is a parameter of the command's function inside `ferrocup_cli`, and the binary
passes what the command-line option for the number of threads names, or what the system says it can
run at once when the option is not given. The option is `--threads <N>`, and `--threads 0` means the
same as leaving it out, so that a script can always pass the option and let a variable decide. Fewer
threads than asked for is not an error, as the design document for the workspace says.

### Exit codes

The product document gives the codes of `ferr fmt`, and the rule that the highest that applies is
given. This document adds what each one covers:

| Code | What it covers                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| ---- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0    | Every file that was not left out is formatted: written, or formatted already. With `--check`, none would change                                                                                                                                                                                                                                                                                                                                                           |
| 1    | No file was read or written. A path that names a drive and no root is such a mistake, because it is decided from the text of the argument alone                                                                                                                                                                                                                                                                                                                           |
| 2    | It is given with `--check` only                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| 3    | A file is reported when it has no settings, was refused, has a syntax error, would be too large once formatted, does not exist, or could not be read or written. The same code covers a path whose facts could not be given, a folder that cannot be listed, a path to a pipe or a device, standard input that could not be read, and a run whose interrupt the system lets nobody catch. A run that can start no thread gets one diagnostic about no file, and this code |
| 4    | Standard output could not be written: the formatted text of standard input, the list of a check, or the command's help                                                                                                                                                                                                                                                                                                                                                    |
| 5    | A run that writes files was interrupted. The file in hand was finished, and no other was started. A second interrupt ends the run at once with the same code, and may leave the file in hand part written. A check, and a run on standard input, write no file and catch no interrupt                                                                                                                                                                                     |

- **A check that finds one file that would change and one with a syntax error exits 3,** and still
  lists the first.
- **A warning never changes the exit code.**
- **An error of the workspace is never 101.** A folder that cannot be listed, or a run that can
  start no thread, is no bug in Ferrocup. So each has a code of the command's own, as the table
  says.

**Why a file that could not be read or written counts as reported:** the answer is then not
complete. A check that could not read a file has not shown that the project is formatted, and a
person has to look.

## How it is checked

The engine and the command carry property 6 of
[the architecture document](../architecture.md#how-correctness-is-shown), and take part in property
2, since the engine is the first place that takes any text at all.

| Check                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | Against                                                            | Kind                          |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------ | ----------------------------- |
| Each row of the two orders of decisions: path facts and text in, a result out. They include an ignored path under a `ferrocup.toml` with an error, a path that is not a Java file under no `ferrocup.toml`, a refused text, a syntax error, a construct newer than the Java version, and text with each of the three line endings against each configured one. No file is made                                                                                                                                                                                                                                      | Expected results written in the test                               | Default test                  |
| The same call of `format` made twice, and from several threads at once, gives equal results                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | Itself                                                             | Default test, with `proptest` |
| The manifests: `ferrocup_cli` and `ferrocup_lsp` name neither the parser nor the formatter, and no crate that ships does but `ferrocup_engine`, and `ferrocup_engine` does not name `ferrocup_workspace`. So nothing but the engine can format, and the engine cannot read a file                                                                                                                                                                                                                                                                                                                                   | The manifests                                                      | Default check                 |
| A fuzz target gives `format` any bytes, through the check of `ferrocup_text`, with a part and fixed settings. It must not crash or hang, and must never give `Failed`. A result with edits must apply, and formatting the new text of a whole file must give no edits. A range must be reported as the whole file is, or its new text must be formatted to the same text as the file                                                                                                                                                                                                                                | Its own invariants                                                 | Fuzzing                       |
| The built `ferr fmt` on projects that a test writes into a temporary folder from bytes in the test: each option, each exit code but 5, standard input for each row of its table, a range, all three line endings, a file reached by a walk and by name, and a path that a `.gitignore` file ignores given all three ways: walked, named and as `--stdin-filepath`                                                                                                                                                                                                                                                   | Snapshots of the output, the exit code and the bytes of every file | Default test                  |
| The interrupt: the command's function, run through the library on a project in a temporary folder, with the stop flag set by the test in place of the handler, once before the first file and once after the first file is done. No file is written after the flag is set, each file not written holds its old bytes, and the exit code is 5                                                                                                                                                                                                                                                                        | Expected bytes of every file and the exit code                     | Default test                  |
| The built `ferr fmt` on input nested to the parser's limit and one level past it, reached by a walk, by name and from standard input. At the limit the file is formatted, and past it the file is reported. This is the architecture document's test that every thread which parses or formats was started with the one stack size. It shows that only if the same input overflows a thread of the default size, which it does in a build with no optimization: `just parser-limits` runs it on one. There it overflowed 2 MiB on macOS, for the threads of a walk and for the one of standard input, and not 8 MiB | Expected output and exit codes                                     | Default test                  |
| Threads: one project with files of every kind of result, formatted at one thread, at two and at many. The bytes of every file, the exit code and the reports must be equal. The reports are compared as a set of pieces, one for each file, whatever order they came in                                                                                                                                                                                                                                                                                                                                             | The run at one thread                                              | Default test                  |
| Platforms: the default tests run on Linux, macOS and Windows against the same committed snapshots, so equal results on each mean equal results across them. Paths in the snapshots use `/` on every platform                                                                                                                                                                                                                                                                                                                                                                                                        | The committed snapshots                                            | Default test, in CI           |
| The corpus, formatted in a copy at one thread and at many, with the two copies compared file by file                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | The run at one thread                                              | Asked for                     |

- **The editor half of property 6 is not checked here.** Milestone 5 adds the test that applies the
  language server's edits and compares the bytes with those of `ferr fmt`. What this milestone gives
  it is the guarantee of the manifests: both callers can reach the formatter only through `format`.
- **Standard output must carry the bytes unchanged on Windows,** with no line ending rewritten. This
  is not yet verified. The test of standard input with each line ending settles it, and it runs on
  Windows in CI.
- **The interrupt is checked through the library, with no real signal.** Its row of the table shows
  what the first interrupt promises once the flag is set. That the handler sets the flag, and that a
  second interrupt ends the run with exit code 5, need a real interrupt. The design document for the
  command line says how a test sends one.
- **A test input never depends on how the repository was checked out.** The tests write their
  projects from bytes in the test, so a setting of Git that rewrites line endings cannot change
  them.

## What was consulted

- [The product document](../product.md), [the architecture document](../architecture.md) and
  [the roadmap](../roadmap.md).
- [AGENTS.md](../../AGENTS.md), for what a design document holds.
- The help text of rustfmt 1.8.0, run locally, for the name `--check`. Nothing else of an outside
  tool was used, and no behavior of one is stated here as fact.

## Open questions

| Question                                                                                       | Decided in             | Recommendation                                                                                                                                   |
| ---------------------------------------------------------------------------------------------- | ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| Can a skipped text from standard input that is not UTF-8 be written back to a Windows console? | Milestone 4, Formatter | Find out by running the built binary in a console there. If the console refuses the bytes, it is a failed write like any other, with exit code 4 |
