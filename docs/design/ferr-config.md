# Design: `ferr config`

This document covers the `ferr config` command, which lives in `ferrocup_cli` and shows the settings
Ferrocup would use for a path. [Milestone 3 of the roadmap](../roadmap.md#3-configuration-and-files)
builds it. Where it disagrees with [the product document](../product.md) or
[the architecture document](../architecture.md), they are right and this one changes.

## What it is for

A person who asks "why was this file not formatted?" or "which Java version does Ferrocup think this
is?" needs one command that answers from the same place every other command asks. `ferr config` is
that command. For one path it prints:

- which `ferrocup.toml` applies;
- every setting, with each one that the file does not set marked as a default;
- whether the path is left out, and by which: a `.gitignore` file, or the configuration.

It reads no Java file and changes nothing. It is also the first command that goes through the
configuration and the workspace end to end, so it is how milestone 3 is shown to work on all three
platforms.

## Already decided

| Decision                                                                                                                                                                                                                         | Recorded in                                                                      |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| `ferr config` prints the settings that apply to the path it is given, in TOML, as `ferrocup.toml` is written                                                                                                                     | [The product document](../product.md#configuration)                              |
| A setting that the path's `ferrocup.toml` does not set is printed with its default value, and a comment in the TOML marks it as a default                                                                                        | The product document                                                             |
| It also says whether the path is left out, and by which: a `.gitignore` file, or the configuration                                                                                                                               | The product document                                                             |
| 0 means success. Each command numbers its own exit codes from 1 up. 101 means Ferrocup itself failed                                                                                                                             | [The product document](../product.md#exit-codes)                                 |
| `ferr config` exits 1 when the arguments can't be used, 2 when no settings apply to the path, the path can't be used, or a file or folder the answer needs could not be read, and 3 when the output could not be written         | The product document                                                             |
| It answers for any path in a project, on all three platforms                                                                                                                                                                     | [The roadmap](../roadmap.md#3-configuration-and-files)                           |
| The arguments of `ferr` are read with `lexopt`, and all output goes through one layer                                                                                                                                            | [The roadmap](../roadmap.md#1-groundwork)                                        |
| Only `ferrocup_cli` and `ferrocup_lsp` write to standard output or standard error, and only `ferrocup_workspace` touches the file system                                                                                         | [The architecture document](../architecture.md)                                  |
| The `toml` crate is approved for its parser alone. Writing TOML with it, or with another crate, is a dependency that would need the maintainer's yes                                                                             | Decided by the maintainer; recorded here                                         |
| A path with no `ferrocup.toml` at or above it is an error that says so                                                                                                                                                           | Decided by the maintainer; recorded in the design document for the configuration |
| The five lines of the header are `path`, `settings-from`, `left-out`, `left-out-by-gitignore` and `left-out-by-configuration`                                                                                                    | Decided by the maintainer; recorded here                                         |
| The command takes one path, or none                                                                                                                                                                                              | Decided by the maintainer; recorded here                                         |
| The keys of the `formatter` and `linter` tables are printed as the top-level keys are: under the table's header, in the order they are documented, each default marked                                                           | Decided by the maintainer; recorded here                                         |
| The command has no option that turns off the skipping of ignored files, unless a person asks for one                                                                                                                             | Decided by the maintainer; recorded here                                         |
| The header does not name the root that the `.gitignore` files were read up to. A line is added for it if people ask why a `.gitignore` file was not read                                                                         | Decided by the maintainer; recorded here                                         |
| The facts about the path are written in comments, and not as real keys                                                                                                                                                           | Decided by the maintainer; recorded here                                         |
| A path that the workspace refuses has a code: 1 for one that names a drive and no root, and 2 for one that leads to a pipe or a device                                                                                           | Decided by the maintainer; recorded here                                         |
| When no `ferrocup.toml` is at or above a path that a `.gitignore` file ignores, the error has a note that says the path is ignored. Standard output still gets nothing, and the exit code stays 2                                | Decided by the maintainer; recorded here                                         |
| For a file that is not left out and that a walk of a folder does not reach, the answer stays `left-out = false`. What Ferrocup does not reach and why is said on standard error. Standard output and the exit code do not change | Decided by the maintainer; recorded here                                         |

## Decisions

### What the command accepts

```text
ferr config [PATH]
```

- **One path, or none.** With none, the path is the current folder.
- **`-h` and `--help`** print the command's help, as every command does.
- **Anything else is a mistake in the arguments:** a second path, or an option the command does not
  have. A path that starts with `-` is given after `--`. A path of `-` alone is a mistake too,
  because it often means standard input. It is written as `./-`.

**Why one path:** the output is one TOML document. Two paths would give two documents in one stream,
which no TOML reader accepts. A script that wants many answers runs the command once for each.

The command has no option that turns off the skipping of ignored files. Its report already keeps the
two reasons apart, so a reader sees what that switch would change.

### What a path may be

| The path                                       | How it is answered                                                                                                                            |
| ---------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| A folder                                       | As a folder: the settings of the folder itself, and whether a `.gitignore` file or `exclude` leaves it out. `include` is asked only of a file |
| A file                                         | As a file                                                                                                                                     |
| Nothing is there, or a link that leads nowhere | As a file, or as a folder when the path is written with a separator, `.` or `..` at its end                                                   |
| A link                                         | As what it leads to, at the link's own place                                                                                                  |
| Links that lead to each other in a circle      | Not at all: the system does not say what is there, so the path can't be used                                                                  |

Nothing at the path is read. The answer follows from the path's text, the `ferrocup.toml` that
applies and the `.gitignore` files, which is what lets the command answer for a file that has not
been made yet. The command asks `ferrocup_workspace` for the facts of the path, so it gives exactly
the answer that a named path would get. A walk may still not reach a file that this command does not
call left out, and [a warning then says so](#a-warning-says-that-a-search-does-not-reach-the-file).

### One TOML document

A header of comments, a blank line, and then the settings:

```console
$ ferr config src/generated/Parser.java
# path = "src/generated/Parser.java"
# settings-from = "ferrocup.toml"
# left-out = true
# left-out-by-gitignore = { file = ".gitignore", line = 3, pattern = "generated/" }
# left-out-by-configuration = { key = "exclude", pattern = "src/generated/" }

java-version = 17
include = ["*.java"] # default
exclude = ["src/generated/"]
ferrocup-version = "0.3.0"

[formatter]
indent-width = 4
line-width = 100 # default
...
```

The example leaves out the other fifteen keys of the `formatter` table. The key names in this
example are the ones the maintainer chose, which the design document for the configuration records.

- **The whole output is valid TOML,** and can be saved as a `ferrocup.toml` that sets what was
  printed. That is what "as `ferrocup.toml` is written" asks for.
- **The settings come in a fixed order,** and not the order of the file. The design document for the
  configuration gives it: the top-level keys as that document lists them, then the keys of the
  `formatter` table in the order of the product document's table.
- **A value is printed as the value, not as it was typed.** A Java version written as `0x11` is
  printed as `17`.
- **A table is printed when it has a key.** So the `formatter` table is printed for every file, also
  for one that has no such table. Until milestone 7 the `linter` table has no key, so no header for
  it is printed.
- **Lines end with a line feed** on every platform, and the output ends with one.
- **Paths are written as `ferrocup_workspace` shows them:** relative to the current folder when
  inside it, in full otherwise, with `/` between names. So the output is the same bytes on Linux,
  macOS and Windows for the same tree.
- **The settings are those of the path,** with the overrides of the `ferrocup.toml` that match it
  applied. So the output holds no `overrides` list. A value that an override set has no `# default`,
  and which override set it is not said.
- **For a folder they are the folder's own,** which the files inside it may not share.

### How the header says that the path is left out

Each line of the header is a comment that, with its leading `# ` taken off, is one line of TOML.

| Line                        | Value                                                                                                 | Printed                                    |
| --------------------------- | ----------------------------------------------------------------------------------------------------- | ------------------------------------------ |
| `path`                      | The path asked about                                                                                  | Always                                     |
| `settings-from`             | The `ferrocup.toml` that applies                                                                      | Always                                     |
| `left-out`                  | `true` or `false`                                                                                     | Always                                     |
| `left-out-by-gitignore`     | The `.gitignore` file, the line counted from 1, and the line as written                               | When a `.gitignore` file ignores the path  |
| `left-out-by-configuration` | The key, and for `exclude` the entry that matches. For `include` only the key, since no entry matches | When the configuration leaves the path out |

Both reasons are printed when both hold.

**Why comments:** the product document already puts one fact, that a value is a default, in a
comment. Putting the rest there keeps every line that is not a comment a real setting. The
alternative is a table of real keys, such as a `[path]` table. It loses twice: the output could no
longer be saved as a `ferrocup.toml`, and the table's name would be one that `ferrocup.toml` must
refuse for ever.

**Why each comment is a line of TOML:** a path can hold a quotation mark, a line break or a
character that changes the direction of text. Writing it as a TOML string gives it one known
spelling, and a script that wants the facts strips two characters and reads TOML. A prose line would
need escaping rules of its own.

The names of the five lines are part of what a script may read, so they are permanent public names.
The maintainer chose the ones above.

### A default is marked by one comment

A setting that the file does not set is followed, on its line, by a space and `# default`. A setting
the file sets has no comment.

Where in the file a setting is written is not printed. It could be added later as another comment
without breaking a reader, and a person can find a key in a short file.

### What writes the TOML

Ferrocup writes it by hand. No crate is added.

- **`ferrocup_config` writes the settings:** it holds the definition of every key, so the reader and
  the writer use one list. Its design document describes this.
- **The command writes the header,** with the same function for a string.

The writer needs little, all of it from version 1.0.0 of the TOML specification: bare keys, whole
numbers in decimal, `true` and `false`, a basic string, a list on one line, a table header, an
inline table, and a comment.

A string is always a basic string, between quotation marks. The specification's section on strings
requires a quotation mark, a backslash and every control character but a tab to be escaped. The
writer escapes those, a tab as well, and every character that the design document for diagnostics
replaces when it shows text. A quotation mark and a backslash are written with a backslash before
them, and every other one with TOML's escape for a code point, as in `\u202E`. So a path cannot make
the output read as something else in a terminal, and a comment never holds a control character,
which the specification's section on comments forbids.

**Why by hand:** the writing side of the `toml` crate, and any other crate that writes TOML, is a
dependency to approve, and the output still needs a comment after single values, which a writer made
for data does not place. What must be written is small and fixed. Its correctness is shown by
reading every output back with the parser Ferrocup already has.

### Problems are printed, and then nothing else

- **When the path has no settings, or its facts cannot be given, standard output gets nothing.** The
  diagnostics go to standard error: no `ferrocup.toml` at or above the path, a `ferrocup.toml` with
  problems, of which the first 100 are shown, or a `ferrocup.toml`, a `.gitignore` file or a folder
  that cannot be read.
- **When no `ferrocup.toml` is at or above the path and a `.gitignore` file ignores it, the error
  has a note that says so.** The note names the `.gitignore` file, the line and the pattern, as the
  header's `left-out-by-gitignore` line would. What leaves a path out is worked out without
  settings, as the design document for the configuration says. Standard output still gets nothing,
  and the exit code is still 2. `ferr fmt` skips an ignored file without a word, so this command is
  where a person finds out why.
- **A path that is left out is not a problem.** The command answered, and its exit code is 0.
- **A warning does not stop the output** and does not change the exit code. It is written to
  standard error before the answer or the error.

**Why nothing on standard output:** half an answer that a script saves as a file is worse than none.

### A warning says that a search does not reach the file

A file that is named can be used though a walk over a folder never finds it. The design document for
the workspace gives the three ways in which a walk differs: it passes over symbolic links, it does
not enter a folder named `.git`, and it does not look inside a folder that is left out, where a
repository or a `ferrocup.toml` of its own may lie. `left-out` stays `false` for such a file,
because nothing leaves it out, and the command also says on standard error that a search does not
reach it:

```text
out/clone/A.java: warning: Ferrocup does not reach this path when it searches the folder `.`
  = note: a search does not enter `out`, because line 2 of `.gitignore` ignores it: `/out/`
```

The maintainer decided that this is said, on standard error, with the reason, and that standard
output and the exit code stay as they are.

- **It is a warning with a note,** because the design document for diagnostics has two severities,
  and a note there is always part of a diagnostic.
- **It speaks of the path, and not of the file,** because a search may reach the file that a link
  leads to by the file's own path.
- **It names the folder that is searched,** because a search that starts further down can reach the
  file. That folder is the current one. For a file outside the current folder, it is the folder of
  the `ferrocup.toml` that applies to the file.
- **The note names where the search stops,** the file itself or a folder above it, in these words:

  | Why                                       | The note                                                                               |
  | ----------------------------------------- | -------------------------------------------------------------------------------------- |
  | A symbolic link, or a junction            | a search passes over symbolic links, and `L.java` is one                               |
  | A folder named `.git`                     | a search does not enter a `.git` folder, and `.git` is one                             |
  | A folder that a `.gitignore` file ignores | a search does not enter `out`, because line 2 of `.gitignore` ignores it: `/out/`      |
  | A folder that `exclude` matches           | a search does not enter `gen`, because `exclude` in `ferrocup.toml` matches it: `gen/` |

  A folder that both leave out gets both of the last two.

- **What a note quotes stays on one line.** A note starts a new line at a line ending, as the design
  document for diagnostics decides, and a name can hold one. A path or a pattern that a note quotes
  has each line feed and each carriage return written as its code point, as a header has:
  `` `a<U+000A>b.java` ``. The note of the error for a path that a `.gitignore` file ignores does
  the same.

- **It is given only with an answer, and only for a file that is there.** A folder gets none, since
  a search can start in it. A path where nothing is gets none, because there is no file to reach. A
  path that is left out gets none, because the header says why already.
- **It is given only when it is certain.** `ferrocup_workspace` decides it with the steps of the
  walk itself. When a folder on the way can't be read, or has a name in another case than the path
  as it is typed, nothing is said. A `.gitignore` file that is read for this alone gives no warning
  and no error of its own, because it has no say in the answer.

**Why the current folder:** a person who runs the command inside a nested repository would otherwise
get the warning for every file there, though a search from where they are finds them all. For a file
outside the current folder, a search from there finds nothing whatever the file is. That has a cost:
for a file outside the current folder that has a `ferrocup.toml` of its own in a folder that is left
out, nothing is said, because a search of the folder of that `ferrocup.toml` finds it. From the top
of the outer project, the command does say it.

### Exit codes

The product document gives the codes of `ferr config`. This document adds what each one covers:

| Code | What it covers                                                                                                                                                                                                                                                                                                                                                 |
| ---- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0    | The answer was printed, whether or not the path is left out. So was the help, when the arguments ask for it                                                                                                                                                                                                                                                    |
| 1    | The arguments can't be used, and nothing was read: an option that is not known, a value for an option that takes none, a second path, `-` as the path, and `--` with nothing after it. A path that names a drive and no root is such a mistake too, because it is decided from the text of the argument alone. So is an empty path.                            |
| 2    | No settings apply when no `ferrocup.toml` is at or above the path, when the one that applies has an error, and when it cannot be read. The path cannot be used when it leads to a pipe or a device, when the system does not say what is there, as for links that lead to each other in a circle, and when it is relative and the current folder is not known. |
| 3    | The output could not be written. The output is the answer on standard output, and the command's help                                                                                                                                                                                                                                                           |

A `.gitignore` file or a folder that cannot be read also stops the answer, though settings may apply
to the path. The command gives code 2 for it as well, as the maintainer decided, and the product
document's table says so.

`--help` is used alone, as it is for `ferr` itself: with a path before or after it, it is a mistake
in the arguments.

The diagnostics say which problem it was, so a script has no use for a finer split. The design
document for the command line says how a failed write to standard output is reported.

A path that the workspace refuses before it can answer has a code too: 1 for one that names a drive
and no root, and 2 for one that leads to a pipe or a device. The product document's words for 2
cover a path that cannot be used.

### Where the code lives

The command is a module of `ferrocup_cli`. It reads its arguments, asks `ferrocup_workspace` for the
facts of the path, asks `ferrocup_config` for the settings as TOML, and hands the text to the output
layer. It holds no rule of its own about which file applies or what is left out.

## How it is checked

The command carries the part of property 6 of
[the architecture document](../architecture.md#how-correctness-is-shown) that milestone 3 can show:
the same answer on every platform.

| Check                                                                                                                                                                                                                                                                                                                 | Kind         |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------ |
| The built binary is run in a temporary folder that holds its own `.git` entry and `ferrocup.toml`, and its output is compared with a snapshot that is the same file on all three platforms                                                                                                                            | Default test |
| Cases: a file, a folder, a path where nothing is, a link, a path left out by a `.gitignore` file, by `exclude`, by `include`, by two at once, a path in a nested repository, a path with no `ferrocup.toml` that a `.gitignore` file ignores, a file that a search does not reach for each reason, and no path at all | Default test |
| Every output is read back: the settings by `ferrocup_config`, which must give the settings that were printed, and the header, with `# ` taken off each line, by the TOML parser                                                                                                                                       | Default test |
| Each exit code, with what standard output and standard error hold                                                                                                                                                                                                                                                     | Default test |
| A property test of the string writer: any string, written and read back by the TOML parser, is the same string, and the written form holds no control character                                                                                                                                                       | Default test |

The tests need no network, no JVM and no Git.

## What was consulted

- The product document, the architecture document and the roadmap of Ferrocup.
- The TOML specification, version 1.0.0: its sections on comments, keys, strings, integers, arrays,
  tables and inline tables.

## Open questions

None.
