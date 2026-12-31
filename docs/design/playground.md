# Design: the playground

This document covers the playground: a page on Ferrocup's own site where a person types Java and
sees what Ferrocup makes of it. It covers the page, and the crate that lets a browser run the
formatter, `ferrocup_wasm`. Where it disagrees with [the product document](../product.md) or
[the architecture document](../architecture.md), they are right and this one changes.

## What it is for

A person can see what the formatter does to their code before they install anything. They can also
try an option of `ferrocup.toml` and see its effect, and give someone a link that shows a problem,
for an issue.

The formatter runs in the browser, compiled to WebAssembly. It is the code that `ferr` runs, so what
the page shows is what `ferr fmt` would write. The page holds no knowledge of Java and none of
formatting.

It is not a way to format a project, and it is not a library.

## Already decided

| Decision                                                                                                      | Recorded in                              |
| ------------------------------------------------------------------------------------------------------------- | ---------------------------------------- |
| The playground is for Ferrocup's own site                                                                     | Decided by the maintainer; recorded here |
| The site is tested with Playwright                                                                            | Decided by the maintainer; recorded here |
| No npm package is published, and the interface between the page and the crate is not a stable one             | Decided by the maintainer; recorded here |
| `ferrocup_engine` decides every file's result, for each caller                                                | The architecture document                |
| Every crate but `ferrocup_workspace` takes text and returns values                                            | The architecture document                |
| The playground is built now, so that no change to Ferrocup makes it harder later. The site is published later | Decided by the maintainer; recorded here |
| A `ferrocup.toml` that names another version than the running one is an error                                 | The product document                     |
| Nesting deeper than 1,000 nodes of the tree is an error                                                       | The architecture document                |
| Library crates never panic, print or exit                                                                     | The architecture document                |

## Decisions

### The formatter runs in the browser, and not on a server

The code a person pastes may not be theirs to share. Run in the browser, it never leaves their
machine, and the site stays a set of files with nothing to operate.

- **The page sends nothing that a person types,** and keeps none of it. It loads only its own files,
  from its own site. A content security policy in the page itself enforces that, so it needs nothing
  of the host. A Worker does not inherit it, and the Worker's own code asks for nothing. It allows
  an image that is held in an address, because the page names an empty icon that way, so that a
  browser asks the site for none.
- **The browser's check of spelling is off in the fields,** because some browsers send the text away
  for it.
- **Code leaves the page only in a link that a person makes,** as described
  [below](#a-link-can-hold-the-code-and-the-configuration).

### `ferrocup_wasm` is a thin crate over the engine

It depends on `ferrocup_engine` and on the crates above it that it needs for its values:
`ferrocup_config`, `ferrocup_diagnostics`, `ferrocup_java_version` and `ferrocup_text`. It does not
use `ferrocup_workspace`, `ferrocup_lsp` or `ferrocup_cli`, which need files or threads.

It offers three functions. Two only say what the page starts with: the version, and a first
`ferrocup.toml`. The third formats. It is given the text of a Java file and the text of a
`ferrocup.toml`, and returns one of four results:

| Result    | What it holds                                                                                       |
| --------- | --------------------------------------------------------------------------------------------------- |
| Formatted | The whole new text, made by applying the engine's edits                                             |
| Reported  | The diagnostics, in the text form that `ferr fmt` prints, with no color                             |
| Left out  | Nothing: the `ferrocup.toml` leaves the file out                                                    |
| Failed    | The words for a mistake in Ferrocup, which the page shows as a bug and not as a problem of the code |

- **It decides nothing.** It gives the engine the facts of a path, `Playground.java`, beside a
  `ferrocup.toml` with that text, and passes on the answer. So `include` and `exclude` apply as they
  do anywhere, and a mistake in the configuration is reported in the same words.
- **An override applies only when it matches `Playground.java`.** One for other paths does nothing
  on the page, which has no field for a path.
- **Whole texts cross the border, and no positions.** A position in Ferrocup is a byte of UTF-8, and
  one in JavaScript is a unit of UTF-16. With the text form of the diagnostics, which has the line
  of source and the marks under it, the page never has to turn one into the other.
- **It is built for `wasm32-unknown-unknown`,** which gives a program no files, no clock and no
  network.

### The configuration is the text of a `ferrocup.toml`

The page has a second field, which holds a `ferrocup.toml`. It starts with the two required keys:
the newest Java version, and the version of Ferrocup that the page runs.

**Why text, and not a form:** what a person tries is what they then put into their project. A form
would be a second list of the options, to be kept equal to the first.

### The page runs one version of Ferrocup

The version is the one the page was built with. The page shows it, and downloads no other.

- **`ferrocup-version` must name that version,** as it must for a `ferr`. The page starts with the
  right line. A person who pastes a `ferrocup.toml` that names another version gets the error that
  `ferr` gives, and a button that puts the page's version into that line. The page finds the line
  with the expression that other readers of it use, which
  [the design document for the configuration](config.md) gives.
- **The key stays in the text,** though it can have only one value here. Without it, the text would
  not be a `ferrocup.toml` that a project can use.

**Why not fetch the version that the text names:** each version would need its module kept and
offered, and the page would have to work with the border of every one of them. That would make the
border a stable interface, which it is decided not to be. Old versions can be offered in another
way, as whole pages, each with its own module. That is an open question below.

### A link can hold the code and the configuration

A button makes a link that opens the page with the same Java text and the same `ferrocup.toml`. It
is for a small reproduction in an issue.

- **Both texts are in the link itself,** in its fragment, which is the part after `#`. A browser
  does not send that part to a server, so the site stores nothing and never sees the code.
- **A link is made only when a person asks for one.** The address of the page does not follow what
  they type. Beside the button the page says that the link holds their code, because whoever has the
  link can read it.
- **The fragment is a format number, a full stop, and the data.** The first format is `1`. Its data
  is a JSON object with the Java text and the text of the `ferrocup.toml`, compressed as raw DEFLATE
  by the browser itself, in the form of Base64 that is meant for addresses. So no library is needed.
- **The version that made the link is in it,** as the `ferrocup-version` line. When the page runs
  another version, it changes that line to its own and says so, with both versions: a reader must
  know that the result may not be the one that was reported. Any other fault of the configuration is
  left as it was, because it may be what the link shows.
- **The result is not in the link.** The page makes it again. An issue says what was expected.
- **A link that is too long is not made.** The most is 32,000 characters, a value that is not final,
  and the page then says to put the code into the issue as text. For scale, 10,000 characters of
  Java in this repository gave about 4,000 in a link, and a file of 18,000 gave 6,400.
- **What a link holds is not trusted.** Both texts are put on the page as text, and never as HTML.
  Expanding the data stops at 1 MiB. Data that can't be read gives a message, and leaves the page as
  it starts. Formatting has the time limit of every other run.

**The format is a promise.** Once the site is published, links stand in issues for years, so every
later page reads each format that was ever published. A change to what a link holds is a new number.
This holds for links alone: the interface between the page and the crate can still change at any
time.

**Why not a service that stores the code and gives a short link:** it would hold other people's
code, and would have to be run, paid for and guarded.

### The formatter runs in a Worker

The page stays usable while the formatter runs, and a run can be ended. The page formats as a person
types, after a short pause. One run is made at a time: a text that arrives during one waits, and
only the newest waits. A run that takes longer than ten seconds is ended, and the page says so. Ten
seconds is a value that is not final.

### Code nested too deeply for the browser's stack is reported

Natively, code that recurses over nested Java runs on a stack of 64 MiB. In a browser it uses two
stacks, and the first is not Ferrocup's to size:

- **The browser's own call stack.** Its size is the browser's choice, and a page can't ask for more.
- **A stack in the module's memory,** whose size is set when the module is linked. Rust's default is
  1 MiB.

So code within the nesting limit can overflow the browser's stack. This was measured on the module
that the page ships, in a Worker started for each text, on macOS on ARM64. Eight constructs were
nested in steps of 20 levels, up to the limit. The table has the deepest that worked:

| Construct                   | Limit | Chromium 161 | Firefox 162 | Playwright's WebKit 27.2 |
| --------------------------- | ----: | -----------: | ----------: | -----------------------: |
| Parentheses                 |   992 |          800 |   the limit |                      220 |
| Lambdas                     |   993 |          800 |   the limit |                       80 |
| Lambdas with blocks         |   331 |    the limit |   the limit |                       40 |
| Calls inside calls          |   496 |          420 |   the limit |                       40 |
| Blocks                      |   991 |    the limit |   the limit |                      120 |
| Classes inside classes      |   499 |    the limit |   the limit |                       60 |
| Negations                   |   993 |    the limit |   the limit |                      140 |
| `if` statements with blocks |   330 |    the limit |   the limit |                       40 |

A level of some constructs is several nodes of the tree. WebKit has the least room, and the least of
all for the first text that a Worker formats. Its numbers are still above what ordinary code
reaches, but not by much. A test holds each browser to 30 levels of every construct.

With a stack of 512 KiB in the module's memory, three of the eight overflowed that one. With the
default of 1 MiB, none did.

The deepest tree of the corpus has 31 levels, so this concerns made-up code. It must still not break
the page:

- **The browser stops the call with an exception,** which the Worker catches. It says that the code
  is nested too deeply for this browser, and that `ferr` may still format it.
- **The Worker is then ended.** The next text gets a new one, with the same compiled code, so
  nothing is loaded again but the Worker's script. A call that was stopped part way leaves the
  module's memory in an unknown state, and the JavaScript of `wasm-bindgen` holds one module for
  each script.
- **Any other exception is a failure of Ferrocup.** It is shown as a bug, and the Worker is replaced
  in the same way. How a browser names an overflow differs between browsers, so the Worker holds a
  list of the names, each found by running that browser. An exception not on the list is a failure.
- **The stack in the module's memory stays at 1 MiB,** set by name in the build, so that a new
  toolchain can't change it unseen. It must overflow for no input that native `ferr` accepts.

This is the one way in which the page may differ from `ferr`: it can refuse code that `ferr`
formats. It never formats code in another way.

**Why not a lower limit on nesting:** the limit is part of what Ferrocup accepts, so it would change
for everyone, or differ between builds, for code that hardly exists.

**Why not a parser that doesn't recurse:** it would be a large, high-risk change to the parser, for
the same code.

### What the browser does to the text

- **A text field turns every line ending into a line feed.** So neither the page nor a link can show
  what Ferrocup makes of other line endings, and `line-ending` has no effect that a person can see
  there.
- **Half of a surrogate pair is no text in UTF-8.** It becomes U+FFFD on its way to the module. A
  person can hardly type one.

### `wasm-bindgen` makes the border

It is a dependency of `ferrocup_wasm` alone, so nothing of it is in `ferr`. Its license is the MIT
license or the Apache License 2.0. It makes the JavaScript that passes strings in and out.

**Why not by hand:** passing a string means handing over raw memory, which needs `unsafe` code of
Ferrocup's own.

Its command-line tool must have the same version as the crate, so the build pins both, and stops
when they differ. The version is one that the pinned action which installs the tools in CI knows.

The code that it writes passes the workspace's ban on `unsafe` code. For an enum it writes one
comparison that a lint of Clippy refuses, so the one enum has a module of its own, with an exception
for that lint.

### The page is plain files

The page is one HTML file, one style sheet and a little TypeScript, in `playground/`, a package of
its own like the VS Code extension. It has two plain text fields and a place for the result. It uses
no framework and no editor component.

**Why:** a page this small needs neither, and each would be a dependency to approve, to update and
to list in the notices. An editor component, with colors for Java, can be added later without a
change to the crate.

### The page is built with Ferrocup, and published from a release

Until the site is published, the page is built and checked from each commit, on a person's machine
and in CI. That is what shows when a change to Ferrocup breaks it.

The published page is built from the commit of a release. So the code it shows is formatted as the
`ferr` that a person can download would format it, and the `ferrocup-version` it shows can be copied
into a project.

The page is not one of the builds of a release. It is not signed, because a browser checks no such
signature, and nothing downloads it to run it later.

### The page passes on the license notices

The module holds other projects' code, so the page links to a list of their notices. The tool that
makes the lists for `ferr` makes this one too, for `ferrocup_wasm` and its target. The part that is
kept by hand, for what the toolchain builds in, is read again for this target. The JavaScript that
`wasm-bindgen` writes is on the list as well.

### Its size

The module that ships is 1.57 MB as built, 582 KB with gzip and 447 KB with Brotli. A build
optimized for speed was about 1.7 times as large as built, and 1.4 times with either compression,
when both were measured on a throwaway wrapper.

The module is optimized for size, because it is loaded once and formats one short file at a time. No
limit on the size is set.

## How it is checked

| Check                                                                                                                                                                                                                                                                                                                                          | Against                                       | Kind                                                              |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------- | ----------------------------------------------------------------- |
| The functions of `ferrocup_wasm`, compiled for the machine's own system: each of the four results                                                                                                                                                                                                                                              | Expected results                              | Default test                                                      |
| `ferrocup_wasm` compiles for `wasm32-unknown-unknown`, with every warning an error                                                                                                                                                                                                                                                             |                                               | Default test                                                      |
| The built module, run in Node on the Java files in the repository                                                                                                                                                                                                                                                                              | What `ferr fmt` gives for each, byte for byte | Default test                                                      |
| The built module on each construct nested to the limit, in Node with a call stack large enough: no overflow of the stack in its own memory                                                                                                                                                                                                     | What `ferr fmt` gives                         | Default test                                                      |
| The module, in Node with a small call stack: an overflow is told from a failure of Ferrocup                                                                                                                                                                                                                                                    | Expected results                              | Default test                                                      |
| What starts and ends Workers, with a stand-in for the Worker: only the newest text waits, a run has its time limit, and a Worker whose module broke is not used again                                                                                                                                                                          | Expected results                              | Default test                                                      |
| A link gives back the texts it was made from, for any text; a link of each published format is still read; broken and too large data is refused                                                                                                                                                                                                | The texts, and recorded links                 | Default test                                                      |
| The `ferrocup-version` line of a text is changed, and nothing else                                                                                                                                                                                                                                                                             | Expected results                              | Default test                                                      |
| The page in Playwright's Chromium, Firefox and WebKit: a text is formatted, a mistake is reported, a link opens the same texts, a link of another version says so, a link that would be too long is not made, code nested to the limit does not break the page and the next text is formatted, and the page asks for nothing but its own files | What `ferr fmt` gives, and expected results   | Asked for, and run in CI for each pull request that can change it |
| The page in Safari                                                                                                                                                                                                                                                                                                                             | What `ferr fmt` gives                         | By hand, before the site is first published                       |

**The page is tested with Playwright,** in Chromium, Firefox and WebKit. It is a dependency for
development alone, so nothing of it reaches the page. Its version is pinned with the other npm
packages. It is a recipe of its own and no default check, because it needs browsers that Playwright
downloads, and a default check needs no network. CI runs it on Linux and Windows for each push to
`main`, and for each pull request that touches the crates, the page or what builds them, so a change
that breaks the page is still seen before it lands. On macOS it runs every night when `main` has
changed.

Playwright's WebKit is not Safari, though the two share an engine. Its call stack may have another
size, so Safari itself is tried by hand.

The comparison is the page's part of property 6 of
[the architecture document](../architecture.md#how-correctness-is-shown). Each run takes every Java
file in the repository. The one that is not UTF-8 is left out by name, because JavaScript has no
string for it.

## What was consulted

- Ferrocup's product document, architecture document and roadmap, and the design documents for the
  engine, the parser, the license notices and the VS Code extension.
- The module built with Rust 1.101.0 and `wasm-bindgen` 0.2.130, and run in Node 26.12.1 and in the
  browsers of Playwright 1.66.1: Chromium 161, Firefox 162.0.1 and WebKit 27.2, all on macOS on
  ARM64. Before that, a throwaway wrapper around the engine, in Chromium 156 and in the
  JavaScriptCore of macOS 27.2. Safari itself and phones were not run, and Linux and Windows only
  run in CI.
- How each of the three browsers names an overflow of its stack, from running them.
- How a text field treats line endings, what a browser sends of an address, and that some browsers
  send text away to check its spelling, from memory.

## Open questions

Each is decided before the site is published.

| Question                                                                                                                               | Recommendation                                                                                                                                      |
| -------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| Where is the site, and who publishes the page?                                                                                         | None for the address. The maintainer publishes it, or a workflow that the maintainer starts                                                         |
| Does the site keep the page of each released version, so that a link can be opened with the version that made it?                      | Yes, each under an address that holds its version. A page is a few files that never change. The newest page then links to the one that a link names |
| Is the room that Safari leaves for nested code enough?                                                                                 | Try Safari itself first. If it is as small as that of Playwright's WebKit, measure what makes the frames of the parser and the formatter large      |
| Which check looks for security advisories against what the page ships? The one before a release covers `ferr` and the extension alone. | Add `ferrocup_wasm` to that check, so that both are published from a commit that passed it                                                          |
