# Design: the VS Code extension

This document covers the VS Code extension: the package that starts `ferr lsp` for a person who
works in VS Code, so that Java files are formatted there. It is not a crate. Milestone 5, Editor, of
[the roadmap](../roadmap.md#5-editor) builds it, and milestone 6, First release, publishes it and
adds the check of a download. Where it disagrees with [the product document](../product.md) or
[the architecture document](../architecture.md), they are right and this one changes.

## What it is for

The extension is the smallest thing that lets VS Code use Ferrocup. It finds one `ferr` binary,
starts `ferr lsp`, and connects it to the editor. VS Code's own Format Document, Format Selection
and format on save then go to Ferrocup, and the problems of `ferrocup.toml` show as a person types.

It holds no knowledge of Java. Of `ferrocup.toml` it knows one line, the one that names the version
of Ferrocup, and of formatting one thing, the line ending of a document. Everything else about a
file comes from the server, so the extension is no second source of a result. What VS Code itself
does to a file's text and to an edit is listed below.

It does decide one thing that matters: which program runs on a person's machine. That is where a
mistake here is costly. So the program is a release whose signature it checked, or one at a path
that the person typed.

## Already decided

| Decision                                                                                                                                                                                                                                                                                                                                                            | Recorded in                                                                                                                   |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| VS Code is the first editor                                                                                                                                                                                                                                                                                                                                         | The roadmap                                                                                                                   |
| Milestone 5 is done when the server's edits for a text give the bytes of `ferr fmt` for the same text, and formatting a file in VS Code saves those bytes when the file is UTF-8 with no byte-order mark and the configured line ending is LF or CRLF. That is the editor half of property 6                                                                        | The roadmap                                                                                                                   |
| The extension is published to GitHub releases, the VS Code Marketplace and the Open VSX Registry, in milestone 6                                                                                                                                                                                                                                                    | The product document, and the roadmap                                                                                         |
| The extension's identifier is `ferrocup.ferrocup`: the publisher `ferrocup` and the name `ferrocup`, the same in the VS Code Marketplace and in the Open VSX Registry. Its display name is `Ferrocup`                                                                                                                                                               | Decided by the maintainer; recorded here                                                                                      |
| The extension has a setting for the path of `ferr`, for special cases. When it is set, nothing is downloaded and no signature is checked. Without it, the extension runs the build of the version the project names, from the cache that every client tool of Ferrocup shares, and downloads it when it is not there                                                | The product document                                                                                                          |
| Anything that downloads a build for a user must check it. The download and its check are built in milestone 6                                                                                                                                                                                                                                                       | The product document, and the roadmap                                                                                         |
| `ferr` never uses the network                                                                                                                                                                                                                                                                                                                                       | The product document                                                                                                          |
| Code completion and navigation in the editor are not goals                                                                                                                                                                                                                                                                                                          | The product document                                                                                                          |
| `oxfmt` formats the files that are not Rust. It is pinned in a `package.json` file and installed with `pnpm`                                                                                                                                                                                                                                                        | The roadmap                                                                                                                   |
| An outside tool is pinned to a version, fetched when a check needs it, and never committed. Default tests need no network and no fetched files                                                                                                                                                                                                                      | The architecture document                                                                                                     |
| Dependencies are few, and each is approved by the maintainer                                                                                                                                                                                                                                                                                                        | The architecture document                                                                                                     |
| The extension is written in TypeScript, with the language client library that VS Code's makers publish                                                                                                                                                                                                                                                              | Decided by the maintainer; recorded here, and named in [the roadmap](../roadmap.md#5-editor)                                  |
| Its dependencies are installed with `pnpm`                                                                                                                                                                                                                                                                                                                          | Decided by the maintainer; recorded here                                                                                      |
| In milestone 5 the extension finds `ferr` by a setting that names a path, and by nothing else. The search path is never searched, so that a program that happens to be called `ferr` is never run                                                                                                                                                                   | Decided by the maintainer; recorded here                                                                                      |
| The extension is tested in a real VS Code with a locally built `ferr`, which the setting for the path names. With that setting nothing is downloaded and no signature is checked. The test runs on a developer's machine and in CI                                                                                                                                  | Decided by the maintainer; recorded here                                                                                      |
| The package's development tools are the TypeScript compiler, the type packages for VS Code's interface and for the runtime, and Rolldown as the bundler. `@vscode/test-electron` runs the test in a real VS Code, and `@vscode/vsce` makes the package file                                                                                                         | Decided by the maintainer; recorded here, and named in [the roadmap](../roadmap.md#5-editor)                                  |
| The extension supports the newest stable VS Code at the time it is released, and newer. The manifest states that version, and the test in a real VS Code is pinned to the same one                                                                                                                                                                                  | Decided by the maintainer; recorded here                                                                                      |
| The server's edits carry the configured line ending, and an editor's extension may keep it or change it                                                                                                                                                                                                                                                             | Decided by the maintainer; recorded in the design document for the language server                                            |
| The server formats the text the editor hands it, and what the editor did to the file first is not checked. The extension makes no check of a document's encoding                                                                                                                                                                                                    | Decided by the maintainer; recorded in the design document for the language server for the server, and here for the extension |
| When it formats, the extension sets the document's line ending to the configured one, where VS Code has it: LF and CRLF                                                                                                                                                                                                                                             | Decided by the maintainer; recorded here                                                                                      |
| `ferr lsp` says which version of its own protocol it speaks, in the opening exchange. The extension holds the protocol versions it works with, and no list of versions of `ferr`. A server that reports another is stopped, and the person is told. A binary is not asked for its version before it is started                                                      | [The product document](../product.md#how-a-download-is-checked), and decided by the maintainer; recorded here                 |
| The package has a short README of its own, which the registries show as the extension's page. It says what the extension is, how to start with it and what its settings are, and links to the user guide                                                                                                                                                            | Decided by the maintainer; recorded in the design document for the user guide                                                 |
| The extension does not show the state of the file in front in milestone 5. That waits for the message that milestone 7 decides                                                                                                                                                                                                                                      | Decided by the maintainer; recorded in the design document for the language server                                            |
| Formatting a selection does not set the line ending of the whole document. Only formatting the whole document does                                                                                                                                                                                                                                                  | Decided by the maintainer; recorded here                                                                                      |
| After five stops within three minutes the extension stops starting the server again, unless the client library has such a rule of its own, whose numbers are then used                                                                                                                                                                                              | Decided by the maintainer; recorded here                                                                                      |
| The extension runs the `ferr` of the version that the project's `ferrocup.toml` names, and downloads it when no installed copy is there. When the server of that build speaks a protocol version the extension does not work with, a notification says so and says the two ways out: another version of the extension, or another `ferrocup-version` in the project | Decided by the maintainer; recorded here                                                                                      |
| The extension reads the version from the `ferrocup.toml` closest to each document, and runs one server for each version that the open documents need. Each server is sent only the documents whose `ferrocup.toml` names its version                                                                                                                                | Decided by the maintainer; recorded here                                                                                      |
| The extension reads `ferrocup-version` with a regular expression, and not with a TOML parser                                                                                                                                                                                                                                                                        | Decided by the maintainer; recorded in the design document for configuration                                                  |
| Where a project's version cannot be read, the extension's own message is all a person sees. With the setting for the path set, every document goes to the one server                                                                                                                                                                                                | Decided by the maintainer; recorded here                                                                                      |
| When the saved `ferrocup.toml` names another version, its open documents move to a server of that version. A server with no document left is stopped                                                                                                                                                                                                                | Decided by the maintainer; recorded here                                                                                      |
| With several servers in one window, each formats only its own documents                                                                                                                                                                                                                                                                                             | Decided by the maintainer; recorded here                                                                                      |
| A document that no `ferrocup.toml` applies to, or whose `ferrocup.toml` has no version the extension can read, is an error. It gets no server, and the extension falls back to no version                                                                                                                                                                           | Decided by the maintainer; recorded here                                                                                      |

## Decisions

One throwaway extension was run for this document, and "What VS Code does with a document's text"
has what it showed. The test in a real VS Code confirms the other points of milestone 5 that rest on
what VS Code or its client library does. A point of a later milestone that is still to be confirmed
says so.

### What the extension does, and what it never does

It does these things: reads its settings, reads the version a project names and gets the `ferr` of
that version, starts a server for each version, checks the version of the protocol the server
speaks, sets the line endings of the edits it hands on and of the document, restarts a server when
asked or when it stops, shows where its words went, and stops each server when the window closes.

It never does these:

- **It never searches the search path,** and never looks for `ferr` in a folder of the project.
- **It never uses the network** but to download a `ferr`, as the design document for the check of a
  download describes.
- **It never reads more of `ferrocup.toml` than the line that names the version,** and has no
  setting about formatting. Every such setting comes from `ferrocup.toml`, through the server.
- **It never formats anything itself.** It changes one thing in the edits the server sends, their
  line endings, as "Starting the server" says.
- **It never turns format on save on,** and never makes itself the formatter for Java. Both are the
  person's choice, in VS Code's own settings.

**Why:** each thing the extension knew about a file would be a second place where the editor could
differ from the command line. A person who sets `editor.defaultFormatter` for Java to this extension
and turns on `editor.formatOnSave` has asked for it; the extension does not ask for them.

### Where the package lives, and how it is built

- **The package is `editors/vscode/`,** a member of the repository's `pnpm` workspace. The folder is
  named for the editor, so a later editor gets a folder beside it.
- **Its source is TypeScript** in `src/`. The rules that need no editor are in modules that do not
  import the `vscode` module: reading the setting, deciding what to say about a path, deciding when
  to stop restarting, deciding from the protocol version a server reports, and working out the line
  endings of an answer's edits. The module that VS Code loads stays thin.
- **One runtime dependency:** the language client library. Anything more needs the maintainer's yes.
- **Its checks join the one command that runs every default check:** the type check, the unit tests
  and the build. `oxfmt` already formats its files.
- **Unit tests run on Node's own test runner,** so they add no dependency. They cover the modules
  that do not import `vscode`. Node 26 runs the TypeScript source as it is, by stripping the types,
  so the compiler writes nothing and refuses syntax that Node could not strip.
- **It is private until milestone 6,** and nothing is published in milestone 5. Its version is a
  copy of the one in the root `Cargo.toml` from the start, held equal by a default test, because one
  release publishes `ferr` and the extension under one version, as the design document for a release
  says.
- **Its license is the same as Ferrocup's:** the MIT license or the Apache License 2.0.

The tools the package needs beyond the client library are dependencies, and each is the maintainer's
choice. The compiler, the type packages and the bundler, which is Rolldown, are chosen. The two that
are not are listed under "Open questions".

### What the manifest declares

- **It is activated** when a Java file is opened, and when the workspace holds a `ferrocup.toml`, so
  that a `ferrocup.toml` that is opened shows its problems before any Java file is opened.
- **It runs where the files are.** Its kind is `workspace`, so with a remote window, such as one
  over SSH or in a container, the extension and `ferr` run on the machine that holds the files.
- **It has no web version yet.** A browser has nowhere to run a program, so one has to run the
  formatter another way. "A desktop and a web version" below plans it.
- **It is a formatter,** in the Marketplace's list of categories.
- **The oldest VS Code it supports** is the newest stable release when the extension is released.
  Until then it is 1.150, the newest version that the type package for VS Code's interface
  describes. A default test keeps the two equal. An editor built from VS Code's source that lags
  behind waits for a release it can run.

### A desktop and a web version

The maintainer asked for a plan by which the extension supports VS Code on the desktop and VS Code
in a browser, and decided that the web version ships its WebAssembly module inside the package. The
other parts of this section are proposed; not yet approved by the maintainer. Nothing of it is
built, and until it is, the rest of this document describes the only version there is.

**What a browser changes.** VS Code's own guides say that the web version of an extension runs in a
Worker of the browser. It has VS Code's interface, but not Node's. It can't start a program. Its
code is one file, which loads no other module, though it can start a Worker. The files are in a
workspace whose addresses are not of the scheme `file`, so they have no path on a disk.

- **It stays one extension,** with one name and one package file. The manifest gets a second entry
  point, `browser`, beside `main`. VS Code runs `main` wherever it has Node, which covers the
  desktop and every remote machine, and `browser` only where it does not. So nothing changes for a
  person who has the extension today.
- **The desktop version does not change what it does.** It starts the `ferr` that the project names.
  It never falls back to the formatter in the package: that would be a second formatter on one
  machine.
- **The web version runs the formatter as WebAssembly,** in a Worker of its own, from a module in
  the package. Code nested too deeply for the browser's stack is reported, and the Worker replaced,
  as [the design document for the playground](playground.md) describes.
- **The module is not the language server.** `ferrocup_lsp` runs on threads, and
  `ferrocup_workspace` reads a disk, and the module has neither. The web version registers a
  formatter with VS Code itself, and hands the module what the engine needs to know: the document's
  text, the part asked for, the document's path from the folder of its `ferrocup.toml`, and the
  texts of that file and of each `.gitignore` that applies.
- **The module decides everything that Ferrocup decides,** as the server does: whether a path is
  left out, what the edits are, and what is reported. The extension only finds and reads the files,
  with VS Code's interface.
- **It adds functions to `ferrocup_wasm`.** The playground needs a whole new text. An editor needs
  edits with positions in UTF-16, a range, and the problems of a `ferrocup.toml` with their places.

**How the code is divided.** The source has three folders:

| Folder     | What it holds                                                                                                           | What it may use                  |
| ---------- | ----------------------------------------------------------------------------------------------------------------------- | -------------------------------- |
| `common/`  | What both need: messages, notices, line endings, the version line, which `ferrocup.toml` applies to a document          | Neither Node nor the browser     |
| `desktop/` | The setting for the path, the cache, the download and its check, starting and watching `ferr`, the language client      | Node, and `common/`              |
| `web/`     | The Worker with the module, the formatter that is registered, and reading a project's files through VS Code's interface | What a Worker has, and `common/` |

Each folder has a type check of its own, whose types are only of what it may use, so a wrong import
does not compile. Today `messages.ts`, `failures.ts` and `projects.ts` take types from modules that
use Node, and `version.ts` reads the disk itself. Those are the parts to take apart.

**The module is in the package,** as the maintainer decided. Nothing is downloaded in a browser, so
nothing has to be signed, hosted or checked there. The module is built from the same commit as the
extension, and its functions are no interface that has to stay the same between versions.

**What follows from it:** the web version has one version of Ferrocup, that of the extension, while
a project names one exact version. A project that names another is not formatted in the browser, and
the extension says which version it has and which the project names. VS Code updates extensions by
itself, so a project can stop being formatted there until it names the newer version. The desktop
version is not affected.

**Why not format with the module whatever version is named:** it would break the promise that a
project gets the version it names.

**Why not download the module of each version:** a module would join each release, signed like the
builds, and its functions would become an interface with a version of its own. It would also need
another place to be downloaded from: a file of a release on GitHub is served without the header that
lets a page of another site read it.

**Why not a separate extension for the web:** a person would have to know which one to install, and
the two would share a name, settings and most of their code.

**Why not a build of the whole language server for the browser:** its threads and its reading of a
disk would both need a second form. What the web version needs of it is one question with one
answer.

**What this changes in other documents,** when it is approved: the product document says that the
extension runs the build of the version that a project names, and that no package of the formatter
for other programs is published. The architecture document's property 6 gets the web version, and
the design document for the license notices gets the module in the extension's package.

**How it would be checked:** the module's edits against those of `ferr lsp`, in Node, on every Java
file of the repository; and formatting and saving in VS Code in Chromium, Firefox and WebKit, with
`@vscode/test-web`, which VS Code's makers publish. That package is a new dependency, for
development alone, and needs the maintainer's yes.

### Finding `ferr`

The usual way is the cache that every client tool of Ferrocup shares. The extension runs the build
of the version the project names from there, and downloads and checks it when it is not there, as
the design document for the check of a download describes.

One setting names a binary by its path instead. It is for the cases the usual way does not fit: a
`ferr` that a person built themself, a machine that must not download, a platform with no published
build, and the test in a real VS Code. It is `ferrocup.path`.

- **Its value is an absolute path to the `ferr` binary.** On Windows that includes `.exe`.
- **A workspace cannot set it.** The setting's scope is `machine`, which VS Code describes as a
  setting for user or remote settings only. The extension also reads only the value from the
  person's own settings, and never a value from a workspace or a folder. So a repository cannot
  choose which program runs on the machine of someone who opens it. That VS Code's own rule and the
  extension's reading both hold is checked by the test in a real VS Code. A change to which program
  the extension starts is a high-risk change, as the maintainer decided.
- **A relative path is refused,** and never looked up, because what it names would depend on the
  folder VS Code was started in. On Windows that includes a path that starts with one separator, a
  drive with no separator after it, and two separators with a host and no share, which Node reads as
  a folder of the current drive.
- **The path is used as it is.** No link is resolved, and nothing is copied.
- **When the setting changes,** the server is stopped and started with the new value. A change of
  `ferrocup.download` stops no server.

What the extension says when it cannot start the server at that path:

| The setting                                                                    | What the person sees, once for each value                                                                                  |
| ------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------- |
| Is not an absolute path                                                        | The value, and that it must be absolute, with a button that opens the setting                                              |
| Names nothing, or something that is not a file                                 | The path, and that no file is there, with the same button                                                                  |
| Names a file that cannot be run                                                | The path and the system's reason, with the same button and one for the log                                                 |
| Names a program that does not answer as `ferr lsp` does                        | The path, and that the program did not answer the opening exchange, with both buttons and Restart Server                   |
| Names a `ferr` that speaks a protocol version the extension does not work with | The path, the version of `ferr`, the protocol version it reported and the ones the extension works with, with both buttons |

Whether a file can be run is asked of the system before it is started. On Windows that says nothing,
so there only starting it shows it. For the other cases the table does not name:

- An empty value counts as not set, and a value that is not text is shown as one that is not an
  absolute path.
- A file that the system does not let the extension look at is one that cannot be run, with the
  reason, and not one that is missing.
- "Once for each value" is once for each value and problem, so a file that was missing and is now
  there but cannot be run is shown again. The log has the result each time the setting is read.
- On Windows a path that starts with `\\?\` is taken when a drive or a share follows. Every other
  path of that form is refused, and so is a path to a device, which starts with `\\.\`.

**A development container is the exception to confirm.** Its description can come from the
repository and is thought to set VS Code's settings for the machine inside the container. Such a
value would count as the person's own there. The repository chooses what is in that container
anyway, and the person is asked before it is opened. The test in a real VS Code does not cover it.

When the setting is not set, nothing is said about it. Each project then names the version to run.

### The version of the protocol is checked in the opening exchange

The maintainer decided that the binary is not asked for its version before it is started, and that
the extension holds no list of versions of `ferr`. `ferr lsp` reports the version of its own
protocol in its answer to `initialize`, as the design document for the language server describes.
That number is Ferrocup's own: it is not the version of the editor protocol, and not the version of
`ferr`. The extension decides from that number alone.

- **The extension holds the protocol versions it works with,** in its own code. At first that is the
  one number.
- **A server that reports one of them is used.**
- **A server that reports another, or none, is stopped,** with the shutdown and the exit, and no
  request to format is sent to it. The person is shown one notification for each such `ferr`. It
  names the version of `ferr`, which the same answer carries, the protocol version it reported and
  the ones the extension works with.
- **A program that does not answer the opening exchange is stopped** after a limit, with the message
  that it did not answer as `ferr lsp` does. The limit is 10 seconds, and is not final. The same is
  said of a program that ends before it answers, or answers with an error.
- **Neither is started again by itself.** It is started again when the setting changes, when the
  project's `ferrocup-version` changes, or when the person asks for a restart.
- **The check comes before any document is sent** to the server. The client library gives the
  extension the answer first, and then opens the documents and only then can be stopped. So the
  extension holds back everything the library sends for a document until the check has passed, and a
  server that does not pass gets `initialized`, the shutdown and the exit.

A number that is not among them does not fit, whether it is higher or lower, and neither does a
value that is not a number, which counts as none reported. The version of `ferr` is named only when
the server's name in the same answer is `ferrocup`, so another program is named by its path alone. A
default test reads the number from the server's source and fails when the extension in the same
commit does not work with it.

This adds no safety and is not meant to. No signature is checked for a binary that a person names,
so nothing here tells a real release from another build. It keeps the extension from working with a
server whose protocol it was not made for, and keeps a path that names another program from leaving
a process that never answers, with nothing for the person to see.

**Why a protocol version and not a list of versions of `ferr`:** a list would have to be kept in
step with every release, and an extension that is already installed could run no `ferr` that is
newer than itself. The protocol between the two changes far less often than `ferr` does, so one
extension works with every release that speaks a protocol it knows.

### The number of workers

A second setting gives the number of workers the server starts. The extension sends it as an
initialization option when the server starts, and leaves the option out when the setting is not set,
so the server's default applies. The maintainer decided this, and the design document for the
language server records it. The setting is `ferrocup.workers`, and the option is `workers`. The
server takes the numbers that `--threads` takes on the command line, as its design document records.
The extension reads this setting from the person's own settings only, as it reads the path of
`ferr`, so that a repository cannot choose it. A value that is not a whole number is shown to the
person as a path that cannot be used is, and no server is started. The maintainer decided this.

### The version a project names

A project names the version of Ferrocup it uses with the required key `ferrocup-version` of its
`ferrocup.toml`, and the extension reads it there. The maintainer decided what the extension does
with it:

- **The extension runs the `ferr` of that version.** It finds that build among the installed copies
  or downloads it, as the design document for the check of a download describes, and it asks first
  when the setting for downloads says so. It holds no list of the versions it may run, and no lowest
  version: any version that was released, and whose download checks, is run.
- **The protocol version decides whether the two fit.** When the server of that build reports a
  protocol version the extension does not work with, the server is stopped, as "The version of the
  protocol is checked in the opening exchange" says, and nothing is formatted for that project. The
  notification names the version the project asks for, the protocol version it speaks and the ones
  this extension works with. It says the two ways out: install a version of the extension that works
  with it, or change `ferrocup-version` in the project's `ferrocup.toml`.
- **A version that cannot be got starts nothing.** That is a version with no release, one with no
  build for the machine, and a download that fails its check. The design document for the check of a
  download says what the person is told.
- **When the setting for the path of `ferr` is set,** nothing is downloaded, as decided. The binary
  at the path is started, and its protocol version is checked as any server's is. If a project names
  another version than the binary's, `ferr` itself reports that `ferrocup.toml`, as the design
  document for configuration says.

**The extension reads the version from the `ferrocup.toml` closest to each document,** and runs one
server for each version, as "Starting the server" says.

**It reads the key with a regular expression,** and not with a TOML parser, as the maintainer
decided for extensions and for build tools. The design document for configuration gives the one form
the line may have. **A document with no version to read gets no server.** When no `ferrocup.toml`
applies to a document, or the one that applies has no line that the extension can read a version
from, that is an error, as the maintainer decided. Nothing is downloaded or started for the
document, and it is not formatted or checked. The extension tells the person which of the two it is,
once for each folder or `ferrocup.toml`. There is no version to fall back to, because the extension
holds no `ferr` of its own. The message is all the person sees, as the maintainer decided: with no
server, `ferr`'s own words for a missing or badly written `ferrocup-version` do not appear. So the
message shows the one form of the line. When the file starts with a byte-order mark or is not UTF-8,
and no version is found in it, the message says that instead, because `ferr` refuses such a file.

**With the setting for the path set, none of this section applies.** The version is not read, and
every Java file and every `ferrocup.toml` goes to the one server. `ferr` itself then reports a
version that is missing, badly written or not its own.

**What a person is told of a version.** Each is shown once for its version, in words that name it,
and each that no download would change names the setting for the path as the other way:

| What stops the version                                                  | What the person sees besides                                                                    |
| ----------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| No copy of it is installed, and none is downloaded                      | Why: the setting for downloads, an offer that was turned down, or what the download failed with |
| The installed copy fails its check                                      | Where the copy was moved, or why it could not be and what to close                              |
| The installed copy cannot be read, or cannot be run                     | The system's reason                                                                             |
| The program does not answer as `ferr lsp` does                          | Its path                                                                                        |
| The extension carries no key, or a release has no build for the machine | Nothing. It is the same for every version, so it is shown once and not for each one             |
| The system names no folder for caches                                   | The same                                                                                        |

**The folder in the message** for a file to which no `ferrocup.toml` applies is the open folder that
the file is in, and the file's own folder when no open one holds it. A project of Java has a folder
for each package, and a message for each of them would be the same one many times. The log has every
folder. The maintainer approved this.

**When the version changes while documents are open,** the maintainer decided what happens. The
saved `ferrocup.toml` counts, and not the text in the editor, as it does for every setting. When a
saved file names another version, or a `ferrocup.toml` is made or deleted, the extension finds the
version again for each open document. A document whose version changed is closed on its old server
and opened on one of the new version, which is started if there is none. A server with no document
left is stopped. The extension asks VS Code to watch files named `ferrocup.toml`. That does not
cover a file above the open folders, as VS Code 1.150.0 on macOS showed. The version is read again
when a document opens and when a `ferrocup.toml` is saved in the window, so a change up there that
another program made counts from the next document that is opened.

### Starting the server

- **One server for each version of `ferr` that the open documents need,** as the maintainer decided.
  For each document the extension finds the closest `ferrocup.toml`, in the document's folder or a
  folder above it, as `ferr` does, and reads the version it names. A server of that version is
  started when the first such document opens, and it is sent only the documents whose
  `ferrocup.toml` names its version. A window whose documents all name one version has one server.
  When the setting for the path of `ferr` is set there is one binary, and so one server.
- **The command is the path, with the one argument `lsp`,** started with no shell, over standard
  input and output. The extension's own function starts it, so the client library adds no argument.
- **The server starts once a file it is sent is open,** so a window whose workspace only holds a
  `ferrocup.toml` runs none. It then runs until the window closes, the setting changes or no
  document is left for it. When the setting changes, every server has ended before the next one
  starts, so there are never two formatters.
- **A server with no document left is stopped when the versions are next looked for,** and not at
  the moment its last document closes. They are looked for when a document opens and when a
  `ferrocup.toml` changes. A file that takes another's place in a tab closes that one first, so
  stopping at once would stop and start the server for each file that a person looks at. With the
  setting for the path set, the one server stays. The maintainer approved this.
- **A server has 2 seconds to answer the shutdown and 2 more to end,** and is killed after that. One
  that has not answered the opening exchange yet is ended at once: it holds no document.
- **The server needs no folder.** It does not use its current folder, so a window with several
  folders, or with none, needs nothing special: each document's settings follow from its own path.
- **Two kinds of document are sent to the server:** files on disk whose language is `java`, and
  files on disk named `ferrocup.toml`. The second is chosen by its name and not by a language,
  because VS Code may know no language for TOML.
- **Formatting is registered by the client library** from what the server says it can do. The
  extension registers no formatter of its own.
- **Each server is the formatter of its own documents alone,** as the maintainer decided. Each
  server asks to be registered for every Java file. With two versions open VS Code would hold two
  formatters of one extension for each file, and could ask the server that was never sent it. So the
  extension narrows each server's registration to the documents that are sent to it, and keeps it so
  as documents open and move. From milestone 7 the same holds for diagnostics and code actions.
- **A registration is for the files right in one folder.** All of them have the same closest
  `ferrocup.toml`, and so the same version. The client library is given no document to register for
  at first, and registers and takes back one folder at a time, as it does when a server asks for it.
  It then opens the folder's open documents on the server, or closes them there. A document is taken
  back from its old server before the new one gets it. The pattern names the folder as a place and
  not as text, so a `[` in its path stands for itself. The server also asks for its registrations
  itself, after it started, and those are narrowed the same way.
- **The extension sets the document's line ending when it formats,** as the maintainer decided. It
  does so in three steps on the server's answer to a request to format.
  1. It reads the configured line ending from the answer: the first line ending in the new text of
     the server's edits, which the server writes with the configured one. It reads no configuration.
  2. It rewrites every line ending in the new text of every edit to the document's own, so that
     nothing is left to VS Code's own rewriting of new text. An edit that then changes nothing is
     left out.
  3. When a whole document was formatted, the configured line ending is LF or CRLF, and it is not
     the document's, it adds VS Code's edit that sets the document's line ending to the edits it
     hands on. The save then writes the configured line ending on every line.
- **Where it adds no such edit.** With `line-ending = "cr"` it adds none, because VS Code has no
  document whose lines end with CR, and the file keeps the editor's line ending. When no edit's new
  text holds a line ending it adds nothing and rewrites nothing: for a whole document that means the
  line endings are the configured ones already, and an answer with no edits means the text is
  formatted, line endings included.
- **A selection keeps the document's line ending,** as the maintainer decided. The server's edits
  for a range change only the line endings inside it and next to it, as `ferr fmt` does for a range,
  and VS Code has no document with two line endings. So the extension does step 2 for a range and
  not step 3: the selection is formatted, and the file keeps the line ending it had.
- **The edits are changed in the client library's hook** on the answer to a formatting request. VS
  Code applies an edit unchanged when its new text already has the document's line ending: the test
  in a real VS Code saves the bytes of `ferr fmt` for every pair of line endings.
- **A file with both line endings** is given to the extension with one, so a file that is formatted
  but for that has no edits, and VS Code does not take it for changed. VS Code's own Save command
  writes the one line ending even then.
- **The server's version and its protocol version,** from its answer to the opening exchange, are
  written to the log.

### Where the server's words go

- **One output channel,** named for the extension, holds everything: what the extension did to find
  and start `ferr`, the server's log messages, and what the server wrote to standard error. The
  client library sends the last two there.
- **The channel never opens by itself.** A file with a syntax error writes a line at every save, and
  a panel that opened each time would be worse than the problem.
- **A notice pops up only for what stops Ferrocup for every file of a project:** a path that cannot
  be used, a version that cannot be read or cannot be run, a server that keeps stopping, and the two
  things the server itself asks to show. Each is shown once for its cause, with a button that opens
  the log. The client library shows notices of its own, such as for a server that did not start or a
  request that failed. They go to the log alone, but for the one that says there is no copy of
  `ferr` to start: most often a download follows, and the extension's own lines say what does. What
  the server asks to show is shown by the extension, because the library gives it no button.
- **No text in a notification becomes a link.** VS Code makes one of `[text](href)`, which can run a
  command, and a repository chooses the names of its folders. So the extension puts a space between
  `]` and `(` in what it shows, and the log has the text as it is. The maintainer approved this.
- **The problems of `ferrocup.toml`** are shown by VS Code as it shows any problem, on the file and
  in its list of problems. The extension does nothing for that.

### When the server stops

- **A server that stops without being asked is started again.** After five stops within three
  minutes the extension stops trying and says so once, with a button that restarts it. The
  maintainer decided both numbers. The extension counts the stops itself, afresh for each path or
  version and for each Restart Server. The client library has a rule with the same numbers, which is
  not used: it starts the new server on the same client, and a late failure of the old connection is
  then taken for a failure of the new one. In a test, a server that ended right after its answer was
  now and then left stopped for that reason.
- **Every start goes through the extension's own start path,** a start after a stop included, with a
  client of its own. The library never starts the program by itself. So whatever the extension does
  before a start is done before every start. The design document for the check of a download needs
  this, because its check runs before each start.
- **A server that the extension stopped is not started again by this rule.** That is one that
  reported a protocol version the extension does not work with, and a program that never answered. A
  server that ends before it has answered counts as the second, also when it stopped before and was
  started again. In rare cases that is said of a server that ended right after its answer: the
  client library hands on the end first and drops the answer. The notice has the button Restart
  Server for that.
- **The exit code is written to the log,** with what the product document says it means.
- **When the window closes or the extension is turned off,** the client is stopped, which is to send
  the shutdown and the exit, so the server ends with code 0. The test in a real VS Code confirms the
  code.

### The commands

| Title                    | Identifier               | What it does                                                                                           |
| ------------------------ | ------------------------ | ------------------------------------------------------------------------------------------------------ |
| Ferrocup: Restart Server | `ferrocup.restartServer` | Stops every server, reads the setting and each version afresh, and starts what the open documents need |
| Ferrocup: Show Log       | `ferrocup.showLog`       | Opens the output channel                                                                               |

A person who restarts the server is told again of what is still wrong, though it was shown before.

Restart Server is the way back after the extension stopped trying, and after a developer builds a
new `ferr` at the same path. An identifier is permanent once a person binds a key to it.

"Commands that run `ferr`" describes the other three.

### Commands that run `ferr`

The maintainer approved these three commands, their identifiers and how each works.

| Title                                 | Identifier               | What it does                                                           |
| ------------------------------------- | ------------------------ | ---------------------------------------------------------------------- |
| Ferrocup: Format Project              | `ferrocup.formatProject` | Runs `ferr fmt` on a project, after saying how many files would change |
| Ferrocup: Show Settings for This File | `ferrocup.showSettings`  | Runs `ferr config` on the file in front, and shows what it prints      |
| Ferrocup: Create ferrocup.toml        | `ferrocup.createConfig`  | Writes a `ferrocup.toml` with its two required lines                   |

**Why they are needed:** the extension keeps `ferr` in a cache folder that no shell searches. The
user guide says to format a whole project once before a selection is formatted, and a person who has
only the extension has no simple way to do that.

#### Which `ferr` runs

- **It is the one that the server for the same files would be:** the `ferr` at `ferrocup.path` when
  that is set, and otherwise the build of the version that the project names. That build is found,
  checked and offered for download by the same code as for a server, and its signature is checked
  before each start. No command has a second way to a program.
- **It is started by its absolute path, with no shell.** No name of a file or a folder is ever read
  as a command.
- **A build that the system can't load is found out by its exit code.** The loader of Linux ends
  such a program with 1 or 127, and `ferr` gives 1 for arguments that it can't use. After either
  code of a glibc build the extension runs `ferr --version`, whose arguments can't be wrong. When
  that ends with 1 or 127 too, the other build for Linux is used, as for a server. When a server or
  another command turned to that build meanwhile, it is used at once. It does so only until a glibc
  build is known to have run in the session, and never for the musl build or on macOS and Windows,
  where there is no other build to turn to. The maintainer approved this. There is no setting for
  the build: few people know which one their system needs, and `ferrocup.path` can name any `ferr`.
- **What stops a server stops a command, with the same message.** A person who runs a command is
  told each time, and not once, because they asked.
- **A path that is set while the offer of a download waits** is what the command then runs.
- **A project's folder that is gone, or can't be entered, has a message of its own.** The system
  gives the same error for it as for a program that is not there, and that would turn the session to
  the other build for Linux.
- **A command line is a contract too.** One extension runs every version of `ferr` that a project
  may name, and the version of the protocol says nothing of the command line. So the extension uses
  only these: `ferr fmt <PATH>`, `ferr fmt --check <PATH>`, `--threads`, `ferr config <PATH>`,
  `ferr --version`, their exit codes, and that `--check` prints one line on standard output for each
  file that would change. Each stays as it is in every later version. If one has to change, the
  extension decides by the version that the project names. A default test runs the extension's own
  arguments with the `ferr` of the same commit.
- **It reads no other words of `ferr`.** The line that counts the files may change, so it is shown
  as it is and never taken apart.

#### Which project

A project is a folder that holds a `ferrocup.toml`. Format Project chooses one so, and Show Settings
does when no file is in front:

1. The folders with a `ferrocup.toml` at or above the file in front, within the open folders, are
   the candidates. The one closest to the file is listed first.
2. With no such file in front, each open folder that a `ferrocup.toml` applies to is one.
3. With one candidate, that is the project. With several, the person picks. With none, the message
   says that there is no `ferrocup.toml`, with a button that creates one.

**Why the closest one is not simply taken:** a module can have a `ferrocup.toml` of its own, and
"the project" may mean the module or everything above it. Only the person knows.

#### Format Project

1. **It asks to save** when a Java file, a `ferrocup.toml` or a `.gitignore` of the project has
   unsaved changes. It asks once more before it writes, when a person typed during the check. The
   choices are to save them all and go on, or to stop. `ferr` reads and writes the files on disk,
   and VS Code would find a conflict in a file that both had changed.
2. **It runs `ferr fmt --check`** in the project's folder, with that folder's absolute path. A
   notification shows that it runs, and can cancel it.
3. **When no file would change, it says so,** with the line in which `ferr` counts the files.
4. **Otherwise it asks once, in a dialog:** "42 files in "/work/shop" would change. Format them?"
   The dialog says that VS Code's Undo does not bring the old text back for them all, so a commit
   first is wise.
5. **It runs `ferr fmt`** in the same way, and shows the line that counts the files. A file that was
   changed since the check is formatted as it is then.

- **The folder is named in the command line.** With no path, `ferr` starts from the current folder
  with its links resolved. When a link leads to the project, another `ferrocup.toml` than the one
  that the server and `ferr config` use could then apply, and the files would be written with its
  settings. The maintainer approved this.
- **The last line of `ferr` that does not start with a space** is the one that is shown, as the one
  that counts the files. In a folder with no Java file it is the warning that there was nothing to
  format.
- **Files that `ferr` reports are left as they are,** as on the command line, and the rest is
  formatted. The notification says that there are some, and Show Log shows them. The dialog of step
  4 says it too.
- **A folder in the project whose `ferrocup.toml` names another version is not formatted.** `ferr`
  reports that file and goes on with the rest. The person runs the command for that folder too.
- **It obeys what leaves a file out,** as `ferr fmt` does, and has no way to pass `--no-gitignore`.
- **With `ferrocup.workers` set, it passes that number as `--threads`.** The setting says how much
  of the machine Ferrocup may use.
- **Cancelling while files are written** sends the signal of Ctrl-C on Linux and macOS, and `ferr`
  finishes the file in hand and says how many it wrote. On Windows, Node can only end a program at
  once, which can cut a write short. So there it can be cancelled during the check alone.
- **When the window closes while files are written,** `ferr` gets the same signal on Linux and
  macOS, finishes the file in hand and stops. On Windows it goes on until the whole project is
  formatted: it is started detached there, because Node otherwise has the system end it with the
  window, and a write that is cut short loses the text of the file. A check ends with the window
  everywhere.
- **When Ferrocup itself fails on a file,** with exit code 101, `ferr` finishes the other files.
  After the write the message says so, and the log has the line that counts the files. After the
  check the command stops there and writes nothing, though the other files could be formatted: a
  person then sees the bug before anything is changed. The maintainer approved this.
- **When the write ends by a signal, or with a code that `ferr` does not give,** the message says
  how it ended, that files may have been written, and then what `ferr` wrote to standard error.
- **One runs at a time** in a window. A second start says that the first still runs. Two projects
  can be one inside the other, so two runs could write the same file.

The maintainer decided that it asks each time. A setting that turns the question off can be added
later.

**Why ask, when a person already chose the command:** it can change every file of a project, and its
name is one line from others in the list. The count is what shows a wrong folder or a wrong setting
before anything is written.

**Why not format each file through the server:** VS Code would open and save every file, which is
slow for thousands, and it would add a second way of finding a project's files.

#### Show Settings for This File

- **It runs `ferr config` with the file's absolute path,** and shows what is printed in a tab that
  can't be edited, as TOML. The file does not have to be Java or be saved: `ferr config` answers for
  a path that need not exist. A document with no path on the disk gets a message.
- **With no file in front it answers for the project's folder.** With several projects, the person
  picks one.
- **It says why a file is left out,** because `ferr config` does.
- **It shows the settings on disk.** With unsaved changes in the `ferrocup.toml` that applies, a
  notification says that they are not in the answer.
- **When `ferr config` fails,** what it wrote to standard error is shown in a message, up to 500
  characters of it, with Show Log. No line of it is picked, because a warning can come first.

#### Create ferrocup.toml

- **It asks for the version of Java** that the project's code is written in, from a list: the
  versions with long-term support first, then the others that Ferrocup reads. It guesses none from a
  build file. A default test holds the list to the versions that the crate `ferrocup_java_version`
  knows.
- **It writes two lines,** `ferrocup-version` and `java-version`, and opens the file. Every other
  setting has a default, and the user guide lists them.
- **The version of Ferrocup is the extension's own,** because one release publishes both, so a
  `ferr` of that version exists. With `ferrocup.path` set it is the one that the `ferr` there prints
  for `--version`: that `ferr` refuses a project that names another.
- **It is written in an open folder.** With several open, the person picks.
- **It never replaces a file.** When that folder has a `ferrocup.toml`, that one is opened and
  nothing is written. When one further up applies to the folder, the person is told which, and asked
  first, because the new file takes nothing from it.
- **The message that no `ferrocup.toml` applies has a button for it,** which creates the file in the
  open folder. That is the first message that most people see. For a file outside every open folder
  there is no button, because the extension can't tell where that project starts.

This is the one file of a project that the extension itself writes, and only when it is asked to.

#### What was left out

- **A command that opens a terminal with the project's `ferr`.** `ferr` is one binary that needs no
  environment set up, and few comparable formatters have such a command. A person who wants `ferr`
  in a terminal is better off installing it. What a shell's own configuration does to the search
  path has the last word, each shell and system would need tests of its own, and in a window that is
  not trusted no terminal runs. The maintainer decided this.
- **A command that only checks.** Format Project checks first, and can be stopped there.
- **Formatting only the files that Git shows as changed.** `ferr` can't do that, and it belongs on
  the command line first.
- **A command that changes the version a project uses,** until there are releases to choose from.
- **A command that deletes the downloaded copies.** The user guide names the folder.

#### In the web version

None of the three is there. A browser can start no program, and Create ferrocup.toml waits until the
web version is built, with the rest of what that version needs.

### Workspaces that are not trusted

The extension works in a workspace that the person has not trusted, and says so in its manifest.

**Why:** nothing in a workspace can choose a program that the extension runs by its path, because
the path comes from the person's own settings. `ferr` reads the workspace's `ferrocup.toml` and
`.gitignore` files as data, runs nothing from them and uses no network. `ferr lsp` writes no file.
Format Project writes files, but only the Java files of the project, and only when a person asks.
Create ferrocup.toml writes that one file, and only where there is none. A build that the extension
downloads is another matter. The maintainer decided, in the design document for the check of a
download, that it is treated the same as in a trusted workspace: nothing in a workspace chooses what
is downloaded or what runs, but for the version that its `ferrocup.toml` names. That can be any
release whose download checks.

### The name and the publisher

The extension's identifier is `ferrocup.ferrocup`: the publisher `ferrocup`, then the name
`ferrocup`. Its display name, which a person sees in the list of extensions, is `Ferrocup`. The
maintainer chose all three.

- **The identifier is permanent.** A person writes it in their settings to make Ferrocup the
  formatter for Java, a project writes it in its list of recommended extensions, and the user guide
  prints it. A change after the first release breaks all three. The display name is easier to
  change.
- **It is the same in the VS Code Marketplace and in the Open VSX Registry,** where milestone 6
  publishes, so one identifier works in VS Code and in the editors built from its source.
- **The names of the settings and the commands follow the name.** The settings are `ferrocup.path`,
  for the path of `ferr`, `ferrocup.download`, for whether a download is asked for, and
  `ferrocup.workers`, for the number of workers. The commands are `ferrocup.restartServer` and
  `ferrocup.showLog`. The first release had these five, so they are permanent. The three commands
  that came after it have identifiers of the same form, which the maintainer approved.

**Why the name `ferrocup`:** it is the project's name, and the setting and the commands already read
as its. `ferr`, the binary's name, is shorter, but it is not what a person searches for. A name that
adds the editor, such as `ferrocup-vscode`, repeats what the registry already says, and reads oddly
in an editor that is not VS Code.

**Why a publisher made for the project:** it outlives a change of maintainer, which the product
document already plans for. One named for a person or an account does not. It costs two more
accounts to make and keep. How the release job signs in to them is in
[the design document for a release](release.md#signing-in-to-the-two-registries).

### What VS Code does with a document's text

A throwaway extension, written for this document and run in VS Code Insiders 1.152.0 on macOS,
showed what VS Code does between a file's bytes and the text an extension is given. It used VS
Code's own interface and not the client library. The test in a real VS Code runs both.

- **A document has one line ending, LF or CRLF.** A file with both arrives with the one it has more
  of. A file whose lines end with a lone CR arrives with CRLF. A save writes the document's one line
  ending.
- **An edit's line endings are rewritten to the document's own.** New text with LF, with CRLF or
  with CR was applied with the document's line ending every time, for an edit of the whole text and
  for one inserted line. A lone CR at the very end of the new text was dropped. That is why the
  extension hands VS Code no line ending but the document's own.
- **A change of the line ending is told as a change of the whole text,** so the server's copy of the
  document stays the editor's. That was seen in VS Code 1.150.0, with the client library.
- **An edit that sets the line ending works.** VS Code's interface has an edit that sets a
  document's line ending. Returned with the formatting edits, it turned a CRLF document into an LF
  one and an LF document into a CRLF one, and the save wrote that. The protocol has no such edit, so
  only the extension can add it.
- **A UTF-8 byte-order mark is removed** from the text, and written back on a save. VS Code reports
  the document's encoding as UTF-8 with a mark.
- **UTF-16 is decoded** when the file starts with its mark, and saved as UTF-16 again. VS Code
  reports that encoding too.
- **A byte that is not UTF-8 arrives as U+FFFD.** A save then writes U+FFFD in its place, whoever
  made the edit, and the reported encoding is still UTF-8.
- **A file with a NUL byte is not opened as text.**
- **A closed document is told of before the one that takes its place:** 9 milliseconds before when
  one file replaced another in a tab, and 23 when a tab was closed and another file opened. The
  server clears a file's problems when the file closes, so the problems of a `ferrocup.toml` go when
  another file takes its tab, and come back when it is opened again.
- **A request goes through the proxy that the editor's settings name,** whether it is made with the
  runtime's `http` and `https` modules or with `fetch`.
- **A file the extension writes on macOS is not marked as downloaded,** however it was written, and
  it runs.

### The test in a real VS Code

One test program runs the extension inside a real VS Code and compares what is saved with what
`ferr fmt` gives.

- **`ferr` is built locally first,** with Cargo, from the same commit. The test sets the path
  setting to that binary, so nothing is downloaded and no signature is checked. One session sets no
  path. It runs a build of the extension with another key and another cache directory, where the
  test installed two versions, each signed with that key: this `ferr`, and a script that answers as
  a server does. Windows runs no script as a program, so what needs two versions is left out there.
  Another session downloads. Its build of the extension has the address of a host that does not
  exist, and the editor's settings name a proxy of the test's own on this machine, which answers for
  that host. So a download works only when it goes through the editor's proxy.
- **VS Code is fetched, at the oldest version the manifest allows,** the first time the test runs,
  and is never committed. That is why the test is a check that is asked for and not a default test.
- **It touches nothing of the developer's own, but for one file on macOS.** VS Code runs with a
  folder for its user data, a folder for its extensions and a workspace that the test makes in a
  temporary folder, with every other extension off. VS Code keeps some files in the home folder too,
  whatever it is told, so it also gets a home folder and a folder for temporary files that the test
  makes. On macOS the system keeps a file of preferences for each application, and finds it without
  the home folder that a program is given. So a run writes
  `~/Library/Preferences/com.microsoft.VSCode.plist` again, which is also the file of a VS Code that
  the developer has installed. It holds what the system keeps for an application, such as the size
  of its file dialogs, and no setting of VS Code's own.
- **It formats as a person does.** For each input it opens the file, runs VS Code's own Format
  Document command, saves, and reads the bytes from disk. It then runs the same `ferr` as `ferr fmt`
  on a copy of the input and compares the two files byte for byte.
- **The inputs** are those of the formatter's own tests, with a `ferrocup.toml` beside them, each
  UTF-8 with no byte-order mark. Each is run as an LF file and as a CRLF file, with the
  configuration naming LF and naming CRLF. One input is also run as a file with both line endings,
  and as a file whose lines end with a lone CR, because VS Code rewrites both before it hands the
  text over.
- **With `line-ending = "cr"`** one input is run, as an LF file and as a CRLF file. The saved file
  must keep the editor's line ending, and must otherwise be what `ferr fmt` gives: the two are
  compared byte for byte once each CR in the output of `ferr fmt` is written as the document's line
  ending. So a line that VS Code joined to the next, or split, fails the test.

For the commands that run `ferr`, the same program checks:

- Format Project gives the bytes of `ferr fmt` on a copy of the project, changes nothing when the
  question is answered with no, and saves first when it is asked to. An open file shows its new
  text.
- A file with a syntax error, and a folder of another version, are left as they are and reported.
- Cancelling a run that writes files leaves each file whole. Not on Windows, where that can't be
  cancelled.
- Show Settings shows what `ferr config` prints for the file.
- Create ferrocup.toml writes a file that `ferr config` accepts, and never changes one that is
  there.

Beyond the comparison, the same program checks, in the real editor:

| What                                                                                                                                                                                                                                                                                                                       | Why it needs the real editor                                                                                      |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| Format on save gives the bytes of `ferr fmt` for the same file. Format Selection gives them for the same file and lines, on a file that is already in the configured line ending. With several selections, each is formatted, also when two are in one statement                                                           | They are other paths through VS Code to the same server                                                           |
| A file with a syntax error is unchanged after Format Document, and nothing is marked on its text                                                                                                                                                                                                                           | The product document's promise, as the editor shows it                                                            |
| A mistake typed into `ferrocup.toml`, not saved, appears in VS Code's list of problems, and goes when it is undone or the file is closed                                                                                                                                                                                   | The milestone's second promise                                                                                    |
| With the setting not set, in a build with no key, no server starts and the message is shown once                                                                                                                                                                                                                           | The message and its button are VS Code's                                                                          |
| A value of the setting in the workspace's settings is not used                                                                                                                                                                                                                                                             | It rests on what VS Code does with the setting's scope                                                            |
| Restart Server gives a new server process                                                                                                                                                                                                                                                                                  | The command is registered with VS Code                                                                            |
| With two projects of different versions in one window, each Java file is formatted by the server of its own version. When one project's saved version changes, its open files are formatted by the new one                                                                                                                 | It rests on how VS Code picks a formatter, and on the client library                                              |
| A server that is killed is started again, and after the fifth stop the message is shown once                                                                                                                                                                                                                               | It rests on the client library                                                                                    |
| With a build of the extension that holds another protocol version, the server is stopped, nothing is formatted, and the message is shown once                                                                                                                                                                              | It rests on the client library handing the extension the server's answer to the opening exchange                  |
| The number of workers that is set arrives at the server, and nothing does when it is not set                                                                                                                                                                                                                               | The client library sends it                                                                                       |
| With a script in the place of `ferr`, a request that fails with `ContentModified`, `RequestCancelled`, `RequestFailed` or `InternalError` changes nothing and shows nothing, an error in the server's log shows nothing, and a message the server asks to show is shown. Not on Windows, which runs no script as a program | What VS Code and the client library show is theirs                                                                |
| VS Code is killed, and the `ferr lsp` it started ends by itself. Run on each platform                                                                                                                                                                                                                                      | It rests on the system closing the server's input when the editor goes, which is the server's only signal to stop |

**In CI** the test is a job of its own and runs the same command a developer runs: on Linux and
Windows for each push to `main` and each pull request that can change it, and on macOS every night
when `main` has changed. On Linux it needs a virtual display, as a run in a container showed.

**Why a real editor and not a stand-in:** the done condition of milestone 5 is about what VS Code
writes to disk. Between the server's edits and the saved bytes are the client library, VS Code's way
of applying edits, and its handling of line endings, and none of them is Ferrocup's.

## How it is checked

The extension carries no property of the architecture document alone. With the language server it
shows the editor half of property 6 of
[the architecture document](../architecture.md#how-correctness-is-shown): the test above is that
check, and it is the done condition of the milestone.

| Check                                   | What is run, and against what                                                                                                                                                                                                                                                                         | Kind                                                  |
| --------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------- |
| The type check                          | The TypeScript compiler over the source and the tests, with nothing written                                                                                                                                                                                                                           | Default check                                         |
| Unit tests                              | The modules that do not import `vscode`: each row of the table of messages, the rule for restarts, the decision from a protocol version, reading a version line, and the line endings of an answer's edits for each pair of configured and document line ending, for a whole document and for a range | Default test                                          |
| The build                               | The package is built, and the build fails when the entry file, an icon, or a path under `contributes` that starts with `./` or `../` is missing                                                                                                                                                       | Default check                                         |
| The package file                        | The package of a made-up repository holds the files that ship and no other, each as it is. Made twice, in two time zones and from files with other permissions, it has the same bytes. The checks also make the package of this repository                                                            | Default test and default check                        |
| The packaging tool is not in what ships | Neither the notices of the extension nor those of `ferr` name `@vscode/vsce` or the signing package that comes with it                                                                                                                                                                                | Default test                                          |
| The same bytes as `ferr fmt`            | The test in a real VS Code, with a locally built `ferr`                                                                                                                                                                                                                                               | Asked for. In CI, a job of its own on three platforms |
| What the manifest declares              | A unit test reads the manifest: each setting's scope, the kind, the commands, and that nothing names the network                                                                                                                                                                                      | Default test                                          |
| The manifest's version                  | Following the design document for a release, a test of the extension reads the manifest and the root `Cargo.toml`, and fails when the two versions differ                                                                                                                                             | Default test                                          |
| The settings the user guide describes   | Following the design document for a release, a test of the extension reads the manifest and the user guide's page on the editor, and fails when the page's sections for settings are not the settings the manifest declares                                                                           | Default test                                          |

The default checks need the package's dependencies installed, which `pnpm` does from its lock file,
as Cargo does for crates. They need no network after that, no VS Code and no built `ferr`.

## What was consulted

- Ferrocup's product document, architecture document and roadmap.
- VS Code's guides for web extensions, for extension hosts and for virtual workspaces, read on
  2026-12-28 for the plan of a web version. No web extension was run. A file of another project's
  release on GitHub was fetched with an `Origin` header, to see whether a browser may read it.
- VS Code's documentation of an extension's manifest and of the scopes of a setting, from memory. No
  copy was open while this document was written.
- VS Code Insiders 1.152.0 on macOS, on ARM64, run with a folder of its own for its user data and
  for its extensions, and a throwaway extension written for this document with no dependency. It
  formatted files through VS Code's own Format Document command, saved them and read the bytes from
  disk. The client library was not part of it, and neither Windows nor Linux was run.
- VS Code 1.150.0 on Linux, on ARM64, in a container, and on macOS, on ARM64, with the test in a
  real VS Code. Windows did not run it.
- For the commands that run `ferr`: `ferr` 0.0.1 on macOS, run on a project with a folder of another
  version, a folder with settings of its own and a file with a syntax error, and interrupted while
  it wrote 6,000 files. Neither Windows nor Linux was run. That Node ends a program at once on
  Windows is from its documentation, from memory.
- The source of the client library, `vscode-languageclient` 12.0.0, under the MIT license, for the
  order of its steps when it starts and stops, and for what it does when a server ends.

## Open questions

| Question                                                                                                                          | Decided in                      | Recommendation                                                                                                                 |
| --------------------------------------------------------------------------------------------------------------------------------- | ------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| How does the extension show the state of the file in front, such as why it was not formatted?                                     | Milestone 7, Linter             | None yet. It follows the message of the server's own that the design document for the language server leaves to that milestone |
| Does the desktop package carry the module too, which it never runs?                                                               | Before the web version is built | Yes, for one package file. It adds about 0.6 MB to the download                                                                |
| Where is it decided which `.gitignore` files apply, when there is no disk?                                                        | Before the web version is built | Confirm first how much of `ferrocup_workspace` can be shared without a second set of rules                                     |
| Can the web version start a Worker from the package on every site that runs VS Code, and do its pages let it compile WebAssembly? | Before the web version is built | Try it on each with a throwaway extension                                                                                      |

### The tools the package needs

The maintainer approved the first three rows: the TypeScript compiler, the two type packages, and
Rolldown as the bundler. Rolldown 1.6.0 is under the MIT license, and so are the two packages it
brings with it, `@oxc-project/types` and `@rolldown/pluginutils`. It also installs its own compiled
code for the machine, under the same license. The TypeScript compiler is under the Apache License
2.0, and the type packages, with `undici-types`, under the MIT license. None has a build script. The
maintainer also chose the tools of the last two rows. None ships to a person except the client
library and what it depends on.

`@vscode/vsce` 4.1.1 makes the package file, and publishes it to the Visual Studio Marketplace. It
is under the MIT license. What it brings is under licenses that fit both of Ferrocup's, except for
two:

- **`@vscode/vsce-sign`, with its package for each platform, is under Microsoft's own terms.** They
  allow its use with Visual Studio products and let nobody pass it on. It is for the signatures of
  packages of that registry, and making the package file does not use it. It has an install script,
  which puts its program in place. `pnpm-workspace.yaml` keeps that script from running, as it does
  every other, because the package file is made without the program. The maintainer decided this.
  Publishing does not start it either, as long as no signature of our own is asked for. The package
  is in neither the notices nor the package file.
- **Five small packages are under the Artistic License 2.0,** `istextorbinary` and four that it
  needs. They tell text from binary where the tool looks for secrets in the files, and are used as
  they are.

`ovsx` 1.5.0 publishes the package file to the Open VSX Registry, and does nothing else for the
extension. It is under the Eclipse Public License 2.0. That license asks something of whoever passes
the program on, and Ferrocup only runs it. It brings 45 packages beside those of `@vscode/vsce`, 43
under the MIT license and two under the ISC license. None has an install script, and none ships.

The client library is `vscode-languageclient` 12.0.0, under the MIT license. It brings nine
packages. `minimatch` and `@isaacs/nonrecursive-glob-match` are under the Blue Oak Model License
1.0.0, `semver` is under the ISC license, and the other six are under the MIT license. None has a
build script. Rolldown puts their code into the one file that VS Code loads, so a person installs
nothing beside the extension.

The manifest lists what ships under `dependencies` and everything else under `devDependencies`,
because a release checks the first for security advisories and not the second, as
[the design document for a release](release.md#one-job-makes-a-release-in-stages) says. A default
test holds the two apart: a package that the extension's code imports has to be under
`dependencies`. Rolldown is the one exception. A few of its helpers are in the bundle, but as a
dependency it would bring the whole build tool into that check. The maintainer decided this.

| Need                                             | Options                                                                                                                                                           | What each costs                                                                                                                                                                                                                                              |
| ------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| The TypeScript compiler, for the type check      | The compiler its makers publish                                                                                                                                   | One development dependency. Writing in TypeScript is decided, so this follows from it                                                                                                                                                                        |
| The types of VS Code's interface and the runtime | The type packages for each                                                                                                                                        | Two development dependencies, each pinned to the VS Code the extension supports                                                                                                                                                                              |
| One file for VS Code to load                     | Rolldown, which the maintainer chose. The other choice was no bundler: the compiler's output shipped with the client library's files beside it                    | One more development dependency, which gives one file and a small package. Without a bundler, the package would have to carry the installed files of the client library, and whether the packaging tool can do that from a `pnpm` install is to be confirmed |
| Running the test in a real VS Code               | `@vscode/test-electron` 4.0.0, which VS Code's makers publish, fetches VS Code. A script of the test's own starts it                                              | One development dependency, under the MIT license. It brings 31 packages, all under licenses that fit both of Ferrocup's. None ships                                                                                                                         |
| Making the package file                          | `@vscode/vsce` 4.1.1, the packaging tool that VS Code's makers publish, which the maintainer chose. The other choice was to write the file with a tool of our own | One development dependency, which the publishing stage needs too. It brings 116 packages with it. None ships                                                                                                                                                 |
| Publishing to the Open VSX Registry              | `ovsx` 1.5.0, the registry's own tool, which the maintainer chose                                                                                                 | One development dependency, which brings 45 more packages. None ships                                                                                                                                                                                        |
