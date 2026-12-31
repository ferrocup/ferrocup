# Design: configuration

This document covers `ferrocup_config`, the crate that reads the text of `ferrocup.toml`, reports
what is wrong with it, matches paths against patterns, and works out the settings for a path.
[Milestone 3 of the roadmap](../roadmap.md#3-configuration-and-files) builds it, and
[settings by path](../roadmap.md#beside-the-milestones-settings-by-path) its overrides. Where it
disagrees with [the product document](../product.md) or
[the architecture document](../architecture.md), they are right and this one changes.

## What it is for

A formatter that gives one result in a shell and another in an editor cannot be trusted. So the
settings for a file are worked out in one place, from text alone, and every caller asks there.
`ferrocup_config` answers four questions:

- **What does this `ferrocup.toml` say?** Its text becomes settings, and each key and value keeps
  the place it was written.
- **What is wrong with it?** Every mistake is reported in one reading, each with its place.
- **Does this pattern match this path?** One matcher serves the lists of `ferrocup.toml` and the
  text of a `.gitignore` file.
- **What are the settings for this path?** Which `ferrocup.toml` applies, what it sets, and whether
  the path is left out and by what.

It never touches the file system. The design document for the workspace says how the files are found
and read. This crate is handed their text.

## Already decided

| Decision                                                                                                                                                                                                                                                                                                                                                                                                      | Recorded in                                                                                                              |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ |
| One file, `ferrocup.toml`, in TOML. The file closest to a Java file, in its folder or a folder above it, applies. Files further up are not read or merged                                                                                                                                                                                                                                                     | [The product document](../product.md#configuration)                                                                      |
| The Java version is a required key. Ferrocup does not guess it                                                                                                                                                                                                                                                                                                                                                | The product document                                                                                                     |
| The formatter's options are the keys of a `formatter` table, and the linter's settings are the keys of a `linter` table                                                                                                                                                                                                                                                                                       | The product document                                                                                                     |
| Which files are included and which are left out is written in the syntax of a `.gitignore` file                                                                                                                                                                                                                                                                                                               | The product document                                                                                                     |
| Milestone 3 defines the keys it already knows about. Each later milestone adds its own: milestone 7 the keys of the `linter` table, milestone 9 a project's. The keys of the `formatter` table are decided, and the product document lists them                                                                                                                                                               | [The roadmap](../roadmap.md#3-configuration-and-files)                                                                   |
| The crate reads the text, reports every problem with its position, and works out the settings for a path. A configuration with several mistakes reports all of them at once. Two mistakes are the exceptions, and each is reported alone: one in the TOML itself, because no key can be checked until the text can be read, and a `ferrocup-version` that names another version than the `ferr` that reads it | The roadmap                                                                                                              |
| The settings for a path follow from the path and the text of the configuration files alone                                                                                                                                                                                                                                                                                                                    | [The architecture document](../architecture.md#rules-that-hold-everywhere)                                               |
| Only `ferrocup_workspace` touches the file system. A library crate never panics, prints or exits. There is no `unsafe` code                                                                                                                                                                                                                                                                                   | The architecture document                                                                                                |
| `ferr config` prints a setting that the file does not set with its default value, marked by a comment                                                                                                                                                                                                                                                                                                         | The product document                                                                                                     |
| Entries of an `overrides` list set keys for some of the paths of one `ferrocup.toml`. An entry may set `java-version` and the keys of the `formatter` and `linter` tables, and nothing else                                                                                                                                                                                                                   | Decided by the maintainer; recorded here and in [the product document](../product.md#configuration)                      |
| An override that sets `off-marker` or `on-marker` sets both                                                                                                                                                                                                                                                                                                                                                   | Decided by the maintainer; recorded here                                                                                 |
| A fuzz target is built on `libfuzzer-sys`, lives in the workspace for nightly Rust under `tools/`, and arrives in the first change of what it covers                                                                                                                                                                                                                                                          | [The architecture document](../architecture.md#how-fuzzing-is-done)                                                      |
| A key Ferrocup does not know is an error, so that a misspelled key is caught. The error names the closest key that Ferrocup knows                                                                                                                                                                                                                                                                             | Decided by the maintainer; recorded here                                                                                 |
| A Java file with no `ferrocup.toml` is an error that says so, because the Java version is required                                                                                                                                                                                                                                                                                                            | Decided by the maintainer; recorded here                                                                                 |
| TOML is read with the `toml` crate, its parser alone, which keeps the place of every key and value                                                                                                                                                                                                                                                                                                            | Decided by the maintainer; recorded here                                                                                 |
| A path is matched against a pattern with the `globset` crate                                                                                                                                                                                                                                                                                                                                                  | Decided by the maintainer; recorded here                                                                                 |
| The four keys of milestone 3 are `ferrocup-version`, `java-version`, `include` and `exclude`. The words of a key are joined by hyphens, in these and in every later key                                                                                                                                                                                                                                       | Decided by the maintainer; recorded here                                                                                 |
| The number of threads is not a key of `ferrocup.toml`. A command-line option sets it for a command, and the language server sets its own                                                                                                                                                                                                                                                                      | Decided by the maintainer; recorded in the design document for the engine                                                |
| `regex-automata` is not a direct dependency: a path is matched once for each folder, unless a measurement of `ferr fmt` on a real tree shows the matching as a cost                                                                                                                                                                                                                                           | Decided by the maintainer; recorded here                                                                                 |
| The list of rule names that the `linter` table accepts is generated into this crate from the one place a rule is described, so a rule and its key cannot drift apart                                                                                                                                                                                                                                          | Decided by the maintainer; recorded here                                                                                 |
| There are two lists and not one: `include` says which files are Java files, and `exclude` leaves files out                                                                                                                                                                                                                                                                                                    | Decided by the maintainer; recorded here                                                                                 |
| A small tool in `tools/stable` runs Git to record the cases that the `.gitignore` syntax is checked against. It is a new crate, which the maintainer approved                                                                                                                                                                                                                                                 | [The architecture document](../architecture.md#rules-that-hold-everywhere), and decided by the maintainer; recorded here |
| The recorded cases name the version of Git that answered. The check that is asked for uses the machine's own Git and refuses another version                                                                                                                                                                                                                                                                  | Decided by the maintainer; recorded here                                                                                 |
| This crate words why a path has no settings, also where no `ferrocup.toml` applies or the one that applies was refused as text, so that `ferr config`, `ferr fmt` and an editor show the same words                                                                                                                                                                                                           | Decided by the maintainer; recorded here                                                                                 |
| A project names the version of Ferrocup it uses in its `ferrocup.toml`. An editor's extension and a build tool read it there                                                                                                                                                                                                                                                                                  | [The product document](../product.md#configuration)                                                                      |
| The key that names Ferrocup's version is `ferrocup-version`, at the top level. It is required, and its value is one exact version. This crate knows the key from milestone 3 on, so it is required from the start                                                                                                                                                                                             | Decided by the maintainer; recorded here                                                                                 |
| A `ferrocup.toml` that names another version than the `ferr` that reads it is an error of that `ferrocup.toml`, so no file under it is formatted or linted by a version the project does not name                                                                                                                                                                                                             | Decided by the maintainer; recorded here and in [the product document](../product.md#configuration)                      |
| An editor's extension and a build tool read `ferrocup-version` with a regular expression, so that neither needs a TOML parser for one line                                                                                                                                                                                                                                                                    | Decided by the maintainer; recorded here                                                                                 |
| The line that sets `ferrocup-version` has one fixed form, and `ferr` enforces it: the bare key, a basic string that holds the version, and the first line of the file with that form. `ferr` reports a `ferrocup.toml` where its TOML parser and the regular expression would not find the same key                                                                                                           | Decided by the maintainer; recorded here                                                                                 |
| Only a version that is not the running `ferr`'s is reported alone. A `ferrocup-version` that is missing or badly written is reported with the file's other mistakes                                                                                                                                                                                                                                           | Decided by the maintainer; recorded here                                                                                 |
| Each problem of a `ferrocup.toml` has a code, which an editor shows: a short name in lower case with its words joined by hyphens, that says what is wrong, such as `unknown-key` or `missing-key`                                                                                                                                                                                                             | Decided by the maintainer; recorded here                                                                                 |

## Decisions

### The crate takes text and gives values

Every function here takes text, or a path written as text, and returns a value. None reads a file,
the environment, the clock or the current folder.

```rust
/// Reads the text of one `ferrocup.toml`. It never fails: what is wrong is in the result.
pub fn read(text: &SourceText) -> ConfigFile;

impl ConfigFile {
    /// The settings, when the text has no error.
    pub fn settings(&self) -> Option<&Settings>;
    /// Every problem, ordered by place. One about the whole file comes first.
    pub fn problems(&self) -> &[Problem];
}
```

`SourceText` is the checked text of `ferrocup_text`. A `ferrocup.toml` passes the same three checks
as a Java file: its size, no byte-order mark, and UTF-8. A file that fails one never reaches `read`.
It has no settings, and the refusal is its one problem. The workspace hands the refusal on as the
typed error of `ferrocup_text`, and this crate words it, as the maintainer decided.

**Why:** one rule for every file Ferrocup reads as text is easier to state than two, and it keeps
every place in a `ferrocup.toml` inside a `u32`. It also means nothing depends on what the TOML
parser does with a byte-order mark.

A path given to this crate is text in one form: names joined by `/`, none of them empty, `.` or
`..`. Every path of one question is relative to one base folder that the caller chooses: the path
asked about, the folder of the `ferrocup.toml`, and the folder of each `.gitignore` file. A small
type holds such a path and refuses any other form when it is made, so no function has to decide what
a doubled `/` means.

The crate depends on `ferrocup_text`, `ferrocup_java_version` and `ferrocup_diagnostics`, and on the
`toml`, `globset` and `regex` crates. It also depends on `ferrocup_java_lexer`, for one thing: the
reading of Unicode escapes in the text of a marker, so that the rule for them is written once. Its
tests use `expect-test` and `proptest`. No other crate is needed.

### Reading takes two steps: the TOML, then the keys

1. **The text is parsed as TOML.** When the parser reports a mistake, each mistake it reports
   becomes a problem at the place it gives, with the parser's own words after Ferrocup's: "this is
   not valid TOML". No key is checked. The same holds for a mistake of the TOML that the parser lets
   through and this crate finds, which the end of this section lists.
2. **Otherwise every key is checked,** table by table, and every mistake found becomes a problem.

**No key is checked after a syntax mistake, as the roadmap decides:** a mistake in the TOML itself
is reported alone, because no key can be checked until the text can be read. What a parser recovers
from broken text is a guess, and checking keys in it could report a missing Java version that is
there, two lines below the mistake. A person fixes the TOML first and then sees the rest.

This document adds one detail. Alone means with no mistake of a key or a value beside it: every
syntax mistake that the parser can report in one pass is still reported.

The `toml` crate, version 1.2.3, gives what this needs. Its feature `parse` alone builds the parser,
without `serde` and without the part that writes TOML. It gives a byte range for every key and every
value, and it goes on after a mistake and reports more than one. It reads **TOML 1.1.0**, so a
`ferrocup.toml` may use what that version adds to 1.0.0, such as an inline table over several lines.
Values nested too deep are a mistake that it reports, and not a crash. Tests of this crate hold each
of these, so a later version of `toml` that differs fails them.

Its limit on nesting is one for values inside each other and one for the parts of a dotted key, and
not one for the two together. So a file of a few kilobytes can put thousands of tables inside each
other with no mistake. This crate reads one level of them, and lets go of what the parser gave one
value at a time and not by recursion. The parser itself lets go of a value that it does not keep,
such as that of a key that is set twice, by recursion. So this crate runs the parser on a thread of
its own, with 32 MiB of stack, and every caller is safe whatever its own stack is. The two limits
allow some 6,500 tables inside each other, and to let go of those takes 3.3 MiB on macOS in a build
with no optimization. Where no thread starts, the parser runs on the caller's. That is so in a
browser, where the playground catches an overflow.

The parser takes two kinds of text for a whole number that TOML has no number for, and reports no
mistake: `0x`, `0o` and `0b` with no digit after them, and digits with a `_` among them that other
characters follow, such as `1_7x`. This crate reports each as a mistake of the TOML, in words of its
own: "`0x` is not a number". It looks for them when the parser has reported no mistake, so they are
reported alone as the parser's mistakes are, and not beside those.

### A problem is a kind, a place and a severity

The kind is an enum with one case for each mistake, holding what the message needs: the key, the
value as written, the closest key. The place is a range of the text, or nothing when the problem is
about the whole file. The crate also turns a problem into the one form of `ferrocup_diagnostics`, so
the command line and an editor show the same words.

The place of a mistake in the TOML is moved back when the parser puts it between a carriage return
and the line feed after it: that is no place in a `SourceText`, and the end of the line is meant.

The problems:

| Problem                                                                     | Its place                       |
| --------------------------------------------------------------------------- | ------------------------------- |
| The text is not valid TOML, once for each mistake                           | Where the parser puts it        |
| No Java version, or no version of Ferrocup                                  | The whole file                  |
| A key that is not known where it is written                                 | The key                         |
| A value of the wrong type, such as a string for the Java version            | The value                       |
| A Java version older than 8, or newer than this Ferrocup knows              | The value                       |
| A version of Ferrocup that is not the running `ferr`'s, reported alone      | The value                       |
| A version of Ferrocup that is not one exact version                         | The value                       |
| A line that sets the version of Ferrocup in another form than the one below | The key                         |
| `formatter` or `linter` that is not a table                                 | The value                       |
| An entry of a pattern list that is not a string                             | The entry                       |
| A pattern that can never match, or that is blank or a comment               | The entry                       |
| A pattern that holds a line break or a zero byte                            | The entry                       |
| A width that is outside its bounds                                          | The value                       |
| A line ending that is not one of the three names                            | The value                       |
| A marker that the design document for the formatter's style refuses         | The value                       |
| Two markers that are the same                                               | The later value                 |
| `overrides` that is not an array, or an entry of it that is not a table     | The value, or the entry         |
| An override with no `paths`                                                 | Its header, or its inline table |
| An override whose `paths` is an empty list                                  | The value                       |
| An override that sets one of the two markers and not the other              | The key it sets                 |

Each is an error, and no warning exists yet. A message says what is wrong and names the key. The
help after it shows a line that would be right, or says what to do with a key that is not known. A
mistake in the TOML has the parser's words, or this crate's for one that the parser lets through,
and no help. A blank pattern or a comment is an error here, though a `.gitignore` file allows both:
in a list of strings it does nothing, so it is a mistake.

A marker with several mistakes is reported once for each. Two markers are compared only when each is
right by itself. When the file sets one of them, to the default of the other, the place is the one
it sets, and the message says that the other is a default.

Of more than 100 problems of one file, the first 100 are shown, in the terminal and in an editor. A
last message with no place says how many more there are, such as
`ferrocup.toml: error: 150 more problems are not shown`. The maintainer decided the limit. Nobody
reads more at once. To show a problem takes the longer the longer its line is, so without this a
list of 60,000 blank patterns on one line of 175 KB took 8.6 seconds to show.

The patterns that are reported as ones that can never match are those that the reading of a line
finds, as "How a line becomes a pattern that `globset` can match" says. The message gives the
reason.

Each problem also has a code, which an editor shows beside the message. The maintainer decided its
form: a short name in lower case with its words joined by hyphens, that says what is wrong. People
search for a code and refer to it, so once released it stays as it is. The maintainer approved this
list:

| Code                         | Its problems                                                                                                                                                                                      |
| ---------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `invalid-toml`               | The text is not valid TOML                                                                                                                                                                        |
| `missing-key`                | No Java version, no version of Ferrocup, an override with no `paths`, or one that sets one marker alone                                                                                           |
| `unknown-key`                | A key that is not known where it is written                                                                                                                                                       |
| `wrong-type`                 | A value of the wrong type, `formatter` or `linter` that is not a table, `overrides` that is not an array of tables, or an entry of a pattern list that is not a string                            |
| `invalid-value`              | A value of the right type that the key does not take, where no code below says it more closely: a width outside its bounds, an unknown line ending, a marker that is refused, or an empty `paths` |
| `unsupported-java-version`   | A Java version older than 8, or newer than this Ferrocup knows                                                                                                                                    |
| `wrong-ferrocup-version`     | A version of Ferrocup that is not the running `ferr`'s                                                                                                                                            |
| `invalid-ferrocup-version`   | A version of Ferrocup that is not one exact version                                                                                                                                               |
| `misplaced-ferrocup-version` | A line that sets the version of Ferrocup in another form than the one below, or after a line that another reader takes for it                                                                     |
| `invalid-pattern`            | A pattern that can never match, that is blank or a comment, or that holds a line break                                                                                                            |

### An unknown key names the closest known key

The closest key is the one with the smallest edit distance to what was written: the fewest
characters added, removed or changed. Only the keys that are valid at that place are candidates.
When two are equally close, the one that comes first wins: in this document for a top-level key,
with `overrides` after the four of the table below, and for a key of an override, `paths`,
`java-version`, `formatter` and `linter` in that order. For a key of the `formatter` table it is the
product document's table. When the key is valid in another table, the message says which. Inside an
override it names the place in that same override first, such as `[overrides.formatter]` for
`line-width`. When the place has no keys at all, as the `linter` table has none before milestone 7,
the message says that instead.

**Why always name one:** the decision asks for the closest key, and a rule with a cut-off needs a
number that someone must defend. A far-off suggestion costs a reader a second. A missing one costs a
search of the documentation.

### The keys of the top level

Milestone 3 defines four keys, all at the top level. A key is a permanent public name, and the
maintainer chose these.

| Key                | Value                                          | Default        |
| ------------------ | ---------------------------------------------- | -------------- |
| `java-version`     | An integer                                     | None: required |
| `include`          | A list of strings, one pattern each            | `["*.java"]`   |
| `exclude`          | A list of strings, one pattern each            | `[]`           |
| `ferrocup-version` | A string: one exact version, such as `"0.3.0"` | None: required |

**The Java version** is a TOML integer from 8 to the newest version in `ferrocup_java_version`. A
string such as `"17"` and a number such as `1.8` are errors that show the right form.

A version newer than this Ferrocup knows is an error that names the newest it knows. The alternative
is a warning, with the code read as the newest known version. It loses: the same text can mean
different things in different versions, which is the reason the key is required at all. A team that
moves to a new Java version gets one clear message to update Ferrocup.

**The version of Ferrocup** is `ferrocup-version`. `ferr` compares it with its own version, and a
difference is an error of that `ferrocup.toml`: the file then gives no settings, so no file under it
is formatted or linted. The maintainer decided both. The key is checked before any other. A
`ferrocup.toml` written for a newer Ferrocup then gets one message, which names both versions, and
not also one for each key that this version does not know. Only that difference is reported alone.
When the key is missing or badly written there is no version to compare, so the maintainer decided
that this mistake is reported with every other one in the file. The key is required, as
`java-version` is, so an editor's extension and a build tool always find the version to run. Its
value is a string that holds one exact version, such as `"0.3.0"`, and never a range. The maintainer
decided both. The version is written as `ferr --version` prints it, and a range, a part of a version
such as `"0.3"`, and a value that is not a string are each an error that shows the right form. The
running version is the one of this crate, because every crate of Ferrocup has the one version of the
workspace.

A string that holds one exact version is compared with the running version in whatever form its line
is written. So a file for another version gets the one message about the version, also where its
line has not the form below.

**A reader that is not `ferr` finds the key with a regular expression.** The maintainer decided that
an editor's extension and a build tool read the version this way, so that neither needs a TOML
parser for one line. TOML lets one key be written in several ways, and a line that looks like the
key can stand inside a multi-line string or under a table. So the maintainer decided that the line
has one form, and that `ferr` holds every `ferrocup.toml` to it:

```toml
ferrocup-version = "0.3.0"
```

- **The line starts with the bare key.** Spaces and tabs may stand before the key, around the `=`
  and after the string, and a comment may end the line.
- **The value is a basic string that holds a version** in the form the design document for a release
  gives: three decimal numbers joined by full stops.
- **The key is the first line of the file that has this form.** `ferr` runs the same expression over
  the text. It reports an error of that `ferrocup.toml` when the first match is not the place where
  its TOML parser found the top-level key. That covers a quoted key, a literal string, a key under a
  table, and a line of this form inside a multi-line string. When the file has no top-level key,
  that it is missing is the error, whatever the expression finds.

This is the expression, which the extension and each build tool copy from here:

```text
(?:^|\n)[ \t]*ferrocup-version[ \t]*=[ \t]*"((?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*))"[ \t]*(?:#[^\n]*)?\r?(?:\n|$)
```

A reader searches the whole text for it, takes the first match, and takes the version from its one
group. It sets no flag, such as one that makes `^` match at the start of each line. A test of this
crate holds the expression here equal to the one that `ferr` runs.

**Why it is written this way:** engines differ on which characters end a line, and so on what `.`,
`^` and `$` mean in the middle of a text. The expression names the line feed itself. It uses `^` and
`$` only at the two ends of the text. So Rust, JavaScript, Java and Python find the same version in
every file that `ferr` accepts.

`ferr` runs it with the `regex` crate, which the maintainer approved for this.

**The two lists** say which files Ferrocup takes. A file is taken when `include` matches it and
`exclude` does not. Each entry is one line of `.gitignore` syntax, and each list is matched as a
`.gitignore` file with those lines, kept in the folder of the `ferrocup.toml`, would be: a later
entry wins over an earlier one, `!` takes a file back out of the list, and a file inside a folder
the list matches is matched whatever a later `!` says.

- **`include` is what makes a file a Java file.** Its default takes every file whose name ends in
  `.java`, in lower case, at any depth. No other rule about file names exists, so a walk and a file
  that a person names are judged by the same list. A person who names `notes.txt` gets nothing done
  to it, and `ferr config` says why. The default is also what is asked of a path that has no
  settings, as "The settings for a path" says, so the same `notes.txt` is left out there too, and is
  not reported for having no `ferrocup.toml`.
- **`exclude` leaves out what `include` took.** Generated code is the usual use.
- **Neither list reaches into `.gitignore`.** A file that a `.gitignore` file ignores is left out
  whatever the lists say. The command-line switch that turns that skipping off is the only way back.

One consequence follows from using one meaning for both lists: a folder named `gen.java` is matched
by `*.java`, and so is every file inside it. Git does the same with that pattern, and the case is
rare enough to accept.

**Why the default of `include` and not a fixed rule in the walk:** a fixed rule would apply to a
walk and not to a named file, and the two would then answer differently for the same file. With the
default, the answer for a path is one function of the path and the text.

### Overrides

An `overrides` list sets keys for some of the paths of one `ferrocup.toml`. Each entry is a table
with a `paths` list and the keys it sets:

```toml
ferrocup-version = "0.3.0"
java-version = 8

[[overrides]]
paths = ["module-info.java"]
java-version = 9

[[overrides]]
paths = ["**/src/test/"]
[overrides.formatter]
line-width = 120
```

- **`paths` is required,** a list of strings with one pattern each, and at least one.
- **An override may set `java-version` and the keys of the `formatter` and `linter` tables,** and
  nothing else. Each takes the values it takes at the top level. A `linter` table has no key before
  milestone 7, here as there.
- **Another key in an override is an unknown key.** For a key of the top level, such as `include` or
  `ferrocup-version`, the message says that it is set there.
- **A header `[overrides.formatter]` or `[overrides.linter]` belongs to the override above it,** as
  TOML reads it.
- **An override that sets no key is accepted,** as an empty `linter` table is, and so is an empty
  `overrides` list.
- **Mistakes in an override are mistakes of the file,** so the file then gives no settings to any
  path, also to one that no override matches.

**Why only these keys:** they say how a file is read and written. `include`, `exclude` and
`ferrocup-version` say which files a `ferrocup.toml` speaks for and which `ferr` reads it, so one
answer must hold for the whole file.

**The patterns are read as those of `exclude` are:** from the folder of the `ferrocup.toml`, in the
syntax of a `.gitignore` file, by the same matcher. A `/` before the end of a pattern ties it to
that folder:

| Pattern        | Matches                                                          |
| -------------- | ---------------------------------------------------------------- |
| `legacy/`      | A folder of that name at any depth                               |
| `/legacy/`     | Only the folder of that name directly beside the `ferrocup.toml` |
| `src/test/`    | Only `src/test` directly beside the `ferrocup.toml`              |
| `**/src/test/` | A `src/test` at any depth, so the tests of every module          |

A `/` at the end makes a pattern match folders only. A folder that the list matches takes everything
inside it, whatever a later `!` says.

**Every override that matches a path applies,** in the order of the file, setting by setting, over
the top level. Where two set one setting, the later one wins. A setting that no matching override
sets keeps the value of the top level, or its default.

**An override that sets `off-marker` or `on-marker` sets both,** and the two differ. Setting by
setting, the marker of one override could otherwise equal the other marker of the top level or of
another override, though each table is right by itself. With both set together, the two markers of
any path come from one table. Whether two overrides can meet on a path cannot be told from their
patterns, so that is not asked.

**Overrides select by path alone.** So every command and every editor reaches the same settings for
the same path, with or without a build. They never change what is left out, and they reach no path
that a closer `ferrocup.toml` covers.

**A path is matched as it is written.** One written in another case, or through a link, may not
match an override, and the file then gets other settings. The design document for the workspace says
how a path is taken.

**Alternatives considered.** `paths` read from the folder that `ferr` runs in loses: the settings of
a file would depend on where and how `ferr` was started. Overrides that select a source set of a
build lose too: a source set is known only from a build, so the settings would differ with and
without one. So do nested files that inherit from the files above them, which the product document
rules out: every setting of a path can be read in one file. Shared presets, such as a key that takes
settings from another file with `extends`, are not a goal.

### The keys of the `formatter` table

[The product document](../product.md#the-formatter) lists the seventeen keys, with the values and
the default of each, and
[the design document for the formatter's style](format-style.md#the-options) says what each means.
None is required. This document adds how a value is read:

- **A width** is a TOML integer, in any of TOML's ways to write one. One outside its bounds is an
  error that names the bounds.
- **The line ending** is one of the three names, in lower case. Any other string is an error that
  lists them.
- **A switch** is a TOML boolean. The string `"false"` and the number `0` are errors.
- **A marker** is a string. The style's document says which are refused.

`Settings` holds the values as a `FormatterSettings`, which is what the formatter is given. Where
each value comes from is kept beside it, because the formatter has no use for that.

### The `formatter` and `linter` tables before their milestones

Both names are known from milestone 3 on, because the product document fixes them. Until its
milestone, 4 for `formatter` and 7 for `linter`, a table has no keys:

- An empty table, `[linter]` alone, is accepted and sets nothing.
- A key inside it is an unknown key, like any other. The message says that this version of Ferrocup
  has no settings in that table.

**Why:** it is the rule for unknown keys, applied without an exception. A `ferrocup.toml` written
for a later Ferrocup then fails with a message that names the key, instead of being half applied.
The alternative, accepting the keys and ignoring them, would let a misspelled option pass in every
version. Refusing the empty table as well gains nothing.

### Every key is defined once, in this crate

`ferrocup_config` holds the definition of every key of every table: its name, its type, the values
it takes and its default. A later milestone adds its keys here, and the type that holds their
values: milestone 4 adds the formatter's options and a `FormatterSettings` type, milestone 7 the
linter's. The crate that uses the values is given them as that type. It never reads TOML and never
sees the name of a key.

This is how a later crate's keys are known without `ferrocup_config` depending on that crate: the
dependency runs the other way. The architecture document's table puts `ferrocup_config` above
`ferrocup_java_format` and the linter's crates, so each of them may depend on it.

One table of definitions serves three uses: reading a key, naming the closest key, and printing a
setting with its default. The three cannot drift apart.

**Alternative considered:** the top crate could hand this crate a description of each table when it
reads a file. It loses. Every caller would have to pass the same descriptions, and the settings
would follow from the text and a second input, which is more than the architecture document allows.

### One matcher for the lists and for `.gitignore` text

One type, `PatternList`, holds the lines of one `.gitignore` file, or the entries of one list of
`ferrocup.toml`, ready to match. A line of a `.gitignore` file that can never match is left out of
the matching, as Git leaves it out. The patterns of a list are relative to the folder it was written
in, and the folder is given when a path is matched, not when the list is read. So one `.gitignore`
file is read once however many files lie below it.

A `.gitignore` file is bytes, not checked text, because Git reads it as bytes. Bytes that are not
UTF-8 become U+FFFD, a byte-order mark at the start is dropped, lines end at a line feed, and one
carriage return before the line feed is dropped. A zero byte ends a line's pattern. Git 2.54.0 does
the same with the mark, the carriage return and the zero byte.

### How a line becomes a pattern that `globset` can match

Ferrocup reads the line itself, and hands `globset` only a glob it has written. `globset` never sees
a person's text.

**Why:** `globset` has syntax that a `.gitignore` file does not, and the reverse. Reading the line
here lets every character that Git treats as ordinary be escaped, and lets a line that can never
match be reported with its place.

A line is read in this order. The words are those of the pattern format in Git's documentation of
`.gitignore`.

1. An empty line, and a line that starts with `#`, is no pattern.
2. Trailing spaces are dropped, unless a backslash comes before one. A trailing tab is kept.
3. A `!` at the start makes the pattern a negation, and is dropped.
4. A `/` at the end makes the pattern match folders only, and is dropped.
5. A `/` anywhere in what is left, the start included, ties the pattern to the folder of its file. A
   `/` at the start is then dropped. With nothing left, as in a line that is only `/`, the line is
   no pattern. A `/` that is left at the start or the end, or beside another `/`, has a name beside
   it that is empty. No path has one, so the line can never match. The same holds for a name that is
   `.` or `..`: Git does not read `./src` as `src`.
6. What is left is read one character at a time:

| In the line                                                    | What the glob must mean                                |
| -------------------------------------------------------------- | ------------------------------------------------------ |
| A backslash and a character                                    | That character, as itself                              |
| A backslash at the end                                         | The line can never match                               |
| `**/` at the start                                             | Any number of folders, or none                         |
| `/**/` in the middle                                           | One `/`, or any number of folders between two          |
| `/**` at the end                                               | Everything inside, at any depth                        |
| `**` in one of those places, before a `/` that has a backslash | One folder or more, and never none                     |
| Any other run of `*`                                           | Any characters but `/`                                 |
| `?`                                                            | One byte but `/`                                       |
| `[` up to its `]`                                              | One byte of the set, read as described below           |
| `[` with no `]`                                                | The line can never match                               |
| Any other character                                            | Itself, escaped when `globset` would read it as syntax |

A run of three stars or more means what `**` means.

7. A pattern that is not tied to its folder is given a leading part that matches any number of
   folders, so it matches at any depth.

A bracket expression is read here, not passed through: a `!` or `^` first negates it, `a-z` is a
range, a backslash makes the next character ordinary, and `[:alpha:]` and the other named classes
name sets of ASCII characters. It is then written again as a set that `globset` reads the same way.
A name that is no class makes the line one that can never match.

- **A `/` in brackets matches nothing.** It still ties the pattern to its folder, as step 5 says. A
  set that holds nothing else makes the line one that can never match, and a negated set does not
  match a `/` either.
- **Git matches a set, and a `?`, against one byte.** A character outside ASCII is more than one
  byte, so `[é]` alone does not match `é`, and `??` does. `globset` does the same. A range is a
  range of bytes too: from the last byte of its first character to the first byte of its last one.
- **A range whose end is below its start** holds its first character alone, when its end is in
  ASCII.

All the globs of one list are built into one `globset` set, with three options: `/` is matched only
by a `/` in the glob, a backslash escapes, and case counts. The answer for a path is the last line
that matches it. A line for folders only is passed over when the path is a file.

When the globs of a list are too large together for one set, they are built into several, and the
last set that has an answer gives it. A glob that is too large by itself can never match. `globset`
0.4.22 takes a pattern of 100,000 sets in brackets and refuses one of 150,000.

On Windows, `globset` reads a backslash in a path as a `/`. No name there can hold one, and Ferrocup
makes its paths from the names, so this changes no answer. The tests leave such names out there.

All of this was found by running Git 2.54.0, and the answers are kept as tests. The matcher and Git
also gave the same answer, and named the same line, for more than 700,000 paths under `.gitignore`
files that were both made at random.

### Where Ferrocup differs from Git on purpose

- **Case always counts,** on every platform. Git has a setting that turns case off, and a repository
  made on macOS has it on: Git 2.54.0 sets it there. Ferrocup reads nothing inside `.git`, so it
  cannot follow the setting, and a result that differed by platform would break property 6.
- **A file Git tracks is skipped too** when a pattern matches it. Git applies the patterns only to
  files it does not track. Which files are tracked is written inside `.git`, which Ferrocup never
  reads.

- **A large `.gitignore` file is read whole,** up to the size of any file that Ferrocup reads. Git
  2.54.0 read one of 99 MiB, and ignored one of 101 MiB with a warning.
- **Bytes that are not UTF-8 are compared as U+FFFD,** in a line and in a path alike. Git compares
  the bytes. So a line with such a byte also matches a name that differs only in which byte it is,
  and a `?` stands for one byte of the three of U+FFFD. The text of a `ferrocup.toml` cannot name
  such a file otherwise than with a `*`.

### What a list leaves out

Given the lists that apply to a path, each with its folder, from the highest folder down:

1. Take each folder above the path in turn, from the top, and then the path itself.
2. For each, find the last line that matches it. The line of a deeper list wins over the line of a
   higher one. A list in a folder is never asked about that folder itself, only about what is
   inside.
3. If that line is not a negation, the path is left out, and the answer names the list and the line.
   The search stops: nothing deeper can bring the path back.
4. If the path itself is reached and its last line is a negation, or no line matches, it is not left
   out.

For a `.gitignore` file, "matched" means ignored. For `exclude` it means left out. For `include` it
means taken. `include` is asked only of a file: a folder that it does not match may hold files that
it does, so a folder is left out by a `.gitignore` file or by `exclude` alone.

The cost is one match for each folder above the path, so it grows with the square of the depth. No
real tree is deep enough to notice, and the fuzz target keeps its paths within what an operating
system accepts.

### The settings for a path

```rust
/// What leaves `path` out. `settings` is the folder of the `ferrocup.toml` that applies and what
/// that file sets, or `None` when the path has no settings.
pub fn settings_for<'a>(
    folder: &TextPath,
    settings: &'a Settings,
    path: &TextPath,
    kind: Kind,
) -> Cow<'a, Settings>;

pub fn left_out(
    settings: Option<(&TextPath, &Settings)>,
    path: &TextPath,
    kind: Kind,
    gitignores: &[(&TextPath, &PatternList)],
) -> LeftOut;

pub struct LeftOut {
    /// The `.gitignore` file and the line that ignore the path.
    pub by_gitignore: Option<GitignoreHit>,
    /// `exclude` and the entry that matches, or `include` when no entry of it does.
    pub by_configuration: Option<ConfigurationHit>,
}

/// What is known about one path before its text is looked at.
pub struct PathFacts<'a> {
    /// The settings for the path, or why it has none.
    pub settings: Result<Cow<'a, Settings>, &'a NoSettings>,
    /// The folder of the `ferrocup.toml` that applies, or `None` when there is none.
    pub settings_from: Option<&'a TextPath>,
    /// What leaves the path out.
    pub left_out: LeftOut,
}
```

- **`GitignoreHit` holds** the folder of the `.gitignore` file, the number of the line, counted from
  1, and the line as written. **`ConfigurationHit` is** the entry of `exclude`, with its place in
  the `ferrocup.toml`, or `include`.
- **`gitignores` goes from the highest folder down,** and holds only the files that apply to the
  path. One in a folder above the path's root would be matched too, and so must not be passed.
- **The settings of a path are those of the file with the path's overrides applied.**
  `ConfigFile::settings` gives the file's settings, which hold the overrides unapplied, and
  `settings_for` applies them. `folder` is that of the `ferrocup.toml`. Whoever makes a `PathFacts`
  calls it, so no caller reads an `overrides` list itself. The result is borrowed where no override
  matches. A folder is matched as a folder, and its settings need not be those of the files inside
  it.
- **`PathFacts` is defined here, once.** `ferrocup_workspace` fills it in for a path, and
  `ferrocup_engine` decides from it. Both depend on this crate, so neither defines the type and the
  engine needs nothing of the workspace's. `NoSettings` says why a path has no settings: no
  `ferrocup.toml` is in its folder or a folder above it, the one that applies has problems, or the
  one that applies was refused as text. In the last two it holds that `ferrocup.toml`'s path as it
  is shown. With problems it holds them and the file's `SourceText` too, in the shared form, because
  the ranges of the problems are places in that text and not in the Java file's.
- **The facts name a folder in its matched form:** the folder of the `ferrocup.toml` that applies,
  which `PathFacts` holds also when that file has an error, and the folder of the `.gitignore` file
  that ignores the path. `ferrocup_workspace` gives the shown form of such a folder, so that
  `ferr config` can print the path of the file.
- **A path with no settings is still matched.** `left_out` is then given no settings. The
  `.gitignore` files are matched as they always are. The default of `include` is asked in place of
  the file's own, of the last name of the path alone. It needs no folder then, and a folder above
  the path that is named like a Java file has no say. Without that rule the answer would depend on
  the base folder of the paths. Nothing is excluded. So whether a path is ignored, and whether it is
  a Java file at all, never waits for a `Settings` value. This holds both where no `ferrocup.toml`
  applies and where the one that applies has an error.
- **The answers are used in one order,** which the design document for the engine gives: a path that
  a `.gitignore` file ignores is left out; then a path that `include` does not take is left out;
  then a path with no settings is reported; then a path that `exclude` matches is left out.
- **`Kind` is a file or a folder, and the caller gives it.** A path where nothing is is given as a
  file, unless it was written with a separator at its end, which makes it a folder. The design
  document for `ferr config` says the same.
- **The closest file is the whole configuration.** A second function, `closest`, is given the
  folders that hold a `ferrocup.toml` and picks the deepest one at or above the path. Nothing of any
  other `ferrocup.toml` is used. For a folder, its own `ferrocup.toml` is the closest.
  `ferrocup_workspace` looks upward and stops at the first one, so it never has the whole list. A
  test there holds the two answers equal.
- **Every value says where it comes from:** the place in the text where it is set, or that it is the
  default. That is what lets `ferr config` mark a default.
- **What is left out never depends on an override,** since no override sets `include` or `exclude`.
- **Both fields are set when both hold:** a `.gitignore` file ignores the path, and the
  configuration leaves it out. Within the configuration one reason is named. When `exclude` matches
  and `include` does not take the path, the `exclude` entry is the one named, since a person wrote
  it for that file.
- **`FactsError` is defined here too.** It is what `ferrocup_workspace` gives in place of the facts
  when a `ferrocup.toml`, a `.gitignore` file or a folder that the answer needs could not be read.
  It holds the path that failed and the kind of failure. This crate words it, and the warning for a
  `.gitignore` that is a link, so every caller shows the same words.
- **A failure to read has one of six kinds:** it is no longer there, permission is denied, it is
  something else than a file or a folder where one should be, another program holds it, which only
  Windows reports, it is too large, or anything else. "Too large" is for a `.gitignore` file alone,
  since a `ferrocup.toml` that is too large is refused as text. Whoever reads chooses the kind from
  the system's error, and never passes on the system's words, which differ by platform.
- **Each of these values gives its own subject:** the path, and the text where there is one, that
  its diagnostics are about. For a path with no `ferrocup.toml` that is the path asked about. So a
  caller cannot show a place in the wrong text. The refusal of a `ferrocup.toml` as text has no
  code, because the list of codes is for the problems that `read` finds.
- **This crate does not know what a root is.** The caller passes the `.gitignore` texts that apply,
  and passes none when the skipping is turned off.
- **That no `ferrocup.toml` applies is found by the caller.** `closest` gives `None`, or the search
  upward finds none, and the caller puts that into the path's facts as the reason it has no
  settings. This crate still words that reason, as it words the others.

### The settings are written as TOML here

`ferrocup_config` also writes settings out as the text of a `ferrocup.toml`: every key in a fixed
order, each default followed by the comment `# default`. The top-level keys come in the order of
this document. The keys of the `formatter` table come after them, in the order of the product
document's table. It writes the settings of one path, so it writes no `overrides` list. It is a
function from values to text, and prints nothing. The design document for `ferr config` says why it
is written by hand and what the command adds around it.

**Why here:** the writer walks the same table of definitions as the reader, so a key added to one is
added to the other. It also gives a strong check: text that is written and read again gives the
values it was written from, and only their places differ.

## How it is checked

The crate carries property 2 of
[the architecture document](../architecture.md#how-correctness-is-shown) for the text of a
configuration file and of a `.gitignore` file, and half of property 6: the settings are the same
everywhere because they follow from text alone.

| Check                                                                                                                                                                                                                                                                                                          | Kind                                                        |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------- |
| A snapshot test for each problem in the table above, with its message and its place, and one file with several mistakes that reports all of them                                                                                                                                                               | Default test                                                |
| Each key of the `formatter` table sets its own value, and the keys, their order and their defaults are those of the tables in the product document and in the design document for the formatter's style                                                                                                        | Default test                                                |
| Overrides: each problem of one; the order in which they apply, setting by setting; folders and files; a path that none matches; and that no two markers of any path are the same                                                                                                                               | Default test, with files written for it and a property test |
| A file that sets every key, with an empty `linter` table, reads without a problem                                                                                                                                                                                                                              | Default test                                                |
| A set of cases, each a few `.gitignore` files and paths with Git's answer for every path, replayed against the matcher. The answers are made by running Git on inputs written for Ferrocup, and are committed                                                                                                  | Default test                                                |
| The same cases run through Git again, to show that the committed answers are still Git's                                                                                                                                                                                                                       | Asked for                                                   |
| Property tests: every problem's range lies inside the text and on character boundaries; settings are given exactly when no problem is an error; settings written as TOML and read again have the same values; a path's answer is the same whether its folders are asked one by one from the top or all at once | Default test                                                |
| A fuzz target for the text of a configuration file, and one for the text of a `.gitignore` file with a path. Each checks that nothing panics or hangs, and the same properties as above                                                                                                                        | Fuzzing                                                     |
| `ferrocup-version`: the regular expression and `ferr` give the same version for every file that `ferr` accepts, and `ferr` refuses a file where the two would differ, such as one with a quoted key, a literal string, the key under a table, or a line of the key's form inside a multi-line string           | Default test, with files written for it and a property test |

A fuzz target runs for 30 seconds while its reader is written or changed, and for 3 minutes without
a finding before the change is called done. An input that finds a bug becomes a test. Every test of
this crate works on text it holds. That the crate opens no file is kept by the rule in the lint
settings that the design document for the workspace gives.

## What was consulted

- The product document, the architecture document and the roadmap of Ferrocup.
- The pattern format in Git's documentation of `.gitignore`, as installed with Git 2.54.0.
- Git 2.54.0 (Apple Git-157), run with `check-ignore --no-index -v` and `status --ignored` on small
  cases: a byte-order mark, a carriage return before a line feed, trailing spaces, an escaped
  trailing space, an unclosed `[`, a trailing backslash, `**` alone, a negation under an ignored
  folder, a folder matched by `*.java`, and a pattern that differs from a name only in case. Then
  with `check-ignore --no-index -v` and `ls-files` on the recorded cases, and with `check-ignore` on
  cases made at random.
- The `globset` crate, version 0.4.22 (Unlicense or MIT): its documentation, and the part of its
  source that turns a glob into a regular expression, that limits its size and that reads a path.
- The TOML specification, version 1.0.0, for what a key and an integer are.
- The `toml` crate, version 1.2.3 (MIT or Apache-2.0): its documentation, the source of its parser's
  public types and of its limits on nesting, and what it answers in the tests of this crate.

## Open questions

| Question                                                                                                                                                                                                                                                                                                                                                                                                                                                             | Decided in                    | Recommendation                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| What are the keys of the `linter` table?                                                                                                                                                                                                                                                                                                                                                                                                                             | Milestone 7, Linter           | None yet. The roadmap has that milestone decide how rules are named, their levels, and which are on by default                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| Which keys does a project need?                                                                                                                                                                                                                                                                                                                                                                                                                                      | Milestone 9, Project analysis | None yet                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| How is a `.gitignore` file that was written to be slow kept from stalling `ferr`? One of 3.2 MB took 27 seconds and 2.8 GB to build in a development build, and one of 1.6 MB took 7 seconds in a release build. One of 244 KB took 7 GB to match a single path. `globset` builds regular expressions, whose cost grows much faster than the file. The maintainer decided against a limit on what a `.gitignore` file holds, since Ferrocup does not own those files | Milestone 6, First release    | A matcher of our own in the place of `globset`, if it is as fast on ordinary files. A trial reads each line into a list of steps and follows, as bits, every place in the path that they can have reached. It gave the answer of Git for every recorded case and that of `globset` for 2.7 million random paths. It took 27 MB and 0.03 seconds to read 40 copies of a hostile file of 110 KB, and 0.2 seconds for the slowest path. `globset` took 1,031 MB, 2.2 seconds and 2.1 seconds. That was with a variant of today's code, which put the globs in sets of 64 KiB at most and so needs less memory for a match. For one file of 976 KB the trial took 0.05 seconds for the slowest path. It was slower for an ordinary file of 2 KB, at some 8 microseconds a path against 2, and took 1.5 GB for 20 MB of blank lines, so both need work first. A file of more than 100 MB would be ignored with a warning, because Git itself reads none that large |
