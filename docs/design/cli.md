# Design: the command-line frame

This document covers the frame of `ferr`, in the crate `ferrocup_cli`: how arguments are read,
`--help` and `--version`, the exit codes when no command runs, the one layer all output goes
through, and the report when Ferrocup itself fails.
[Milestone 1 of the roadmap](../roadmap.md#1-groundwork) builds it. Each command has a design
document of its own, and this one says only what the frame gives a command. Where it disagrees with
[the product document](../product.md) or [the architecture document](../architecture.md), they are
right and this one changes.

## What it is for

The frame is everything `ferr` does that is the same for every command. A command is then only its
own arguments and its own work, and cannot print, exit or fail in a way of its own.

The command line is the first thing a person or a script depends on. Once Ferrocup is released, its
options, the line `--version` prints, its exit codes and the shape of what it prints are relied on,
and a change to any of them can break a script. So the frame starts strict: something refused now
can be allowed later without breaking anyone, and the reverse is not true.

## Already decided

| Decision                                                                                                                                                                                                                                                                                                                                                                                                                                                            | Recorded in                                                                                                                                                |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Ferrocup is one native binary, `ferr`. It runs without a JVM and never uses the network                                                                                                                                                                                                                                                                                                                                                                             | [The product document](../product.md#what-it-is)                                                                                                           |
| 0 means success, from every command                                                                                                                                                                                                                                                                                                                                                                                                                                 | [The product document](../product.md#exit-codes)                                                                                                           |
| Each command numbers its own exit codes from 1 up, and the same number can mean different things from different commands                                                                                                                                                                                                                                                                                                                                            | The product document                                                                                                                                       |
| 101 means Ferrocup itself failed, from every command, and no command gives 101 another meaning                                                                                                                                                                                                                                                                                                                                                                      | The product document                                                                                                                                       |
| When no command runs, `ferr` exits 1 when the arguments can't be used, and 2 when help or the version could not be written                                                                                                                                                                                                                                                                                                                                          | The product document                                                                                                                                       |
| `ferr --version` prints the version alone: one line, `ferr <version>`, with no commit, target or build time                                                                                                                                                                                                                                                                                                                                                         | Decided by the maintainer; recorded here                                                                                                                   |
| The frame is: arguments read with `lexopt`, help, version, exit codes, one layer that all output goes through, and a report when Ferrocup itself fails                                                                                                                                                                                                                                                                                                              | [The roadmap](../roadmap.md#1-groundwork)                                                                                                                  |
| `ferr --help` and `ferr --version` run from the built binary                                                                                                                                                                                                                                                                                                                                                                                                        | The roadmap                                                                                                                                                |
| Library crates never panic, print or exit. Only `ferrocup_cli` and `ferrocup_lsp` write to standard output or standard error                                                                                                                                                                                                                                                                                                                                        | [The architecture document](../architecture.md#rules-that-hold-everywhere)                                                                                 |
| `ferrocup_workspace` is the only crate that touches the file system                                                                                                                                                                                                                                                                                                                                                                                                 | [The architecture document](../architecture.md#the-crates)                                                                                                 |
| Snapshot tests use `expect-test`                                                                                                                                                                                                                                                                                                                                                                                                                                    | The roadmap                                                                                                                                                |
| Ferrocup's repository is `https://github.com/ferrocup/ferrocup`                                                                                                                                                                                                                                                                                                                                                                                                     | Decided by the maintainer; recorded here                                                                                                                   |
| A panic on a thread that a command started is caught around the work for one file, in the code that runs work in parallel, so the other files are still finished. It is handed to the frame, which reports it once they are done and ends the run with exit code 101                                                                                                                                                                                                | Decided by the maintainer; recorded here                                                                                                                   |
| A run that writes files catches an interrupt. The write in hand is finished, no other is started, and the run stops                                                                                                                                                                                                                                                                                                                                                 | [The product document](../product.md#the-formatter)                                                                                                        |
| Ferrocup catches the interrupt with a small piece of code of its own, which calls the system's functions in `unsafe` code. No crate is used for it. A second interrupt ends the process at once with exit code 5, by a call made from the handler, which is the only place in Ferrocup that ends the process. The file that is being written may then be left part written, so the promise that a write is never cut short covers the first interrupt alone         | Decided by the maintainer; recorded here and in [the product document](../product.md#the-formatter), and named in [the roadmap](../roadmap.md#4-formatter) |
| `ferr fmt` exits 5 when it is interrupted                                                                                                                                                                                                                                                                                                                                                                                                                           | [The product document](../product.md#exit-codes)                                                                                                           |
| Text that is written to a terminal is colored where color helps a person, such as to mark an error in the pretty form, unless the environment variable `NO_COLOR` is set to a value that is not empty. Any such value turns color off, `0` and `false` included. An empty value is ignored, as if the variable were not set. No command-line option turns color on or off. Text that does not go to a terminal is never colored. Color is added in the output layer | Decided by the maintainer; recorded here                                                                                                                   |
| What is colored is the word for the severity, and the marks under a source excerpt                                                                                                                                                                                                                                                                                                                                                                                  | Decided by the maintainer; recorded here                                                                                                                   |
| An option without the value it needs is ``option `--lines` needs a value``. An argument too many for a command, and a `--help` in the wrong place, are each ``unexpected argument `x` ``. Each has a help line that names the command's own `--help`                                                                                                                                                                                                                | Decided by the maintainer; recorded here                                                                                                                   |
| A test sends a real interrupt to the built `ferr` by calling the system's own function for it, declared in the test and called in `unsafe` code. No shell is run and no dependency is added. The maintainer approved `unsafe` code in a test on Linux, macOS and Windows, where the test needs it. It never ships                                                                                                                                                   | Decided by the maintainer; recorded here and in [the architecture document](../architecture.md#rules-that-hold-everywhere)                                 |
| On Windows the test of a real interrupt is tried when it is built, with the system's function that sends a console control event. If Windows cannot send a child what Ctrl-C sends, there is no such test there, and that is written down                                                                                                                                                                                                                           | Decided by the maintainer; recorded here                                                                                                                   |

## Decisions

### A library with a thin `main`

`ferrocup_cli` is one package with a library and the binary `ferr`. The binary's `main` does four
things: it opens standard input, standard output and standard error, it takes the arguments, it
reads the environment variable `NO_COLOR`, and it hands all of them to the library inside the guard
that reports a failure. It returns what the library gives back as the exit code. Only the handler of
a second interrupt ends the process in another way, as the maintainer decided.

**Why:** everything the frame does can then be tested with arguments and streams made in a test,
without starting a process. The tests that do start the binary check that `main` joins the pieces
correctly.

### The frame reads the arguments, the three streams and one environment variable

The frame reads one environment variable, `NO_COLOR`, and asks whether standard error is a terminal,
both for the output layer's color. `main` reads the variable and hands the library what it found, as
a value. So a test of the library gives the value, and never changes the environment of its own
process, which the tests that run beside it share. The frame reads no other variable, no file and
not the current folder. The arguments are taken as the operating system gives them, with
`std::env::args_os`, and the program's own name is dropped.

In every message, the program is written `ferr`, and never the name it was started by.

**Why:** the architecture document lets only `ferrocup_workspace` touch the file system, and the
current folder is part of it. A run that depended on the environment would differ from one machine
to the next. Color is the one thing that does, by the maintainer's decision, and it changes no byte
of text that does not go to a terminal, so a script and a test see the same bytes everywhere. The
name a program is started by differs between platforms, so printing it would make the same mistake
give different bytes.

### Arguments are read strictly

`lexopt` splits the arguments into options and values. Ferrocup decides what each means, and writes
its own help and its own errors.

- **The first value names the command.** A value that names no command is an error.
- **`ferr` has two options of its own,** `--help` and `--version`. `-h` means `--help`. `--version`
  has no short form.
- **Each stands alone.** `ferr`, `ferr --help`, `ferr -h` and `ferr --version` take nothing after
  them. An argument after one is an error, and so is a value given to one, as in `--help=x`.
- **An option comes after the command it belongs to.** `ferr` has no option that applies to every
  command, so any other option before the command is an unknown option.
- **After `--`, every argument is a value** and never an option. A `--` with nothing after it is an
  error.
- **An argument that is not valid Unicode** is kept as it is when it is a value, so a command can
  use it as a path. In a message it is shown with U+FFFD in place of each part that is not valid.

What `lexopt` makes of each unusual argument is learned by running it, and each answer is kept as a
test.

How a mistake is reported:

- Only the first mistake is reported, reading from the left. So `ferr --fast --` is told of
  `--fast`, and not of the `--`.
- An option is shown in a message as it was typed, without a value given to it. `--=x`, which
  `lexopt` reads as an option with no name, is shown whole, because `--` alone means something else.
- Short options that share one dash are one argument each. So `-hx` is an argument after `-h`, and
  its message names `-x`.

**Why:** each of these can be loosened later. A short form for `--version`, an option before the
command, or a second argument after `--help` could each be given a meaning one day, and none could
if it were quietly accepted now.

### `ferr` with no arguments prints the help

`ferr` alone does what `ferr --help` does: the help on standard output, and exit code 0.

**Why:** a person who types `ferr` wants to know what it does. Treating it as an error was
considered, and loses because nothing was asked for that could not be done.

### The help lists only what this build can do

`ferr --help` prints, on standard output:

```text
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

The `Commands:` list has one line for each command. A command's line is added by the change that
adds the command.

Every command takes `--help` and `-h`, and prints its own help on standard output with exit code 0.
The frame gives every command the two options and the words for a mistake with them, and a command
supplies its help text. A command finds them as it reads its own arguments, so that `--help` given
as the value of another option, or after `--`, is not taken for the option.

**Why:** help that lists a command the binary does not have sends a person to an error.

### `ferr --version` prints one line

```text
ferr 0.1.0
```

The line is `ferr`, a space, the version of the package as Cargo knows it, and a line feed, on
standard output, with exit code 0. The number above is an example.

Nothing else is printed: no commit, no target and no build time. So the line is the same bytes from
every build of one version, and it cannot differ between the builds of one release.

### The exit codes when no command runs

The product document gives them: 1 when the arguments can't be used, and 2 when help or the version
could not be written. 0 then means that the help or the version was printed, but for one case that
"A write that fails" describes.

These are the codes of a run that names no command: `ferr`, `ferr --help`, `ferr --version`, and
arguments in which the frame finds no command, such as a command that does not exist or an option
that `ferr` does not have.

Once the arguments name a command, every code but 0 and 101 is that command's own. The product
document's table gives them, and the command's design document says what each covers. That includes
the code for arguments the command can't use, and the code for its help when that could not be
written. A command does not take the frame's codes for these: each command has its own numbering,
and `ferr lsp` uses 1 for something else.

### A command's exit codes are one type

Each command writes its codes as one enum, with the number beside each name. The frame has such an
enum for the codes above. `main` turns the value a run ends with into the process's exit code. The
value for 101 can be made only by the frame.

A test goes through every such enum and fails if a number is 0, is 101 or more, or is used twice in
one enum.

**Why:** a code that is a bare number in the middle of a command can drift from its document. An
enum is one place to read, and the test keeps 101 for the one meaning the product document gives it.

### One layer for all output

The output layer is the only code that writes to standard output or standard error. `main` opens the
streams and hands them to it.

- **Standard output holds only a command's result:** the help, the version, and later such things as
  settings or formatted text.
- **Standard error holds everything else.** Every error and warning goes there as a diagnostic, in
  the text form of the design document for diagnostics. The layer is given the text of one subject
  at a time, as `ferrocup_diagnostics` made it, and writes it in one piece. That text comes with the
  places of its colored parts. The layer adds the escape sequences for color around them when
  standard error is a terminal and `NO_COLOR` is not set or is empty, and writes the plain text
  otherwise. Any value that is not empty turns color off, whatever it says: `0` and `false` do, as
  `1` does. An error's parts are bold red, and a warning's are bold yellow. That is the same on
  every platform, by the maintainer's decision. A Windows console obeys the escape sequences only
  while a mode of it is on, as Microsoft's documentation of virtual terminal sequences says, and
  prints them as text otherwise. `ferr` does not turn that mode on, and the standard library can't
  tell whether it is. `NO_COLOR` turns the color off there. Handling for such a console can be added
  later. Which consoles have the mode on when `ferr` starts is an open question below.
- **Text that Ferrocup words itself is UTF-8, and each of its lines ends with a line feed,** on
  every platform: the help, the version, a diagnostic, and a list such as the one a check prints. A
  result that is a file's text, such as the formatted text of standard input, is written as the
  bytes the command gives, with nothing changed. How a Windows console shows text outside ASCII is
  an open question below.
- **The layer is used from one thread,** the one `main` runs on.
- **The layer buffers standard output.** It flushes when the run ends and when a command asks, and
  checks every write and every flush.

A rule in the lint settings forbids `std::io::stdout`, `std::io::stderr` and the printing macros
everywhere in the workspace. `main` is the one exception, with the reason written beside it.

The language server writes through streams that the layer lends it: standard output itself, which it
flushes after each message, and the part of the layer that writes diagnostics to standard error.

**Why:** one layer is the only way to promise that standard output holds a result and nothing else,
which a script that reads the result depends on. One thread means a file's report cannot be split by
another file's.

### A write that fails

- **A write or a flush to standard output that fails is an error.** The frame reports it once on
  standard error and stops. When no command runs, the exit code is 2.
- **The message is Ferrocup's own words.** Only the kind of the failure chooses them: a note is
  added when the program reading the output had gone away.
- **A write to standard error that fails is ignored,** because there is nowhere left to report it.
  The exit code is not changed by it.
- **What a run wrote and did not flush is flushed when the run ends,** by the guard that "The report
  when Ferrocup itself fails" describes. The help and the version are flushed by the code that
  writes them, so that a flush that fails gives exit code 2. The guard does not know which code a
  run gives for output that could not be written. So when its own flush fails, Ferrocup itself has
  failed: the exit code is 101, and the report has the note
  `the run ended with output that was not flushed, and it could not be written`. A flush or a write
  whose error the run was given is not tried again. Who flushes the result of a command is an open
  question below.

Whether Ferrocup sees a reader go away depends on how much it still had to write when the reader
left. So `ferr --help | head -1` can end with 0 on one run and 2 on another. That is said in the
user guide when there is one.

**Why:** the result did not arrive, and a script that asked for it has to be told. Ending quietly
with 0 when the reader has gone was considered. It loses because the same code would then mean both
"here is the result" and "there is none".

**A standard output that can't be written to from the start is not seen as a failure** on Linux and
macOS: one that was closed before `ferr` started, and one that was opened for reading only. Rust
1.101.0 throws away what is written to either and reports no error, so `ferr --help >&-` prints
nothing and ends with 0. That is the one exception to the rule above, which
[the product document](../product.md#exit-codes) records, and a test runs the binary both ways. The
standard library offers no reliable way to tell these from a success.

### The report when Ferrocup itself fails

Ferrocup has failed when it panics, or when a command hands the frame an error that should not be
possible, such as edits that overlap, or the engine's result that says Ferrocup itself failed on a
file. Both are bugs in Ferrocup, and never a problem with a person's code or configuration. Both get
the same report and exit code 101. The frame hands itself one such error, which "A write that fails"
describes: output that a run left for it to flush, and that could not be written.

```text
error: Ferrocup failed, and that is a bug in Ferrocup
  = note: panicked at src/example.rs:42:9: an example of a panic's message
  = help: please report it at https://github.com/ferrocup/ferrocup/issues, with the command you ran and this message
```

- **A guard around the whole run catches a panic.** It needs panics to unwind, so the crate fails to
  compile under a profile that aborts on a panic.
- **Ferrocup's own panic hook replaces the standard library's** while the run goes on. It keeps
  where the panic happened and what it said, and prints nothing, so the report is in the same form
  as every other error. The place is written with `/` on every platform.
- **What the run had already written to standard output is flushed first,** then the report is
  written to standard error. A stream that panics when it is flushed is caught as the run is, and
  its panic is in the report.
- **A backtrace is added as a note** when the environment asks the standard library for one, through
  the variable it reads. The frame does not read the variable itself.
- **The shipped binary has no way to be made to fail on purpose:** no hidden option and no
  environment variable.

101 is also the code a Rust program ends with when a panic is not caught, so a panic that gets past
the guard still gives the failure code. A test that runs a binary confirms it.

**Why:** a person who sees the standard library's own panic text cannot tell a bug in Ferrocup from
a mistake of their own. The report says which it is and what to do.

### What the report cannot catch

- **An abort.** A stack overflow, or memory that runs out, ends the process at once with the
  platform's own status, and not 101. The architecture document's limit on nesting exists so that
  deep code is an error and not a stack overflow.
- **A panic in a destructor while another panic unwinds.** Rust aborts when it leaves the
  destructor, and no destructor of Ferrocup's catches one. So the hook writes the report of the
  first panic itself, straight to standard error, because nothing runs after it. That is the one
  write outside the output layer. It goes to a handle that `main` takes and gives the frame, so the
  lint keeps its one exception. The exit status is the platform's.
  - **The hook keeps a mark of its own for each thread,** set when it records a panic and cleared by
    the code that catches that panic. A hook that finds the mark set is in this case. The standard
    library's `std::thread::panicking` cannot tell: on Rust 1.101.0 it is already true in the hook
    for the first panic.
  - **It writes the report once.** On Rust 1.101.0 the hook runs a third time, for the abort itself.

- **A panic in the destructor of a thread-local value.** Rust 1.101.0 aborts after it with words of
  its own, and there is no report.
- **A panic while the message of another is made.** Rust makes the message of a panic before it
  calls the hook, so a value that panics when it is shown does so there. Rust 1.101.0 aborts at once
  with words of its own. The hook is not called, and there is no report.

The report that the hook writes has no color, and what the run was still holding back of standard
output is lost with the process.

### A panic on a thread that a command started

This one is caught. The hook runs on the thread that panicked, and puts the place and the message
into one list that the frame owns, behind a lock. The code that runs work in parallel catches the
panic around the work for that file and passes the fact on as the file's outcome, as the design
document for the workspace says. When the other files are done, the frame reports what the list
holds and ends the run with exit code 101.

That is the rule for a command whose work runs through the workspace's runner. A command that
catches a worker's panic itself and goes on, as the language server does, takes that panic's place
and message out of the list when it catches it, and reports them its own way. The frame then has
nothing of that panic to report, and it does not change the exit code. A panic that is still in the
list when the run ends is reported, and the run ends with exit code 101.

Two rules follow from the one list:

- **Code that catches a panic says so to the frame,** on the thread that panicked, before that
  thread does other work. That clears the hook's mark. Without it, the next panic of the thread
  would be taken for one that happens while the first unwinds. The frame gives a command two ways to
  say it: one leaves the panic in the list, and one takes it out. If code forgets to, a panic may be
  reported twice, and the run still ends with 101.
- **An error that should not be possible goes into the same list.** So a run ends with one report,
  which has a note for each failure in it, in the order they were recorded.

### What the frame gives a command

- **Its arguments,** not yet read, with `lexopt` placed after the command's name.
- **The shared mistakes,** already worded: an unknown option, an option given a value it does not
  take, an option without the value it needs, an option given twice, an argument too many, and
  `--help` in the wrong place. Each is a diagnostic about no file.
- **The output layer,** and standard input for the command that reads it. The input is handed over
  whole, because the language server reads it on a thread of its own, which can still wait for more
  when the command has ended.
- **A type for its exit codes,** as above.
- **The guard,** a way to hand over an error that should not be possible, and a way to take out of
  the frame's list a panic that the command caught and handled itself.

A command gives the frame its name, one line for the help, and its help text.

A command gets no file, no folder and no setting from the frame.

### The words

The wording is part of what a script can match. Each is written in the text form of the design
document for diagnostics.

| When                                    | Message                                                  | Note                                                                    |
| --------------------------------------- | -------------------------------------------------------- | ----------------------------------------------------------------------- |
| A value that names no command           | ``unknown command `frmt` ``                              | ``help: run `ferr --help` to see what `ferr` can do``                   |
| An option `ferr` does not have          | ``unknown option `--fast` ``                             | ``help: run `ferr --help` to see the options``                          |
| An argument after one that stands alone | ``unexpected argument `x` after `--help` ``              | ``help: `--help` and `--version` are each used alone``                  |
| A value given to an option without one  | ``option `--help` takes no value``                       | ``help: run `ferr --help` to see the options``                          |
| An option without the value it needs    | ``option `--lines` needs a value``                       | ``help: run `ferr fmt --help` to see the options``                      |
| An option that is given twice           | ``option `--threads` is given more than once``           | ``help: run `ferr fmt --help` to see the options``                      |
| An argument too many for a command      | ``unexpected argument `x` ``                             | ``help: run `ferr fmt --help` to see the options``                      |
| `--help` in the wrong place             | ``unexpected argument `--help` ``                        | ``help: run `ferr fmt --help` to see the options``                      |
| A `--` with nothing after it            | ``nothing follows `--` ``                                | ``help: remove the `--` ``                                              |
| Standard output could not be written    | `Ferrocup could not write its output to standard output` | `note: the program reading it stopped before the end`, when that is why |
| Ferrocup failed                         | `Ferrocup failed, and that is a bug in Ferrocup`         | As shown above                                                          |

Four of the shared mistakes cannot be made with the frame's own options: an option without the value
it needs, an option that is given twice, an argument too many for a command, and `--help` in the
wrong place. Their rows show them with the options of `ferr fmt`, and the help line of each names
the command's own `--help`.

### Dependencies

`lexopt`, `ferrocup_diagnostics`, and `ferrocup_text` through it. `expect-test` and `proptest`, for
tests only. All are already approved. The frame needs no build script.

### Catching an interrupt

A command that writes files registers a handler once, before its first write. The handler sets the
stop flag that the design document for the workspace describes. When the system refuses the handler,
no file is touched, and the command reports that and exits as for a run that could not start. A
command that writes no file registers nothing, and an interrupt ends it as it ends any program.

- **On Linux and macOS** the handler is registered with `signal`, for `SIGINT`. It runs in the
  middle of whatever a thread was doing, so it does only what POSIX allows there: it reads and sets
  atomic values, and for the second interrupt calls `_exit`. It allocates nothing, takes no lock and
  can't panic.
- **On Windows** it is registered with `SetConsoleCtrlHandler`, and Windows calls it on a thread of
  its own. Ctrl-C and Ctrl-Break each count as an interrupt. When the window is closed, Windows ends
  the process as soon as the handler returns, or after a few seconds. So the handler sets the flag
  and does not return, which gives the write in hand that time to finish. It never counts as the
  second interrupt. A person who logs off, or a system that shuts down, ends `ferr` as a kill does:
  Microsoft's documentation says that only services are told.
- **The code is in one private module,** `interrupt`, and is the one place in what ships where
  `unsafe` code is allowed.

**Why not the `ctrlc` crate:** Ferrocup needs a flag set, and the crate starts a thread so that a
program can do anything at all. On macOS its version 3.5.4 also brings in four crates that ship no
license text and whose project has none to copy, and no `ferr` is built without its license texts.

## How it is checked

The frame carries part of two of the architecture document's properties. For property 2, no
arguments make it panic. For property 6, what it prints and how it exits are the same on every
platform.

Every check below is a default test.

- **Tests that run the built binary,** and hold its standard output, its standard error and its exit
  code together in one `expect-test` snapshot: `ferr`, `--help`, `-h`, `--version`, an unknown
  command, an unknown option, an argument after `--help`, `--help=x`, `--help` with `--version`,
  `--` alone, and `-V`. The same snapshots run on Linux, macOS and Windows, which is what shows the
  bytes are the same. The version in a snapshot is taken from the package, so a new version changes
  no snapshot by hand.
- **Tests through the library, with streams made in the test:** a standard output that fails every
  write, one that fails only the flush, one that is full, a standard error that fails, and a
  standard output that takes everything and keeps nothing. Each checks the exit code and what
  reached standard error.
- **A test that runs the binary with a reader that has already gone,** on all three platforms. The
  test makes a pipe with `std::io::pipe`, drops the reading end, and gives `ferr` the other as its
  standard output.
- **A test that runs the binary with a standard output that can't be written to,** closed or opened
  for reading only, on Linux and macOS. A shell starts it that way. The test has not been tried on
  Windows.
- **The failure report.** A second binary, built only for tests, is the program of a test that has
  its own `main`, and that starts itself once more for each case. It runs a function that panics
  inside the same guard that `ferr` uses. Tests run it and check the report and exit code 101: a
  panic with a message, a panic without one, a panic after some output was written, and a panic
  during a panic, where only Ferrocup's own lines are checked, because the rest, the exit status
  included, is the platform's. A snapshot hides the line and column of the panic, so adding a line
  above it changes nothing. One more case hands over an error whose text panics while it is made.
  The test stops it after a time limit, because what it guards against is a run that never ends. A
  run that wrote a result and did not flush it has it written. More cases have a standard output
  that the test makes, which counts the flushes that are tried. A flush that fails when the run ends
  gives the report, after one flush. A run that reported its own flush keeps its exit code, and is
  not flushed again, even when it then panics. A run whose write failed is not flushed at all. A
  flush that panics gives the report, and one that panics after the run did is in the same report.
  One case panics with a message that panics while it is made, and the test checks only that the run
  fails and has no report.
- **Color.** Tests through the library, with a standard error that says it is a terminal and one
  that says it is not, and with `NO_COLOR` given as not set, as empty, and as `1`, `0` and `false`.
  Without color the bytes are the plain text. With it they differ only by the escape sequences
  around the colored parts. On Linux and macOS a test also runs the built `ferr` with a terminal as
  its standard error, with `NO_COLOR` not set, empty and `0`. It makes the terminal with the
  system's own functions, declared in the test and called in `unsafe` code.
- **The interrupt, from milestone 4.** The handler's work is a function of the library, and a test
  calls it once: it sets the stop flag and does nothing else. On Windows the test hands the handler
  the closing of the window instead, twice: it sets the flag, does not return and does not end the
  process. No test closes a real window. What a command then does is checked by the design documents
  for the engine and for the workspace. The second call ends the process, so it is checked only with
  a real interrupt. On Linux and macOS a test of the built `ferr` sends one. It starts `ferr fmt` on
  a project in a temporary folder, declares the C library's `kill` in the test, and calls it in
  `unsafe` code with the child's process id: once for the stop, and a second time for exit code 5.
  No shell is run and no dependency is added. The maintainer approved `unsafe` code in a test where
  the test needs it, on Linux, macOS and Windows. It never ships, and the lint settings allow it in
  the test files that need it and nowhere else. The test knows that `ferr` has registered its
  handler when the first file is written. The files after that one have so many syntax errors that
  their reports fill the pipe of standard error, which the test does not read until later. So the
  run is still going on when each interrupt is sent. On Windows the same test is tried on a runner
  in CI when it is built: it starts `ferr` in a process group of its own, and calls the system's
  function that sends a console control event, declared in the test as `kill` is. If Windows cannot
  send a child what Ctrl-C sends, there is no such test there, and this document then says so. The
  maintainer decided this. It was not tried yet, so nothing shows what an interrupt does on Windows.
  Whether Ctrl-C reaches a process in a group of its own is the first thing to find out.
- **A property test,** with `proptest`, that hands the library any list of arguments, valid Unicode
  or not: it never panics, and when the arguments name no command it ends with 0, 1 or 2.
- **The test of the exit code enums** described above.

An argument that is not valid Unicode can be made on Unix and on Windows in different ways, and on
neither in the other's. A test that runs on one platform only is asked for before it is written.

## What was consulted

- [The product document](../product.md), [the architecture document](../architecture.md),
  [the roadmap](../roadmap.md) and [AGENTS.md](../../AGENTS.md).
- The documentation of Rust's standard library, for `std::env::args_os`, `std::process::ExitCode`,
  `std::panic::catch_unwind`, `std::panic::set_hook` and `std::backtrace::Backtrace`.
- `lexopt` 0.3.2, whose README was read, and which was run on each unusual argument that the tests
  of `ferrocup_cli` hold. Its source was not read.

A statement above about what the standard library or a platform does is from that documentation, or
was found by running it where the text says so, or is an open question below.

## Open questions

| Question                                                                                                                                                         | Decided in                           | Recommendation                                                                                             |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------ | ---------------------------------------------------------------------------------------------------------- |
| What does `ferr` do on Windows when its standard output was closed before it started?                                                                            | Milestone 1, Groundwork              | Find out by running `ferr` there, and keep the answer as a test                                            |
| Who flushes the result of a command when its run ends: the command, or the frame, which would then need the command's code for output that could not be written? | Milestone 3, Configuration and files | The frame, so that no command can forget to. The guard's own flush stays for a run that is not the frame's |
| Which Windows consoles have the mode for escape sequences on when `ferr` starts?                                                                                 | Milestone 6, First release           | Find out by running `ferr` in each console that Windows ships, and decide then whether one needs handling  |
| How does a Windows console show the text outside ASCII that `ferr` writes?                                                                                       | Milestone 6, First release           | Find out by running `ferr` in each console that Windows ships, with a diagnostic that holds such text      |
