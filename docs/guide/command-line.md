# The command line

`ferr` has one command for each thing it does. This page describes each one: its options, what it
prints and how it exits.

- **Results go to standard output,** and everything else, such as errors, goes to standard error.
- **Exit code 0 means success,** and 101 means that Ferrocup itself failed, which is a bug. Each
  command gives the codes between them its own meaning.
- **A program that stops reading early can change the exit code.** In `ferr licenses | head -1`,
  `ferr` can exit with 0 on one run and 2 on another. 2 is the code of `ferr licenses` for output
  that could not be written.
- **Errors are in color on a terminal.** Set the environment variable `NO_COLOR` to any text to turn
  color off.
- **Paths are printed with `/`** on every system, Windows included.

## ferr

With no command, `ferr` prints its help.

```console
$ ferr --help
Ferrocup formats and lints Java code.

Usage: ferr [COMMAND]

Commands:
  config    Show the settings for a path, and what leaves it out
  fmt       Format Java files
  licenses  Print the licenses of Ferrocup and of what it is built from
  lsp       Run the language server, which an editor starts

Options:
  -h, --help     Print this help
      --version  Print the version
```

```console
$ ferr --version
ferr 0.0.1
```

### Exit codes of ferr

| Code | Meaning                                      |
| ---- | -------------------------------------------- |
| 0    | The help or the version was printed          |
| 1    | The arguments can't be used                  |
| 2    | The help or the version could not be written |
| 101  | Ferrocup itself failed                       |

<!-- example: exits 1 -->

```console
$ ferr format
error: unknown command `format`
  = help: run `ferr --help` to see what `ferr` can do
```

## ferr fmt

Formats Java files in place.

```console
$ ferr fmt --help
Formats Java files in place.

Usage: ferr fmt [--check] [--no-gitignore] [--threads <N>] [PATH]...
       ferr fmt [--check] [--no-gitignore] [--threads <N>] --lines <FIRST>:<LAST> <FILE>
       ferr fmt [--check] [--no-gitignore] [--threads <N>] [--lines <FIRST>:<LAST>]
                --stdin-filepath <PATH>

Arguments:
  [PATH]...  Files, and folders to look for Java files in [default: the current folder]

Options:
      --check         Write no file, and list each file that would change
      --lines <FIRST>:<LAST>
                      Format only these lines of one file, with the rest of each statement or
                      declaration that they touch. The first line of a file is 1
      --no-gitignore  Also format files that a `.gitignore` file ignores
      --threads <N>   Use this many threads, or as many as the system can run at once with `0`
                      [default: 0]
      --stdin-filepath <PATH>
                      Format the text of standard input, and write it to standard output. The path
                      says which settings apply, and nothing needs to be there
  -h, --help          Print this help
```

- **Name files, folders or both.** Without a path, `ferr fmt` formats the Java files of the current
  folder and all folders below it.
- **Some files are skipped:** those that a `.gitignore` file ignores, and those that `ferrocup.toml`
  leaves out. That holds for a file you name too. `--no-gitignore` formats the ignored files, and
  `ferr config` says why a file is skipped.
- **A file is written only when it changes.** Its modification time stays otherwise.
- **The last line counts the files.** It goes to standard error, and its words may change, so a
  script should use the exit code.
- **Ctrl-C is safe.** When it writes files, `ferr fmt` finishes the one in hand, starts no other,
  and exits with 5. A second Ctrl-C stops it at once, and can leave that file incomplete.

### Check without writing

With `--check`, no file is written. Standard output has one line for each file that would change.

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21
```

`src/Done.java`:

```java
class Done {}
```

`src/Todo.java`:

```java
class Todo{}
```

<!-- example: exits 2 -->

```console
$ ferr fmt --check
src/Todo.java
1 file would change, 1 already formatted, 0 reported
```

### Format standard input

With `--stdin-filepath`, `ferr fmt` reads one file from standard input and writes the result to
standard output. Editors and scripts use this.

The path says which `ferrocup.toml` applies. No file has to be there.

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21
```

`unformatted.txt`:

```java
class Point{int x;int y;}
```

```console
$ ferr fmt --stdin-filepath src/Point.java < unformatted.txt
class Point {
  int x;
  int y;
}
```

A file that is skipped comes out as it went in, with exit code 0. When the text can't be formatted,
standard output stays empty and the exit code is not 0.

### Format some lines of a file

With `--lines`, `ferr fmt` formats only the lines from the first number to the last, and leaves the
others as they are. It takes one file, or standard input. The first line of a file is 1. A statement
that is only partly on these lines is formatted whole. The start of a method or a class is formatted
without its body, unless the lines reach into it.

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21
```

`src/Order.java`:

```java
class Order {
  int  count;

  int total( int price ) {
    return price*count;
  }
}
```

```console
$ ferr fmt --lines 4:6 src/Order.java
1 file written, 0 already formatted, 0 reported
```

`src/Order.java` afterwards:

```java
class Order {
  int  count;

  int total(int price) {
    return price * count;
  }
}
```

**Format the whole project once before you use this.** The lines get the indentation that
`ferrocup.toml` sets. In a file that was indented in another way, they look out of place until the
rest of the file is formatted too.

### Files that can't be formatted

A file with a syntax error is reported and left as it is. The other files are still formatted.

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21
```

`src/Broken.java`:

```java
class Broken {
  int x = ;
}
```

`src/Fine.java`:

```java
class Fine{}
```

<!-- example: exits 3 -->

```console
$ ferr fmt
src/Broken.java:2:10: error: expected a value for the variable
  |
2 |   int x = ;
  |          ^

1 file written, 0 already formatted, 1 reported
```

`src/Fine.java` afterwards:

```java
class Fine {}
```

### Exit codes of ferr fmt

| Code | Meaning                                                              |
| ---- | -------------------------------------------------------------------- |
| 0    | Success. With `--check`, every file is formatted                     |
| 1    | The arguments can't be used                                          |
| 2    | With `--check`, at least one file would change                       |
| 3    | At least one file or folder was reported, or the run could not start |
| 4    | The output could not be written                                      |
| 5    | A run that writes files was interrupted                              |
| 101  | Ferrocup itself failed                                               |

When more than one applies, `ferr fmt` gives the highest. So 2 means that files need formatting and
that nothing else went wrong.

A run that finds no file to format warns that there was nothing to format, and that alone does not
change the code: it is 0.

<!-- example: exits 1 -->

```console
$ ferr fmt --threads many
error: option `--threads` takes a whole number, and this is `many`
  = help: write `0`, or leave the option out, for as many as the system can run at once
```

## ferr config

Shows the settings that apply to a file or a folder, and whether something leaves it out.

```console
$ ferr config --help
Shows the settings for a path as TOML, and what leaves the path out.

Usage: ferr config [PATH]

Arguments:
  [PATH]  A file or a folder, which need not exist [default: the current folder]

Options:
  -h, --help  Print this help
```

### See the settings for a file

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21
```

```console
$ ferr config src/Main.java
# path = "src/Main.java"
# settings-from = "ferrocup.toml"
# left-out = false

java-version = 21
include = ["*.java"] # default
exclude = [] # default
ferrocup-version = "0.0.1"

[formatter]
indent-width = 2 # default
line-width = 100 # default
line-ending = "lf" # default
sort-imports = true # default
remove-unused-imports = true # default
reorder-modifiers = true # default
reflow-long-strings = true # default
format-doc-comments = true # default
remove-redundant-semicolons = true # default
remove-empty-annotation-parentheses = true # default
remove-lambda-parameter-parentheses = true # default
sort-module-directives = true # default
add-braces = true # default
uppercase-long-suffix = true # default
sort-doc-tags = true # default
off-marker = "@formatter:off" # default
on-marker = "@formatter:on" # default
```

The output is TOML, in the form of `ferrocup.toml`. `# default` marks each setting that your
`ferrocup.toml` does not set.

### Find out why a file is skipped

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21
```

`.gitignore`:

```text
/build/
```

```console
$ ferr config build/Generated.java
# path = "build/Generated.java"
# settings-from = "ferrocup.toml"
# left-out = true
# left-out-by-gitignore = { file = ".gitignore", line = 1, pattern = "/build/" }
...
```

### Exit codes of ferr config

| Code | Meaning                                                                                                            |
| ---- | ------------------------------------------------------------------------------------------------------------------ |
| 0    | The settings were printed                                                                                          |
| 1    | The arguments can't be used                                                                                        |
| 2    | No settings apply to the path, the path can't be used, or a file or folder that the answer needs could not be read |
| 3    | The output could not be written                                                                                    |
| 101  | Ferrocup itself failed                                                                                             |

<!-- example: exits 1 -->

```console
$ ferr config src test
error: unexpected argument `test`
  = help: run `ferr config --help` to see the options
```

Without a `ferrocup.toml` there are no settings to show:

<!-- example: exits 2 -->

```console
$ ferr config
.: error: no `ferrocup.toml` is at or above this path
  = help: create one in the top folder of the project, with the lines `java-version = 17` and `ferrocup-version = "0.0.1"`
```

## ferr lsp

Runs the language server. Your editor starts it, and you never need to.

```console
$ ferr lsp --help
Runs the language server on standard input and standard output. An editor starts it.

Usage: ferr lsp [--stdio]

Options:
      --stdio  Changes nothing: it is taken because many editors pass it
  -h, --help   Print this help
```

[The editor](editor.md) describes the VS Code extension. Another editor that speaks the Language
Server Protocol can run `ferr lsp` too.

### Exit codes of ferr lsp

| Code | Meaning                                                                            |
| ---- | ---------------------------------------------------------------------------------- |
| 0    | The editor shut the server down, or the help was printed                           |
| 1    | The server was stopped without a shutdown                                          |
| 2    | The arguments can't be used                                                        |
| 3    | The messages from the editor could not be read, or the output could not be written |
| 101  | Ferrocup itself failed                                                             |

With nothing on standard input, the server stops at once:

<!-- example: exits 1 -->

```console
$ ferr lsp
```

With something on standard input that is no message, it says so:

`input.txt`:

```text
hello
```

<!-- example: exits 3 -->

```console
$ ferr lsp < input.txt
error: the editor's messages can no longer be read: a line of a message's header has no colon
```

<!-- example: exits 2 -->

```console
$ ferr lsp --port
error: unknown option `--port`
  = help: run `ferr lsp --help` to see the options
```

## ferr licenses

Prints the license of Ferrocup, and the notices of the projects that `ferr` is built from.

```console
$ ferr licenses --help
Prints the licenses Ferrocup is offered under, and the license notices of the other projects that
this build of `ferr` is built from.

Usage: ferr licenses

Options:
  -h, --help  Print this help
```

### Exit codes of ferr licenses

| Code | Meaning                         |
| ---- | ------------------------------- |
| 0    | The licenses were printed       |
| 1    | The arguments can't be used     |
| 2    | The output could not be written |
| 101  | Ferrocup itself failed          |

<!-- example: exits 1 -->

```console
$ ferr licenses all
error: unexpected argument `all`
  = help: run `ferr licenses --help` to see the options
```
