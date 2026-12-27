# Design: the benchmarks

This document covers the benchmarks: what is measured for lexing, parsing, formatting, linting and
the language server, on which inputs, what runs a benchmark, where a number is written down, and how
two commits are compared. It is not a crate of the architecture document's table: it is a check,
kept in `tools/`. Milestone 2, Java syntax, of [the roadmap](../roadmap.md#2-java-syntax) builds the
benchmarks for lexing, for parsing and for the parsing of documentation comments. Milestone 4,
Formatter, adds the one for formatting, milestone 5, Editor, the ones for the language server, and
milestone 7, Linter, the one for linting and two more for the language server. Where it disagrees
with [the product document](../product.md) or [the architecture document](../architecture.md), they
are right and this one changes.

## What it is for

Performance is the third of Ferrocup's priorities. Nothing can be said about it without a number,
and a number is only worth having if it can be believed.

A benchmark answers three kinds of question:

- **How fast is a stage now?** Each milestone that adds a stage is done only when the stage's speed
  is measured and written down.
- **Did a change make a stage slower or faster?** Two commits are measured side by side.
- **Does a design choice cost anything?** Other design documents leave a question "to the
  benchmark", such as whether a counter that the parser keeps in every build can be afforded.

A benchmark is not a test. It never passes or fails, and it shows nothing about correctness: it
carries none of the architecture document's numbered properties. It sets no threshold.

A wrong number is worse than none, because it is acted on. So much of this document is about when a
number may be believed.

## Already decided

| Decision                                                                                                                                                                                                                                                                                                   | Recorded in                                                                                                                |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| Performance is the third priority, after correctness and user experience. Lexing, parsing, the parsing of documentation comments, formatting, linting and the language server are each measured. No threshold is set yet                                                                                   | [The product document](../product.md#priorities)                                                                           |
| Each of the six has a benchmark, run on a fixed set of inputs. The numbers are written down, so that a change that makes Ferrocup slower can be seen. No threshold is set. A benchmark is a check that is asked for, and not a default test                                                                | [The architecture document](../architecture.md#how-speed-is-measured)                                                      |
| Milestone 2 builds the benchmarks for lexing, for parsing and for the parsing of documentation comments, run by a harness of Ferrocup's own, with memory measured with time, and is done when their speed and the memory each uses are measured and written down                                           | [The roadmap](../roadmap.md#2-java-syntax)                                                                                 |
| Milestone 4 builds a benchmark for formatting and one that times `ferr fmt` itself, and memory is measured. Milestone 5 builds one for the language server, and milestone 7 one for linting. Each is done when that speed is measured and written down                                                     | [The roadmap](../roadmap.md#4-formatter)                                                                                   |
| The limit on nesting depth and the size of the stack are set in milestone 2, after measuring what they cost                                                                                                                                                                                                | [The architecture document](../architecture.md#open-questions)                                                             |
| Code that recurses over nested Java runs on a thread with a large stack. The size of that stack is one constant, and every thread that such code runs on is started with it                                                                                                                                | [The architecture document](../architecture.md#rules-that-hold-everywhere)                                                 |
| That constant lives in `ferrocup_java_syntax`                                                                                                                                                                                                                                                              | Decided by the maintainer; recorded in the design document for the syntax tree                                             |
| The language server is `ferr lsp`, over standard input and output. It never writes a file. `ferrocup_engine` decides each file's result for it, and `ferrocup_workspace` is the only crate that touches the file system                                                                                    | The roadmap, and the architecture document                                                                                 |
| What is not part of what ships lives in `tools/`, outside the main workspace, in a workspace for stable Rust and one for nightly Rust. The one command that runs every default check runs them on both                                                                                                     | [The architecture document](../architecture.md#rules-that-hold-everywhere)                                                 |
| The two workspaces under `tools/` are `tools/stable` and `tools/nightly`                                                                                                                                                                                                                                   | The architecture document                                                                                                  |
| A harness of Ferrocup's own runs the benchmarks, and not a benchmark crate                                                                                                                                                                                                                                 | Decided by the maintainer; recorded here                                                                                   |
| The benchmarks are one package, `ferrocup_tool_bench`, in `tools/stable/bench`. The maintainer approved the new crate, and the architecture document lists the benchmarks among the tools                                                                                                                  | The architecture document, and decided by the maintainer; recorded here                                                    |
| The numbers are written down in one committed document, `docs/benchmarks.md`                                                                                                                                                                                                                               | Decided by the maintainer; recorded here                                                                                   |
| The parser's count of looks is behind a feature that the benchmarks leave off, because `parse` on the corpus was seen to be slower with it, twice, by more than one part in a hundred                                                                                                                      | Decided by the maintainer; recorded in the design document for the parser                                                  |
| In the benchmarks, a corpus file is read at the newest Java version Ferrocup reads                                                                                                                                                                                                                         | Decided by the maintainer; recorded here                                                                                   |
| No crate for fast byte search is a dependency, in the lexer or in `ferrocup_text`, unless the benchmarks show the need                                                                                                                                                                                     | Decided by the maintainer; recorded in those two design documents                                                          |
| `ferr` itself is timed, from its start to its end, on a copy of the corpus                                                                                                                                                                                                                                 | Decided by the maintainer; recorded here                                                                                   |
| `ferr-fmt` is run at one thread and at many. The number is set through the command-line option for the number of threads                                                                                                                                                                                   | Decided by the maintainer; recorded here                                                                                   |
| Memory is measured                                                                                                                                                                                                                                                                                         | Decided by the maintainer; recorded here                                                                                   |
| A benchmark of a stage counts the allocations, the bytes allocated and the most bytes live at once, in one iteration. A global allocator of the harness's own, in the benchmark package, counts them. It wraps the system's allocator, and it is the one place, tests and `ferr` aside, with `unsafe` code | Decided by the maintainer; recorded here and in [the architecture document](../architecture.md#rules-that-hold-everywhere) |
| The most memory the `ferr-fmt` process held is not measured at first. The standard library does not give it for a child process                                                                                                                                                                            | Decided by the maintainer; recorded here                                                                                   |
| Instructions are not counted with an outside tool, unless the noise check shows that times cannot see a change that matters. Such a tool is run, and not depended on                                                                                                                                       | Decided by the maintainer; recorded here                                                                                   |
| Opening a document is measured, once the benchmark can tell that the work is over                                                                                                                                                                                                                          | Decided by the maintainer; recorded here                                                                                   |
| The server is measured with many requests in progress at once only if its number of workers is to be set by a measurement. One more benchmark then sends a request for each of sixteen open documents at once, and times the last answer, with one worker to eight                                         | Decided by the maintainer; recorded here                                                                                   |
| The built `ferr lsp` is timed as a process, from its start to its answer to `initialize`                                                                                                                                                                                                                   | Decided by the maintainer; recorded here                                                                                   |
| A benchmark warms up for half a second and takes 30 samples of 10 milliseconds, and a comparison is five runs a side, until the benchmarks of the lexer and the parser show otherwise                                                                                                                      | Decided by the maintainer; recorded here                                                                                   |
| Numbers are recorded from a developer's machine and from the CI job. Every recorded run names where its numbers came from, and either may be the source                                                                                                                                                    | Decided by the maintainer; recorded here                                                                                   |
| The requests for diagnostics and for code actions get benchmarks in milestone 7: `lsp-diagnostics` and `lsp-actions`, measured as `lsp-format` is                                                                                                                                                          | Decided by the maintainer; recorded here                                                                                   |
| One iteration of `lint` is one walk with the default rules, from trees parsed before the clock. The rounds of fixing are measured apart, if at all                                                                                                                                                         | Decided by the maintainer; recorded here                                                                                   |
| Default tests need no network, no JVM and no fetched files                                                                                                                                                                                                                                                 | The architecture document                                                                                                  |
| Fetched test input comes from a project that is not related to lexing, parsing, formatting or linting, whose license allows the use. It may be read, and it is never committed. The corpus is made of such code                                                                                            | [The architecture document](../architecture.md#how-correctness-is-shown)                                                   |
| The corpus starts as the latest release of Apache Commons Lang, pinned, and is likely to grow                                                                                                                                                                                                              | The roadmap                                                                                                                |
| A committed list names each project of the corpus, with its repository, its release, the full hash of that release's commit and its license. A small tool in `tools/` fetches that one commit into a folder that Git ignores                                                                               | Decided by the maintainer; recorded in the design document for the comparison with javac                                   |
| A check that is asked for runs in a CI job of its own that has what it needs, and by hand with a recipe of its own                                                                                                                                                                                         | Decided by the maintainer; recorded in the design document for the comparison with javac                                   |
| No `unsafe` code in what ships but one module. Each dependency is approved by the maintainer before it is added                                                                                                                                                                                            | The architecture document                                                                                                  |
| A crate that is not in the architecture document's table needs the maintainer's yes first                                                                                                                                                                                                                  | [The architecture document](../architecture.md#the-crates)                                                                 |

## Decisions

### What each benchmark measures, and when it arrives

| Benchmark         | One iteration                                                                                                                                                                         | Arrives in  |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------- |
| `lex`             | The lexer's one function, on every file of the input                                                                                                                                  | Milestone 2 |
| `parse`           | The parser's one function, on every file of the input. It runs the lexer itself, so its time holds the lexer's                                                                        | Milestone 2 |
| `lines`           | Building the index of lines of `ferrocup_text`, for every file of the input                                                                                                           | Milestone 2 |
| `doc`             | The documentation comment parser for each comment's form, on every documentation comment of the input                                                                                 | Milestone 2 |
| `thread`          | Starting a thread with `STACK_SIZE` bytes of stack, parsing an empty file on it and joining it                                                                                        | Milestone 2 |
| `format`          | The formatter's one function, on the tree of every file that has no syntax error, with the default options                                                                            | Milestone 4 |
| `ferr-fmt`        | The built `ferr fmt`, started as a process on a fresh copy of the corpus, from its start to its end. It is run at one thread and at the number the system gives                       | Milestone 4 |
| `lint`            | The linter's one walk, with the rules that are on by default, on the tree of every file that has no syntax error. No fix run                                                          | Milestone 7 |
| `lsp-format`      | One request to format a whole document, sent to a running server: from the first byte of the request to the last byte of its answer                                                   | Milestone 5 |
| `lsp-range`       | One request to format a range, which is one method in the middle of the document, timed in the same way                                                                               | Milestone 5 |
| `lsp-change`      | One character typed into an open document and taken out again, as two notices of a change, then the request of `lsp-ping`                                                             | Milestone 5 |
| `lsp-ping`        | One request whose method the server does not know, and the error that answers it                                                                                                      | Milestone 5 |
| `lsp-open`        | One notice that a document was opened, then the request of `lsp-ping`, so that the time is the taking in of the text. Opening a Java document starts no other work before milestone 7 | Milestone 5 |
| `ferr-lsp`        | The built `ferr lsp`, started as a process, from its start to its answer to `initialize`                                                                                              | Milestone 5 |
| `lsp-diagnostics` | One request for a document's diagnostics, timed as `lsp-format` is                                                                                                                    | Milestone 7 |
| `lsp-actions`     | One request for the code actions at a place in a document, timed in the same way                                                                                                      | Milestone 7 |

The architecture document names six: lexing, parsing, the parsing of documentation comments,
formatting, linting and the language server. `lines` is added here, because the design document for
`ferrocup_text` leaves a question to the benchmarks of milestone 2, and no other row would answer
it. The language server's are the rows that start with `lsp-`, and `ferr-lsp`, which "The language
server is measured through a running server" describes.

- **A benchmark is named by its stage and its input,** such as `parse/corpus-commons-lang` or
  `lex/comments`. The name does not change when the input's content does.
- **An input's name says its size,** as in `lex/comments-256k`, `lex/comments-1m` and
  `parse/corpus-commons-lang`. This document leaves the size out where it means both.
- **`lex` and `parse` read every shape. `lines` reads `members`, `comments` and `non-ascii`,**
  because an index of lines depends on how long the lines are and on whether they are ASCII, and on
  nothing else in them. `doc` reads `comments` and `markdown`, as the other shapes have few
  documentation comments.
- **`parse/empty` parses one empty file** on the thread that is already running, so that
  `thread/empty` has something to be read against.
- **A benchmark calls what a caller calls.** It uses the public functions that the design documents
  for the lexer, the parser, the formatter, the linter and the language server name, and nothing
  inside a crate.
- **The clock covers the call and the dropping of what it gives back.** Freeing a tree is a cost
  that every caller pays.
- **Everything else is done before the clock starts.** The files are read into memory and pass the
  check of a file. A shape, described below, is built. For `format` and `lint`, every file is
  parsed. So `format` measures the formatter alone, as its design document asks.
- **`doc` times the two documentation comment parsers alone.** Before the clock, each file is parsed
  and its documentation comments are found: each `/** */` comment, and each run of `///` lines. One
  iteration calls the parser for a traditional comment or the one for a Markdown comment on each of
  them. Its speed is given for each byte of comment, and not of file. The count `comment-bytes` is
  what `run` works that out from. Its counts are the comments of each form, their bytes, their
  pieces and nodes, and the problems the parsers list.
- **The parser's own share is worked out, not measured:** the time of `parse` less the time of `lex`
  on the same input. `parse` takes text and not tokens, so there is nothing else to time.
- **Every benchmark of a stage runs on one thread.** A benchmark of code that recurses over nested
  Java, as `parse` does, runs on a thread started with `STACK_SIZE` bytes of stack, a constant of
  `ferrocup_java_syntax`. The thread is started once, before the clock. The language server starts
  threads of its own, and its benchmarks are the one exception, described below.
- **`format` runs twice:** as `format` with the default options, and as `format-layout` with every
  switch off, so that the cost of the rewrites is seen apart from layout. Both read every shape but
  `broken`, whose files are left out for their syntax errors.
- **The input of `format` is the files that are formatted.** Its fingerprint and its speed are of
  those alone, and a file that is left out is counted. Its counts are the nodes of the trees, the
  edits, the bytes of the results and the files with syntax errors. Before the clock, each result is
  parsed and formatted once more: it has no syntax error, and it gives no edits.
- **Counts are recorded beside the time.** The files, the bytes, the tokens, the nodes and the
  syntax errors. No machine and no load changes one of these counts. The parser's count of looks at
  a token is not among them, because the parser that ships does not count. The exceptions are the
  three counts of memory, described under "Memory is counted by an allocator of the harness's own",
  and the threads that `ferr-fmt` counts.
- **Speed is given as bytes for each second** as well as time for each iteration, so that two inputs
  of different sizes can be read side by side.

The design documents of milestones 4, 5 and 7 say what their stage's function is. This document
gives them the inputs, what runs the benchmark, and the record.

**Why one thread:** a change to a stage moves that stage's cost for each byte, and one thread shows
that with the least noise. How well Ferrocup uses many threads is a property of the whole command.
The benchmark `ferr-fmt` times the command.

The two benchmarks that start a process, `ferr-fmt` and `ferr-lsp`, differ from the rest in four
ways. Each needs the `ferr` of the same commit, which the recipe builds with the release profile
before the benchmark starts, and is given its path. `ferr-fmt` makes a fresh copy of the corpus
before each iteration, outside the clock, because a run rewrites the files. A fetched project has no
`ferrocup.toml`, and two of its keys are required. So the benchmark writes two things at the top of
each copy, as the benchmarks of the language server do: a `ferrocup.toml` that names the newest Java
version Ferrocup reads and the version of the `ferr` that is timed, and nothing else, and an entry
named `.git` where the copy has none, so that no `.gitignore` file above the copy leaves its files
out. After each run it checks the exit code before the time is kept: 0, or the code for a file that
was reported when the corpus holds a file with a syntax error. One sample is one iteration, since a
run lasts far longer than 10 milliseconds. How many samples are taken, and how long it warms up, are
those of every benchmark until the first numbers show how long a run is, and are then set. And the
test that runs each iteration once leaves both out, because they need a built binary and `ferr-fmt`
needs fetched files.

`ferr-fmt` works so:

- **Its two names are `ferr-fmt/corpus-<project>`,** at the number of threads the system gives, and
  `ferr-fmt-1-thread/corpus-<project>`. Both name their number to `--threads`.
- **The copy holds the project's Java files,** the ones the other benchmarks read, in the system's
  temporary folder. It is removed after the run, and after a run that stops with an error. A run
  that is interrupted leaves it there.
- **The result is checked before the clock.** `ferr` is run once, and each file it leaves is
  compared with what the formatter gives for it. A file that is reported must stay as it was.
- **The exit code is then checked after every run.** It is 3, the code for a reported file, when a
  file of the project is refused or has a syntax error, and 0 when none is. A problem in
  `ferrocup.toml` gives 3 too, so in a project with a reported file only the check before the clock
  tells the two apart.
- **Its counts are the threads, the files that change and the files that are reported.** The number
  of threads is the machine's, and not the input's.

`ferr-lsp` works so:

- **Its name is `ferr-lsp/none`,** because it has no input.
- **The clock covers the start alone:** from the start of the process to the last byte of its answer
  to `initialize`. After the clock, the answer is checked, the server is told to shut down and to
  exit, and its exit code must be 0. A process that is still there when something went wrong is
  stopped.
- **Its counts are the bytes sent and the bytes of the answer.**

For both, the program is told where `ferr` is with the option `--ferr`, which the recipes give.
Without it they are left out, and a line says so.

**Why public functions only:** a number for something no caller calls says nothing a user would
feel, and a benchmark that reaches inside a crate breaks whenever the crate is tidied.

### The inputs are the corpus, and shapes written for Ferrocup

There are two kinds of input. Both are fixed: neither changes unless a change says that it does.

**A shape** is a short unit of Java text, written for Ferrocup and committed, with a rule that
repeats it to a size. The file is built in memory, before the clock starts, and is never written to
disk. A marker in the unit is replaced by the number of the repeat, so that names differ. The first
shapes:

| Shape       | What it holds                                                                                                                        | What it isolates                                                |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------- |
| `members`   | A class of fields and methods: ordinary statements and expressions, generic types, lambdas, annotations, comments                    | Ordinary code, with no network                                  |
| `modern`    | Records, sealed types, patterns in `switch`, record patterns, text blocks and `var`                                                  | Syntax that a corpus project written for an older Java may lack |
| `comments`  | Long block comments, runs of line comments, and documentation comments with tags                                                     | The lexer's reading of comments, and later the reflow of them   |
| `markdown`  | Runs of `///` lines with headings, lists, fenced code, links to program elements, a table and tags                                   | The parser for Markdown comments, whatever the corpus holds     |
| `literals`  | Strings with escape sequences, text blocks, and numbers of every form                                                                | The lexer's reading of literals                                 |
| `escapes`   | The `members` text with the letters of its names written as Unicode escapes                                                          | The lexer's slow path, where no fast path may be taken          |
| `non-ascii` | Names and strings in letters outside ASCII                                                                                           | The identifier tables                                           |
| `lookahead` | The places where the parser must look ahead: a `<` that may open type arguments, a `(` that may open a cast or a lambda's parameters | The parser's lookahead                                          |
| `nested`    | Blocks, parentheses and lambdas, each nested to one level under the limit                                                            | The cost of depth                                               |
| `chain`     | One expression of 10,000 operators, and one chain of 10,000 calls                                                                    | The loops that read a run at one level                          |
| `broken`    | The `members` text with one token removed at a fixed step                                                                            | Error recovery                                                  |

- **Each shape is built at two sizes,** 256 KiB and 1 MiB, by repeating. `nested` and `chain` repeat
  a whole nest or a whole chain. A time that grows by much more than four between the two sizes is a
  sign of work that is not linear. The repeats stop at the first that reaches the size, so a chain,
  whose unit is long, goes past it.
- **Each shape is read at the newest Java version Ferrocup reads.**
- **Every shape but `broken` must have no syntax error.** The benchmark checks that before the clock
  starts and stops if it does not hold. A slip in a unit would otherwise turn a benchmark of parsing
  into a benchmark of recovery, and nobody would see it.
- **The `escapes` shape is built by code that makes the backslash,** as the pitfall in
  [AGENTS.md](../../AGENTS.md#pitfalls) says, and a test counts the escapes in what was built.
- **A shape is added or changed by a change of its own,** which says that the earlier numbers for
  that shape no longer compare. The one exception is `nested`, whose depth follows the limit on
  nesting: the change that sets the limit records its numbers again, and says the same.

**The corpus** is every file whose name ends in `.java` in each project of the committed list, read
from the folder that the fetching tool fills, in the order of their paths as bytes. That is the set
the comparison with javac uses.

- **Each project is an input of its own,** so adding a project adds benchmarks and leaves the
  numbers of the others as they were.
- **Each file is read at the newest Java version Ferrocup reads.** A file with a syntax error at
  that version is still lexed and parsed. It is left out of `format` and `lint`, and counted.
- **A file that the check of a file refuses is left out and counted.**
- **The benchmark never fetches.** Where the folder is missing, the benchmarks on the corpus are
  skipped, and a line says so. An option turns the skip into a failure, and the CI job uses it.
- **Nothing of a corpus file is written down but counts and times.**

**Each input has a fingerprint:** the number of its files, the number of its bytes, and a 64-bit
FNV-1a hash of each file's length and bytes, in order. It is recorded with every result. Two results
are compared only when their fingerprints are equal.

**Why both kinds:** the corpus is what real code looks like, and its number is the one a user would
feel. But it needs a fetch, its numbers stop comparing when its pin moves, and one number mixes
every cost. A shape runs anywhere with no network, changes only on purpose, and holds one cost, so a
slower number points at a cause.

**Why a shape and not a large committed file:** a unit of twenty lines can be reviewed, and one unit
gives any size. The price is that repeated text is not real code: a processor learns a pattern that
repeats. So a shape's number is read against the same shape's earlier number, and never as
Ferrocup's speed. The corpus gives that.

**Why not the hand-written inputs of the tests:** they grow with every change to the grammar, so
they are not a fixed set.

### The language server is measured through a running server

The rows that start with `lsp-` measure what a person waits for in an editor: the time from a
message going in to its answer coming out.

- **The server is the real one.** Before the clock starts, the benchmark calls `serve`, the one
  entry point of `ferrocup_lsp`, in its own process, with streams that it holds in memory. It does
  the opening exchange and opens the documents. After the last sample it sends `shutdown` and
  `exit`, and checks that the server says it stopped after a shutdown.
- **The clock covers one exchange:** from handing the server the first byte of a message to reading
  the last byte of its answer. For a request to format, that holds the reading of the frame and of
  its JSON, the hand to a worker and back, the finding of the settings, the engine's parsing and
  formatting, the turning of each edit into positions, and the writing of the answer.
- **One message at a time.** The benchmark sends a message and waits for its answer before it sends
  the next, as a person who formats a file does. So one piece of work is in progress at any moment.
  The server's own threads do it, which is the one exception to the rule of one thread, and the
  server starts its workers with `STACK_SIZE` bytes of stack itself.
- **A notice has no answer, so a request follows it.** `lsp-change` ends with a request whose method
  the server does not know. The server handles messages in the order they arrived, so the
  `MethodNotFound` error that answers it comes only after the two changes were applied. `lsp-ping`
  is that request alone. The cost of a change is worked out: the time of `lsp-change` less the time
  of `lsp-ping`, halved.
- **Each change carries a higher version than the last.** The version is written into its place in
  the notice as it is sent. The rest of every message is made before the clock starts.
- **The unit for positions is UTF-16,** which every editor must support and which needs counting.
  `lsp-format/non-ascii` is run with UTF-8 as well, to show what the counting costs.
- **The settings come from a folder made for the run.** `ferrocup_workspace` reads the disk for
  every piece of work, so these benchmarks need a `ferrocup.toml` on the disk. Before the clock, the
  benchmark makes a folder in the system's temporary folder. At its top are an empty file named
  `.git`, which makes that folder the root whatever lies above it, and a `ferrocup.toml` that names
  the newest Java version Ferrocup reads and Ferrocup's own version, and nothing else. The folder is
  removed after the run. No Java file is written: the server formats an open document from the text
  it was sent.

The inputs:

| Benchmark                        | Inputs                                                                                                             |
| -------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| `lsp-format`                     | The `members`, `comments` and `non-ascii` shapes at both sizes, each project of the corpus, `unit` and `unit-deep` |
| `lsp-range`, `lsp-change`        | The `members` shape at both sizes. The method, and the character typed, are in the middle of the document          |
| `lsp-ping`                       | None                                                                                                               |
| `lsp-open`                       | The `members` shape at both sizes, and `unit`                                                                      |
| `lsp-diagnostics`, `lsp-actions` | The inputs of `lsp-format` and of `lsp-range`, set when milestone 7 adds them                                      |
| `ferr-lsp`                       | None                                                                                                               |

- **On the corpus, every file is open before the clock,** and one iteration asks for each to be
  formatted, in turn. A file that the engine leaves as it is answers with no edits, and is counted.
- **`unit` is one unit of the `members` shape, not repeated,** in a document one folder below the
  `ferrocup.toml`. `unit-deep` is the same text sixteen folders below it, with a `.gitignore` file
  in each folder. In a document that small, nearly all the time is the server's own. The difference
  between the two is what it costs to look for the settings through folders.
- **The counts** are the bytes of what was sent, the bytes of the answer, and the number of edits in
  it. The bytes are those of the bodies. The address of the folder made for the run is not counted,
  because its length differs between machines and processes. An answer that has another length than
  the one that was checked stops the benchmark.
- **The names** are `lsp-format`, `lsp-range`, `lsp-change`, `lsp-ping` and `lsp-open` with their
  input after them, such as `lsp-format/members-256k`, `lsp-format/unit-deep` and `lsp-ping/none`.
  The one with UTF-8 is `lsp-format-utf-8`.
- **In `lsp-open` the document is open already,** so that an iteration leaves the server as it found
  it. The server then drops the text it held, and also says in its log that the document was opened
  again, which is in the time.
- **What the server and the engine add is worked out:** the time of `lsp-format` less the times of
  `parse` and `format` on the same input.
- **A benchmark stops rather than time the wrong thing.** Before the clock, one exchange is checked:
  the answer is a result and not an error, and it holds as many edits as the engine gives for the
  same text and settings, where edits that touch count as one, because the server joins them. During
  the run the benchmark stops if an answer to a request to format is an error, or if the server
  sends `window/showMessage`, which it does only when it lets a document go or a worker fails. A
  document that was let go would drop every later change without a word, and the number would be
  fast and wrong.

**Why through `serve`, and not the built `ferr lsp`:** in one process there is no pipe and no second
program, so the time is the server's and not the system's. It is also the entry point that the
server's own tests drive. What a pipe and the start of a process add belongs with timing the built
`ferr lsp`, which the benchmark `ferr-lsp` does.

**Why whole exchanges, and not the parts:** an editor calls nothing but `serve`. A number for the
applying of a change alone, or for the turning of positions alone, would need a way into the crate
that no caller has.

**What this leaves out:** many requests in progress at once, and the requests that milestone 7 adds.
The first is measured only if the number of workers is to be set by a measurement. The second get
`lsp-diagnostics` and `lsp-actions` in that milestone.

### A harness of Ferrocup's own runs the benchmarks

The maintainer decided that a harness of Ferrocup's own runs the benchmarks, and not a benchmark
crate. It is a module of a few hundred lines in the benchmark package: a loop around
`std::time::Instant`, a middle value, the record and the comparison. It brings no dependency. It
must:

1. build on stable Rust, with the settings `ferr` is released with;
2. warm up, take many samples, and give their middle value and their spread;
3. take an input that is already prepared, and keep the compiler from removing the work, with
   `std::hint::black_box` on what goes in and what comes out;
4. give its numbers in the form of the record below, or in a form that a small step can turn into
   it, with the counts beside the times;
5. run as a process that can be started many times, so that two builds can be run in turn;
6. keep what a benchmark prepared alive from one iteration to the next, and let the benchmark close
   it after the last, as a running language server needs.

**What this costs:** the statistics are Ferrocup's own to get right, and a mistake in them gives a
number that looks right. So they are kept plain, with no model of outliers and no interval, and each
is tested against lists whose answers are worked out by hand. How much plain statistics miss on work
that allocates is not known. A loop of this kind, written for this document, agreed with itself to
within half a percent across ten processes, on work that allocates nothing.

**Why not a benchmark crate:** the two were weighed as below, and then the documentation of three
crates was read against the six needs.

|                    | A benchmark crate                                                                                                                                                                                                                                       | A harness of Ferrocup's own                                                                                                                                                              |
| ------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| What it is         | An existing crate for benchmarks, such as Criterion or Divan, as a dependency of the benchmark package alone                                                                                                                                            | A module of a few hundred lines in the benchmark package: a loop around `std::time::Instant`, a middle value, the record and the comparison                                              |
| What it gives      | Statistics that many projects have used and checked, and less code to write here                                                                                                                                                                        | Nothing to approve, pin or update. The record, the counts and the running in turn are made to fit                                                                                        |
| What it costs      | A dependency and everything it depends on: approved, pinned in the lock file of the workspace under `tools/`, checked for its licenses, and updated. It never reaches `ferr`. How many crates it brings is counted with `cargo tree` when it is weighed | Code to write, test and keep. The statistics are Ferrocup's own to get right, and a mistake in them gives a number that looks right. They are plainer: no model of outliers, no interval |
| What was not known | What a crate does where its documentation is silent. Nothing was built or run                                                                                                                                                                           | How much its plain statistics miss on input that allocates                                                                                                                               |

#### What three crates' documentation says

The published documentation of three crates was read against the six needs: Criterion 0.8.2, Divan
0.1.21 and Tango 0.9.0, which is the crate `tango-bench`. Nothing was built or run, and no source
was read. "Not stated" means only that the pages read do not say.

| Need                                               | Criterion                                                                                                                                                                                                        | Divan                                                                                                                             | Tango                                                                                                                            |
| -------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| 1. Stable Rust                                     | Needs Rust 1.86                                                                                                                                                                                                  | Needs Rust 1.80                                                                                                                   | Says stable Rust is supported on Linux, macOS and Windows                                                                        |
| 2. Warm-up, samples, a middle value and a spread   | The warm-up, the time and the number of samples are set. It reports a mean, a median, their spread and an interval. The lowest and the quartiles are not reported, but every sample is kept in a file            | The number and the size of samples are set. It reports the fastest, the slowest, the median and the mean. A warm-up is not stated | The time and the number of samples are set. It reports the difference between two builds. Which statistic that is, is not stated |
| 3. A prepared input                                | A closure makes the input outside the timed part                                                                                                                                                                 | Inputs are made outside the timed part                                                                                            | Not stated                                                                                                                       |
| 4. A form the record can be made from, with counts | A file of raw samples. Its documentation calls the file stable, and also on its way out in favor of the JSON of a separate program. Only times are measured, so a count would be recorded by Ferrocup's own code | A table on the terminal, and nothing else. JSON and CSV are listed as plans                                                       | A CSV file of raw samples, whose columns are not stated. A measure of one's own can be written, with no example of a count       |
| 5. Two builds, run in turn                         | Each run is a process. A comparison is with a stored earlier run. Running two builds in turn is not stated                                                                                                       | No comparison of any kind. One is listed as a plan                                                                                | This is what the crate is for. It runs the two builds in step, the second as a child process, through shared memory              |
| 6. Something kept alive across iterations          | Its documentation says to start threads or processes before the benchmark. Closing them after is not stated                                                                                                      | Not stated                                                                                                                        | Not stated                                                                                                                       |
| Which thread runs the benchmark                    | Not stated                                                                                                                                                                                                       | The calling thread, when asked for                                                                                                | One thread, unless asked for two                                                                                                 |
| What it brings                                     | 15 direct dependencies, and two more by default that can be turned off                                                                                                                                           | 6 direct dependencies, one of them a procedural macro                                                                             | 13 direct dependencies on any one system. Its own page says the project is in its early stages                                   |

- **None meets all six as documented.**
- **Divan fails needs 4 and 5:** it writes nothing a program can read, and compares nothing.
- **Criterion comes closest.** It would supply the loop and the statistics. The record, the counts,
  the fingerprints, the running in turn and the comparison would still be Ferrocup's own, built on a
  file of samples whose future its own documentation leaves unclear.
- **Tango does the running in turn itself, in its own way.** Taking it would replace this document's
  comparison and its record, and not fit them.
- **Which thread a benchmark runs on matters** for `parse`, which needs a thread with `STACK_SIZE`
  bytes of stack. Only Divan's documentation says. A harness of Ferrocup's own starts that thread
  itself.

### The benchmarks live in one package under `tools/`

One package, `ferrocup_tool_bench`, in `tools/stable/bench`, in the workspace for stable Rust. It
builds one program. It holds the benchmarks, the units of the shapes, the harness that runs a
benchmark, the record and the comparison. It depends on the crates that ship by their paths, and
from milestone 5 `ferrocup_lsp` is one of them.

It is a new crate, which the maintainer approved, and the architecture document lists it among the
tools of that workspace.

The program has three actions:

- **`list`** prints the name of every benchmark.
- **`run`** runs the benchmarks whose names match a filter, prints a table, and writes a result file
  when an option names one.
- **`compare`** reads result files of two builds and prints them side by side.

Two recipes, `just bench` and `just bench-compare <commit>`, run them. The second measures the
working tree against the commit it is given. Given a second commit, it measures that one and not the
working tree, so a commit is compared with itself by naming it twice. Its option `first` says which
build starts each turn.

**The build is the one `ferr` is released with.** The workspace under `tools/` has a release profile
of its own, so it is kept equal to the main workspace's: a default test compares the text of the two
profile sections, line by line, and fails when they differ. `run` refuses to start in a build with
debug assertions. The design document for the lexer says that such a build lexes every file twice,
so its number would mean nothing.

**Why not a `benches` folder in each crate:** the architecture document puts what does not ship in
`tools/`. And the harness, the inputs, the record and the comparison are shared by every stage, so
they need one home.

### Memory is counted by an allocator of the harness's own

The maintainer decided that memory is measured, and how. The benchmark program sets a global
allocator that wraps the system's and keeps three numbers: the allocations made, the bytes
allocated, and the most bytes live at once. The harness reads them before an iteration and after it.
The allocations and the bytes allocated of the iteration are the differences. For the peak, the
harness sets the allocator's high mark to the bytes live at the start, and the peak of the iteration
is the high mark at its end less that start. So memory that was live before the iteration, such as
the input, is not counted, and memory that the iteration frees cannot take a count below zero. Each
is written as a `C` record: `allocations`, `allocated-bytes` and `peak-bytes`.

These three are not like the other counts. They depend on the target, whose pointers have a size,
and on the compiler, whose standard library decides how a collection grows. So they compare only
where the target and the compiler are the same. In a benchmark of the language server they also
depend on what the server's threads were doing as the iteration started and ended, and how they
overlapped, so each can differ from one run to the next.

An iteration leaves what it keeps as it found it. How many iterations come before the counted one
depends on the clock, so something that grew from one to the next would be counted in one run and
not in another.

- **This is the only `unsafe` code outside tests and `ferr`.** The standard library's trait for an
  allocator cannot be implemented without it. The code is one small file of a tool that never ships,
  it only passes each call on to the system's allocator and adds to a counter, and it is reviewed as
  a high-risk change.
- **The counters are atomic,** so the allocations of every thread are counted, which the benchmarks
  of the language server need.
- **The counted iteration is one of its own,** after the last sample, so nothing is read or reset
  inside the clock. The allocator still adds to its counters in every sample. A build that uses the
  system's allocator directly was faster in no benchmark, so samples are timed in the program that
  counts.
- **A block that changes its size counts as one more allocation, with all of its new size.** For the
  most bytes live at once it takes the place of the old block, though the system may hold both for a
  moment while it copies.
- **The memory of a process the harness starts is not measured at first.** That is `ferr-fmt`. The
  standard library reports no memory for a child process, so a number waits for a tool of each
  system that is run and not depended on.

**Why not a crate:** the documentation of five was read. Each gives a part: `peak_alloc` the most
bytes live and no counts; `stats_alloc` the counts, with no peak stated and no release since 2022;
`dhat` both, with no way to set them to zero between iterations and eight dependencies;
`memory-stats` neither. `cap` is made to limit what a program allocates, and what it counts is not
relied on here. One file of Ferrocup's own gives all three numbers with no dependency.

### How a result is recorded

`run` writes a result file in plain text, in a format of Ferrocup's own, one record on a line,
fields separated by one space, so that it is read with no dependency.

```text
ferrocup-bench 1                     the version of this format: once, first
commit <hash> <clean|dirty>          the commit that was built, and whether files had changed
rustc <version>                      the compiler, as it names itself
target <triple>                      what the program was built for
machine <label>                      a person's name for the machine, or the CI job
B <name>                             one for each benchmark, followed by that benchmark's records
I <files> <bytes> <hash>             the fingerprint of its input
T <samples> <median> <min> <q1> <q3> nanoseconds for one iteration
C <count> <value>                    a count, such as `tokens` or `nodes`
```

- **The recipe asks `git` and `rustc`** for the commit, the compiler and the target, and hands them
  to the program.
- **A time has one digit after the point,** as in `1234.5`, so that an iteration of a few
  nanoseconds still has a number.
- **The quartiles are the middles of the lower and the upper half of the samples.** Of an odd number
  of samples, the middle one is in neither half.
- **The table that `run` prints is Markdown,** so that it can be copied into the document below.
- **The machine's label is typed by a person, or given by the CI job,** which names itself, its
  runner and the runner's processor. The recipes take it from the environment variable
  `FERROCUP_BENCH_MACHINE`. Nothing in the standard library names the hardware. The maintainer
  benchmarks on a machine of their own and in CI, so every record says which.
- **A result file is not committed.** It is written under a folder that Git ignores. A file from
  another machine compares with nothing, and one from another day is not to be trusted.

**The numbers are written down in one committed document,** `docs/benchmarks.md`. The change that
adds it adds it to the repository map. It has one section for each recorded run: the commit that was
built, the date, the machine, the compiler, and a table with each benchmark's input size, middle
time, bytes for each second, counts, and the noise that was measured at that sitting. A change that
records its own numbers names the commit it is built on, and says that its own files were in the
tree. A section is added:

- by the change that adds a stage's benchmark, which is what the roadmap's "measured and written
  down" asks for;
- by the change that closes a milestone;
- by a change that is made for speed, or that is known to cost speed.

A section is never edited afterwards. The times of two sections compare only where the machine and
the compiler are the same. The counts compare wherever the fingerprints do, but for the three counts
of memory, which compare only where the target and the compiler are the same too, and for the
threads of `ferr-fmt`, which are the machine's.

A change that is made for speed also shows the comparison's table in its description, before and
after.

**Why a document and not committed result files:** the roadmap asks for numbers a person can read,
and a result file is read by `compare`, which refuses a file from another machine or another
compiler. So an old result file would be kept and never used.

### How two commits are compared

1. **Both are built on one machine, at one sitting, with one compiler.** The recipe puts the files
   of the earlier commit in a folder that Git ignores, without touching the working tree, and builds
   each commit with that commit's own benchmark program.
2. **The two programs are run in turn,** five times each: the earlier, the later, the earlier again,
   and so on. Each run is a new process and writes a result file.
3. **`compare` reads the ten files.** For each benchmark it prints, for each build, the middle one
   of the five medians with the lowest and the highest, then the ratio of the two middles, then the
   counts where they differ.
4. **It says "slower" or "faster" only when the two sets of five do not overlap:** every run of one
   build beyond every run of the other. Otherwise it says "no difference seen".
5. **It refuses what cannot be compared,** and says why: files whose machine, compiler or target
   differ, and a benchmark whose fingerprints differ. That benchmark gets a line that says so, and
   the others are compared. Where none is left, it fails. A benchmark that only one build has is
   listed as new or gone. With fewer than five runs on a side it prints the numbers and no verdict.
6. **Its exit code says only whether it could compare.** It is 0 whatever the numbers are.

**Why in turn:** a machine drifts as it warms up or as something else wakes. Running all of one
build and then all of the other puts that drift into the difference. Taking turns spreads it over
both.

**Why new processes:** a number can differ between two runs of one program by more than it differs
inside one run. So the noise that matters is the noise between processes.

**Why five, and why "do not overlap":** if two builds were equally fast, each way of splitting ten
runs into two fives would be as likely as any other. There are 252 ways, and two of them put every
run of one build beyond every run of the other. So the rule is wrong less than one time in a hundred
when there is no difference, and it needs no model of the noise. With three runs a side it would be
wrong one time in ten. That rate is for one benchmark. A comparison prints dozens of benchmarks, so
one wrong verdict among them is common, and the rule that a difference is acted on only when it is
seen twice, below, is what guards against it.

**Why each commit's own program:** the earlier commit may not build with the later one's benchmarks.
The version on a result file's first line lets a later `compare` read an earlier file, or refuse it.

### No result gates a change

There is no threshold: not in the program, not in a recipe, not in CI. `compare` never fails on a
number. The CI job fails only when the benchmarks cannot be built, run or compared.

A slower number is information for the author and the reviewer. It may be the right price: the
priorities are ordered, and a change that makes Ferrocup correct and slower is a good change.

**Why:** the product document and the architecture document set no threshold. A gate on a noisy
number fails changes at random, and people learn to run it again until it passes, which teaches them
to distrust every check. A count could gate without noise. It is not used as a gate either: the
count that matters, the parser's looks at a token, is already held by the default tests and the fuzz
target that the design document for the parser gives.

### A benchmark is asked for

It is asked for:

- when a milestone adds a stage's benchmark, and when a milestone closes;
- by a change made for speed, which shows the comparison or does not claim the speed;
- by the author or the reviewer of a change to code that runs for every byte or every token;
- by a design question that is left "to the benchmark".

It is not part of the one command that runs every default check, and it does not run on every pull
request.

**What the default checks do cover is the program itself.** The package is in the workspace for
stable Rust under `tools/`, so the one command builds it and runs its tests, and no benchmark. One
more test runs each benchmark's iteration once, on one unit of a shape, with no clock, but for the
two that start `ferr` as a process, and checks what comes back. It measures nothing, and it reads no
fetched file. It starts benchmarks, so it is asked for too, with `just bench-once`. It stays out of
the default checks, and the CI job runs it first, before it measures.

**The CI job** is the job of its own that a check which is asked for has. It is
`.github/workflows/bench.yml`. It is started by hand, with a commit to compare against. A second
commit and the build that starts each turn may be named too, as for the recipe. It runs on Linux,
fetches the corpus, runs the comparison of the two commits in one job on one runner, and prints the
table. Then it prints the result of each run, because what is written down of a run is more than the
comparison shows. It never fails on a number. The recipes, the corpus and the check that runs first
are those of the branch it is started on.

Numbers from that job are recorded as numbers from a person's machine are, with the job named as
their source. Its noise is not assumed. It is measured as on any machine, by comparing a commit with
itself there, and is written beside the numbers.

### What makes a number worth acting on

1. **One machine, one sitting.** A time is never compared with a time from another machine, another
   compiler or another day.
2. **The released build.** Never a build with debug assertions.
3. **A quiet machine.** Nothing else heavy runs. A laptop is on mains power. The record cannot check
   this, so the spread that the noise check below shows is what tells.
4. **Warm before the clock.** Each benchmark runs for half a second before its first sample.
5. **Many samples, and the middle one.** A sample is enough iterations to last 10 milliseconds, and
   there are 30. The median is used and not the mean, because one sample that was interrupted drags
   a mean and leaves a median where it was. The lowest and the quartiles are kept beside it.
6. **Several processes, in turn,** as the comparison does.
7. **The noise is measured, not assumed.** Before a difference is believed, the earlier build is
   compared with itself, five runs against five more. That must say "no difference seen". It says so
   about 99 times in 100 however noisy the machine is, so the verdict shows little. The spread it
   shows is what is read: it is the noise of that machine at that sitting, and it is written beside
   the numbers.
8. **The counts are read first.** Where the counts are equal and the time moved, the same work is
   done in another way. Where the counts moved, the work changed, and that is certain. Only the
   counts of memory in a benchmark of the language server can move by themselves.
9. **A difference is acted on when it is seen twice:** once in each order, the earlier build first
   and the later build first. Its size is the ratio, read with the two ranges.
10. **The work was done.** Each benchmark checks one iteration's result before the clock starts:
    that the tokens cover the text, that the tree gives the text back, that the errors are the ones
    expected, that a server's answer is a result and holds the edits expected.

The numbers in this list were first values, and [the first numbers](../benchmarks.md) kept them. The
slowest of ten runs was mostly 2 to 6 parts in a hundred above the fastest, on a laptop with a
desktop's usual programs open. So a difference of 1 or 2 parts in a hundred can go unseen there, and
one that is seen once can be wrong.

What is never acted on: one run, a number from another machine, a difference inside the noise, and a
shape's number read as Ferrocup's speed on real code.

### What the benchmarks decide in milestone 2

**The limit on nesting depth and the size of the stack.** The design document for the parser gives
the rules that set them, and the measurement of the stack itself: how deep the deepest tree of the
corpus is, and how much stack a tree at the limit uses. That measurement counts bytes of stack, not
time, and it stays the parser's. The benchmarks give the other half of "what they cost":

- **The time of depth.** `parse/nested` against `parse/members`, in bytes for each second, shows
  whether code at the limit is read as fast as flat code.
- **The time of the thread.** One more benchmark, `thread`, starts a thread with `STACK_SIZE` bytes
  of stack, parses an empty file on it and joins it. Against the same parse on a thread that is
  already running, it shows what a thread for each file would cost, which the designs of the engine
  and the language server need to know. On one machine, with Rust 1.88.0 on macOS on ARM64, starting
  and joining a thread took about 40 microseconds with the default stack, with 64 MiB and with 1 GiB
  alike. Linux and Windows are to be measured.
- **The memory of the stack is not measured here.** How much of a large stack a system gives real
  memory to cannot be read with the standard library alone. The system's own count of a process's
  memory shows it. A release build that parses deep code on one thread took as much with 64 MiB of
  stack as with 2 MiB and with 1 GiB, to within 20 KB: 4.6 MB at most on macOS, and 8.8 MB on Linux,
  both on ARM64. So only the part of a stack that is used takes memory there. Windows is not
  measured.

**Whether the count of looks is kept in every build.** The maintainer decided that it is kept,
unless `parse` on the corpus is seen to be slower with it, twice, by more than one part in a
hundred. It was measured as two commits are compared: the parser as it was, against a copy with the
counter's additions taken out, which was not merged. `parse` on the corpus was slower with the count
by about 5 parts in a hundred, in both orders. So the count goes behind a feature.

**Whether a crate that searches bytes quickly is worth a dependency.** It is not. With `memchr`, the
lexer was faster by a quarter on long comments and by 3 parts in a hundred on the corpus, which is
about 1 in a hundred of parsing. The index of lines took a third of its time with it, and less than
that with a loop over eight bytes at a time that needs no crate.

A question that waits for a later benchmark, such as whether the tree stores the node that holds
each token, is answered the same way when that benchmark exists.

### What the benchmarks decide in milestone 5

**Whether finding the settings again for each piece of work is fast enough.** The design document
for the language server keeps nothing read from disk between two pieces of work, and leaves the cost
to a measurement. `lsp-format/unit` against `lsp-ping` shows what one small request costs beyond
taking a message and answering it. `lsp-format/unit-deep` against `lsp-format/unit` shows what
sixteen more folders add. Those numbers are written down, and the maintainer decides from them
whether anything is kept.

**What typing costs.** `lsp-change/members` at the two sizes shows whether a change to a document
costs more as the document grows. A time that grows with the size is a sign that each keystroke
builds something for the whole text.

**The number of workers is not decided by these benchmarks,** because they keep one piece of work in
progress. One more benchmark is added only if that number is to be set by a measurement.

## How it is checked

The benchmarks carry none of the numbered properties of
[the architecture document](../architecture.md#how-correctness-is-shown). What is checked is the
program that measures, because a mistake in it gives a number that looks right.

| Check                                                                                                                                                                                                | Against                                      | Kind                                                                        |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------- | --------------------------------------------------------------------------- |
| The median and the quartiles                                                                                                                                                                         | Lists whose answers are worked out by hand   | Default test                                                                |
| A result file that is written and read back                                                                                                                                                          | The values written                           | Default test                                                                |
| A result file with a version the program does not know is refused                                                                                                                                    | An expected error                            | Default test                                                                |
| `compare` on two sets of equal numbers says "no difference seen". On sets that do not overlap it says which is slower. On four runs a side it gives no verdict                                       | Result files written for the test            | Default test                                                                |
| `compare` refuses files whose machine, compiler, target or fingerprint differ                                                                                                                        | Result files written for the test            | Default test                                                                |
| Each shape built twice gives the same bytes, and its fingerprint is the one the test holds                                                                                                           | A fingerprint kept in the test               | Default test                                                                |
| Each shape but `broken` has no syntax error, and `broken` has some                                                                                                                                   | The parser                                   | Default test                                                                |
| Each shape but `broken` is formatted, one unit of it, with the default options and with every switch off, and the result has no syntax error and is changed by no second run. It starts no benchmark | The parser and the formatter                 | Default test                                                                |
| The `escapes` shape holds the number of Unicode escapes its rule says                                                                                                                                | A count                                      | Default test                                                                |
| Each benchmark's iteration, run once on a small shape with no clock: the tokens cover the text, and the tree gives it back                                                                           | The shape's text                             | Asked for                                                                   |
| Each of the language server's benchmarks, run once on `unit` with no clock: every answer is a result, the edits are as many as the engine gives, and the server stops after a shutdown               | The engine                                   | Asked for, with the row above. Proposed; not yet approved by the maintainer |
| A language server benchmark stops when an answer is an error, or when the server sends `window/showMessage`                                                                                          | Answers written for the test                 | Default test                                                                |
| The folder that the language server's benchmarks make is gone after a run, and after a run that stopped early                                                                                        | The temporary folder                         | Default test                                                                |
| The release profile of the workspace under `tools/` equals the main workspace's                                                                                                                      | The two manifests                            | Default test                                                                |
| One short exchange with a server through the streams in memory: it has the edits that the engine gives, and the server stops after a shutdown. It starts no benchmark                                | The engine                                   | Default test                                                                |
| What the harness does around a process is outside the clock, each process is one sample, and one that fails ends the benchmark                                                                       | A clock written for the test, and no process | Default test                                                                |
| The copy that `ferr-fmt` makes is written anew and is gone at the end. Its `ferrocup.toml` has no problem, a file that `ferr` reports is to stay as it is, and a wrong text or exit code is an error | Files written for the test, and no process   | Default test                                                                |
| `run` refuses to start in a build with debug assertions                                                                                                                                              | An expected error                            | Default test                                                                |
| The benchmarks themselves, on the shapes and the corpus                                                                                                                                              | Earlier numbers, read by a person            | Asked for                                                                   |
| The noise check: a build compared with itself                                                                                                                                                        | "No difference seen"                         | Asked for                                                                   |
| The CI job                                                                                                                                                                                           | That the benchmarks build and run            | Asked for                                                                   |

## What was consulted

- [The product document](../product.md), [the architecture document](../architecture.md),
  [the roadmap](../roadmap.md) and [the provenance rules](../agents/provenance.md).
- The design documents for the lexer, the parser, the syntax tree, `ferrocup_text`, the formatter,
  the language server and the comparison with javac, for what each expects of the benchmarks and of
  the corpus.
- Rust 1.88.0 as installed, on one machine, macOS on ARM64. It is older than the toolchain the
  workspace pins, so each of these is run again with the pinned toolchain in the change that adds
  the benchmarks. Three small programs were written for this document and run:
  - An implementation of the standard library's `GlobalAlloc` trait with no `unsafe`. The compiler
    refused it, with error E0200.
  - A loop around `std::time::Instant` and `std::hint::black_box`, with half a second to warm up and
    30 samples, on a scan of 4 MiB of text that allocates nothing. Ten processes gave medians from
    3.639 to 3.651 milliseconds.
  - Starting and joining a thread 200 times with the default stack, with 64 MiB and with 1 GiB. The
    medians were 45, 52 and 37 microseconds.
- The published documentation and crates.io metadata of `peak_alloc` 0.3.0, `stats_alloc` 0.1.10,
  `dhat` 0.3.3, `cap` 0.1.2 and `memory-stats` 1.2.0, and the standard library's pages for a child
  process, for how memory can be measured. No source was read and nothing was built.
- The count of ways to choose five of ten, which is 252.
- The published documentation of Criterion 0.8.2, Divan 0.1.21 and Tango 0.9.0: each crate's pages
  on docs.rs, the list of its dependencies on crates.io, Criterion's user guide, and the README of
  Divan and of Tango. No crate was built or run, and no source was read.
- No tool that counts instructions was run or read about for this document.
- No language server was run for this document. What the server does is taken from its design
  document.

## Open questions

None.
