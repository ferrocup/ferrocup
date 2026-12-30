# Design: the language server

This document covers `ferrocup_lsp` and the `ferr lsp` command: the server that an editor starts to
format Java files and to show the problems of `ferrocup.toml`. Milestone 5, Editor, of
[the roadmap](../roadmap.md#5-editor) builds it, and milestone 7, Linter, adds findings and fixes to
it. Where it disagrees with [the product document](../product.md) or
[the architecture document](../architecture.md), they are right and this one changes.

## What it is for

An editor starts `ferr lsp` and talks to it over standard input and standard output in the Language
Server Protocol. The server holds the text of each document the editor has open, saved or not. It
answers a request to format with edits to that text, and it tells the editor about the problems of
`ferrocup.toml` as a person types them. It decides nothing about a file's result itself:
`ferrocup_engine` does, so the server's edits give the bytes of `ferr fmt` for the same text.

A mistake here is costly in a way of its own. The server works on text that may exist nowhere else.
An edit made for other text than the editor holds damages work that was never saved. Most of the
decisions below exist to make that impossible.

What the server does grows with two milestones of the roadmap:

| Milestone           | What the server does                                                                                                                                                                       |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Milestone 5, Editor | The opening exchange and the shutdown, the notices that a document was opened, changed or closed, requests to format a document and to format a range, and the problems of `ferrocup.toml` |
| Milestone 7, Linter | Requests for diagnostics and for code actions, for Java files                                                                                                                              |

## Already decided

| Decision                                                                                                                                                                                                                                                                                         | Recorded in                                                                                  |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------- |
| The server is `ferr lsp`, over standard input and output. It never writes a file                                                                                                                                                                                                                 | The roadmap                                                                                  |
| `ferr lsp` reports the version of its own protocol in the opening exchange. It is not the version of the editor protocol, and not the version of `ferr`. An extension decides which versions it works with, and holds no list of versions of `ferr`                                              | Decided by the maintainer; recorded here                                                     |
| Milestone 5 builds the opening exchange and the shutdown, open documents kept in step with the editor, formatting of a file and of a range, and problems in `ferrocup.toml`. Milestone 7 adds findings and fixes, in answer to requests for diagnostics and for code actions                     | The roadmap                                                                                  |
| `ferr` runs without a JVM and never uses the network                                                                                                                                                                                                                                             | The product document                                                                         |
| A file with a syntax error is reported and left as it is. In an editor, the syntax errors of a Java file are not marked on its text                                                                                                                                                              | The product document                                                                         |
| The result depends only on the file, the Java version and the configuration. It is the same from the command line and from an editor                                                                                                                                                             | The product document                                                                         |
| Exit code 0 is success and 101 means Ferrocup itself failed. `ferr lsp` exits 0 when it is stopped after a shutdown, 1 when it is stopped without one, 2 when the arguments can't be used, and 3 when the stream of messages was broken                                                          | The product document                                                                         |
| Code completion and navigation are not goals                                                                                                                                                                                                                                                     | The product document                                                                         |
| In an editor a fix is applied only when a person picks it, and only safe fixes are applied                                                                                                                                                                                                       | The product document                                                                         |
| `ferrocup_engine` is shared by `ferrocup_cli` and `ferrocup_lsp`, and decides each file's result                                                                                                                                                                                                 | The architecture document                                                                    |
| `ferrocup_workspace` is the only crate that touches the file system                                                                                                                                                                                                                              | The architecture document                                                                    |
| A position is a `u32` byte offset into UTF-8 text. An editor is answered in the unit its protocol asks for, and `ferrocup_text` gives each unit                                                                                                                                                  | The architecture document                                                                    |
| Every change to a file is an edit to its text                                                                                                                                                                                                                                                    | The architecture document                                                                    |
| Work runs on threads. There is no async runtime                                                                                                                                                                                                                                                  | The architecture document                                                                    |
| Code that recurses over nested Java runs on a thread with a large stack. The size of that stack is one constant, and every thread that such code runs on is started with it. A test of the built binary on deeply nested input shows that it is                                                  | The architecture document                                                                    |
| That constant lives in `ferrocup_java_syntax`                                                                                                                                                                                                                                                    | Decided by the maintainer; recorded in the design document for the syntax tree               |
| Library crates never panic, print or exit. Only `ferrocup_cli` and `ferrocup_lsp` write to standard output or standard error                                                                                                                                                                     | The architecture document                                                                    |
| No `unsafe` code. Dependencies are few, and each is approved by the maintainer                                                                                                                                                                                                                   | The architecture document                                                                    |
| Fuzz targets are built on `libfuzzer-sys`, live in the workspace for nightly Rust under `tools/`, and arrive with what they cover                                                                                                                                                                | The architecture document                                                                    |
| Property 6: each file's result is the same from the command line and an editor. Its editor half is shown in milestone 5                                                                                                                                                                          | The architecture document, and the roadmap                                                   |
| The language server has a benchmark, run on a fixed set of inputs, with no threshold. Milestone 5 builds it, and is done when the server's speed is measured and written down                                                                                                                    | The architecture document, and the roadmap                                                   |
| The protocol's JSON is read and written with `serde` and `serde_json`                                                                                                                                                                                                                            | Decided by the maintainer; recorded here, and named in [the roadmap](../roadmap.md#5-editor) |
| The approval of `serde` covers its `derive` feature                                                                                                                                                                                                                                              | Decided by the maintainer; recorded here, and named in [the roadmap](../roadmap.md#5-editor) |
| The types of the protocol's messages come from the `gen-lsp-types` crate, pinned to one version. They are not part of any public interface, so they can be replaced by types written by hand                                                                                                     | Decided by the maintainer; recorded here, and named in [the roadmap](../roadmap.md#5-editor) |
| The server offers two units for positions: `utf-8`, which is a count of bytes, and `utf-16`. It never offers `utf-32`                                                                                                                                                                            | Decided by the maintainer; recorded here                                                     |
| A header line is at most 1,024 bytes and a body is at most 64 MiB. They change only when the server's benchmarks, or a real editor's messages, give a reason                                                                                                                                     | Decided by the maintainer; recorded here                                                     |
| The number of workers is set by an initialization option that the editor sends when the server starts, which the extension fills from a setting of its own. Left out, it is the server's default                                                                                                 | Decided by the maintainer; recorded here                                                     |
| The server does not watch the process that started it. The end of its input is the signal to stop. This is confirmed by stopping an editor without a shutdown on each platform                                                                                                                   | Decided by the maintainer; recorded here                                                     |
| A position on a line past the last line means the end of the text, unless the specification says otherwise                                                                                                                                                                                       | Decided by the maintainer; recorded here                                                     |
| A request to format a document that is left out, or left as it is, is answered with no edits. When Ferrocup itself failed, the request is answered with an error, and the server stays up                                                                                                        | Decided by the maintainer; recorded here                                                     |
| A request to format a document that has no path, or was let go, is answered with the error `RequestFailed`, once that code is confirmed against the specification                                                                                                                                | Decided by the maintainer; recorded here                                                     |
| Only a saved `ferrocup.toml` is consulted for settings. The unsaved text of a `ferrocup.toml` that is open in the editor is never used to format a document                                                                                                                                      | Decided by the maintainer; recorded here                                                     |
| From milestone 7, the problems of a `ferrocup.toml` are also answers to requests for diagnostics, as a Java file's findings are. Published problems are kept for an editor that makes no such requests                                                                                           | Decided by the maintainer; recorded here                                                     |
| From milestone 7, when a `ferrocup.toml` changes, the server checks again the open Java files it applies to, and the diagnostics shown for them are brought up to date                                                                                                                           | Decided by the maintainer; recorded here                                                     |
| In milestone 5 the server sends only the problems of `ferrocup.toml`. Each carries its severity, its range in the unit agreed with the editor, its message, Ferrocup's code for it, and `ferrocup` as the source                                                                                 | Decided by the maintainer; recorded here                                                     |
| The diagnostics of a file are checked when it opens and after each change, and cleared when it closes. This holds for a Java file and for a `ferrocup.toml` alike. A file that is not open has none                                                                                              | Decided by the maintainer; recorded here                                                     |
| The server does not tell the extension the state of each document in milestone 5. That is decided in milestone 7, with the report of a file that cannot be linted, which needs the same message                                                                                                  | Decided by the maintainer; recorded here                                                     |
| The server's number of threads is not a key of `ferrocup.toml`, and not the command-line option that sets it for `ferr fmt`. How it is set is decided in this document                                                                                                                           | Decided by the maintainer; recorded in the design document for the engine                    |
| A request whose text changes before it is answered: the server drops the answer, because the text it was for is gone                                                                                                                                                                             | Decided by the maintainer; recorded here                                                     |
| The new text of the server's edits has the configured line ending. An editor's extension may keep it or change it, as that editor needs                                                                                                                                                          | Decided by the maintainer; recorded here                                                     |
| The server formats the text the editor hands it. An editor may change what is on disk before it hands the text over, such as by decoding it or by removing a byte-order mark, and the server does not check for that                                                                             | Decided by the maintainer; recorded here                                                     |
| A failure on one piece of work that the server survives, by a worker's panic or by a result that says Ferrocup itself failed, does not change the code the server ends with: 0 after a `shutdown` and 1 without one. 101 is for a failure that ends the server                                   | Decided by the maintainer; recorded here                                                     |
| `ferr lsp --help` ends with code 3 when the help could not be written                                                                                                                                                                                                                            | Decided by the maintainer; recorded here                                                     |
| From milestone 7 the findings of a Java file are answers to the editor's requests for diagnostics. The editor asks when a file opens and after each change, and drops what it shows when the file closes, so the rule for diagnostics holds as a person sees it                                  | Decided by the maintainer; recorded here                                                     |
| The problems published for a `ferrocup.toml` that is let go are cleared. When one message makes the server let go of every open document, one notice is shown, and not one for each                                                                                                              | Decided by the maintainer; recorded here                                                     |
| The number of workers follows the rules of `--threads` on the command line: a whole number with no upper limit, where `0`, or no option, gives the number the system says it can run at once. A value that is not a whole number is a mistake, and the server answers `initialize` with an error | Decided by the maintainer; recorded here                                                     |

## Decisions

Facts about the protocol below are those of the Language Server Protocol specification, version
3.17, and name the message they belong to. Anything that is not certain says that it is to be
confirmed against the specification.

### Only the protocol's own messages

In milestone 5 the server sends and reads only messages that the protocol defines. It adds no
message of its own.

The one thing of Ferrocup's own is a number in the server's answer to `initialize`, the version of
its protocol, as "The opening exchange" says. It is a member of an answer the protocol defines, in
the place the protocol leaves for a server's own additions, and not a message.

**Why:** any editor with a language client can then run `ferr lsp` with no knowledge of Ferrocup. A
client that does not know the number loses nothing by ignoring it. A message of Ferrocup's own, such
as a state for each document that an extension shows, was considered. It is left as an open
question, because every editor's extension would have to learn it.

### The messages

The full list for milestone 5. A message that is not listed is handled as "Messages the server does
not know" says.

| Direction        | Message                                                   | What the server does with it                                   |
| ---------------- | --------------------------------------------------------- | -------------------------------------------------------------- |
| Editor to server | `initialize`, `initialized`                               | The opening exchange                                           |
| Editor to server | `shutdown`, `exit`                                        | The end                                                        |
| Editor to server | `textDocument/didOpen`, `didChange`, `didClose`           | Keeps the open documents in step                               |
| Editor to server | `textDocument/formatting`, `textDocument/rangeFormatting` | Formats                                                        |
| Editor to server | `$/cancelRequest`                                         | Drops the request it names                                     |
| Server to editor | `client/registerCapability`                               | Says which documents it formats                                |
| Server to editor | `textDocument/publishDiagnostics`                         | The problems of an open `ferrocup.toml`                        |
| Server to editor | `window/logMessage`, `window/showMessage`                 | What a person should be able to read, and the little they must |

This answers the roadmap's question for milestone 5. Beyond the requests the roadmap lists, the
server needs `initialized` and `exit`, `$/cancelRequest`, `client/registerCapability`, and
`textDocument/publishDiagnostics` with the two `window/` notices.

### The framing of messages

A message is a header and a body. The header is lines that end with a carriage return and a line
feed, then an empty line. The `Content-Length` line gives the length of the body in bytes. The body
is JSON in UTF-8.

- **Reading.** A header name is compared without regard to case. A line that ends with a line feed
  alone is accepted. A `Content-Type` line, and any other line of the form `Name: value`, is read
  and ignored. The last `Content-Length` line wins.
- **Limits.** A header line is at most 1,024 bytes, its line ending included. A body is at most 64
  MiB. The maintainer decided both. They change only when the server's benchmarks, or a real
  editor's messages, give a reason. A length is refused before any of the body is read, so a wrong
  length never makes the server allocate what it says.
- **A frame that cannot be read ends the server.** That is a header line that is too long or has no
  colon, a header with no usable length, a length over the limit, or input that ends inside a frame.
  The stream is then at an unknown place, so nothing after it can be trusted. The reason goes to
  standard error.
- **The end of the input between two frames is not an error.** It stops the server, as "The end, and
  the exit codes" describes.
- **Writing.** Each message is written whole, as `Content-Length`, the empty line and the body, and
  is flushed at once. Only one thread writes.

**Why end the server on a body that is too large,** and not skip it: the skipped message may have
been a change to any open document, so every document would have to be let go anyway. Ending is
simpler, and the editor starts the server again and sends its documents again.

**The fuzz target** reads arbitrary bytes as a stream of frames until the reader gives an error or
the end. It checks that the reader never panics, never reads past a body's length and never holds
more than the limit, and that each body it gives back, written again, reads back the same. It
arrives with the framing, as [the architecture document](../architecture.md#how-fuzzing-is-done)
asks.

### What is read from a message

The server reads only the fields it uses, and reads a message in two steps: first the JSON, then the
fields. A field it does not use is never looked at, whatever its value.

**Why:** an editor's odd or newer value in a field that Ferrocup does not need must not stop
formatting. The types come from `gen-lsp-types`, and a type that reads a whole message would refuse
such a value. So the server takes each field it uses out of the JSON, and uses the crate's types for
those fields and for what it writes.

### Messages the server does not know, and messages at the wrong time

| What arrives                                                            | What the server does                                                                                            |
| ----------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| A body that is not JSON                                                 | Answers `ParseError` with a null id, and lets go of every open document                                         |
| JSON that is not a request, a notice or an answer, such as a batch      | Answers `InvalidRequest` with a null id, and lets go of every open document                                     |
| A request before `initialize`                                           | Answers `ServerNotInitialized`                                                                                  |
| A notice before `initialize`, other than `exit`                         | Dropped                                                                                                         |
| A second `initialize`                                                   | Answers `InvalidRequest`                                                                                        |
| A request after `shutdown`                                              | Answers `InvalidRequest`                                                                                        |
| A notice after `shutdown`, other than `exit`                            | Dropped                                                                                                         |
| A request with a method the server does not answer                      | Answers `MethodNotFound`. If the method is one of the three about open documents, it lets go of every one first |
| A notice with a method the server does not know                         | Dropped                                                                                                         |
| A request whose id is still being answered                              | Answers `InvalidRequest`                                                                                        |
| An answer from the editor to `client/registerCapability`, with an error | One line in the log                                                                                             |

A message is a request or a notice when its method is a string, and an answer when it has an id and
a result or an error. The id of a request is a string or a whole number, as the specification says.
A request with another id is no request, and is answered with a null id.

A body that is not JSON may have been a change to a document. The server cannot know which, so it
lets go of all of them, as "Keeping open documents in step" describes. It does the same for each
other message that may hold a change it cannot make. Those are JSON that is no message, such as a
batch, a `didOpen`, `didChange` or `didClose` that does not say which document it is about, and one
of the three sent as a request, which is refused.

### The opening exchange

From the parameters of `initialize` the server reads three things: `general.positionEncodings`, the
`dynamicRegistration` of `textDocument.formatting` and `textDocument.rangeFormatting`, and the
number of workers in `initializationOptions`, when the editor sends one. It reads no root folder and
no workspace folder: the settings of a document follow from the document's own path.

Its answer gives:

- `positionEncoding`, as the next section says;
- `textDocumentSync`, with `openClose` true and `change` set to incremental;
- `documentFormattingProvider` and `documentRangeFormattingProvider`, true, unless the editor allows
  both to be registered later, as described below;
- `serverInfo`, with the name `ferrocup` and Ferrocup's version;
- the version of Ferrocup's own protocol, as described at the end of this section.

After `initialized` the server sends one `client/registerCapability` request with two registrations,
if the editor said it allows both: `textDocument/formatting` and `textDocument/rangeFormatting`,
each with a document selector that names the scheme `file` and the language `java`. One request
registers both, so an editor that allows only one of them gets the plain capability for both.

**Why register formatting with a selector:** the editor also sends the server each open
`ferrocup.toml`, so that its problems show as a person types. Without a selector the editor would
take Ferrocup for a formatter of that file too. The selector names the scheme because only a `file`
document has a path, so the editor is not told that Ferrocup formats a document it cannot format. An
editor that cannot register later gets the plain capability, and a request to format a
`ferrocup.toml` is answered with no edits.

**The protocol version.** The maintainer decided that `ferr lsp` reports the version of its own
protocol in the opening exchange, so that an extension can decide whether it works with a server
without a list of versions of `ferr`.

- **It is one whole number,** and the first is 1. It is not the version of the Language Server
  Protocol and not the version of `ferr`, which `serverInfo` carries.
- **It covers everything an extension relies on from `ferr lsp`** beyond the editor protocol itself:
  which messages the server sends and answers, what its initialization options mean, any member of
  Ferrocup's own, and what its edits hold, such as their line endings.
- **It is raised by a change that an extension made for the earlier number cannot work with.** A
  change that such an extension can ignore does not raise it. A change that raises it is a change to
  what `ferr` promises its users, and its change says so.
- **It is the member `protocolVersion` of `experimental`,** in the capabilities of the answer to
  `initialize`. The specification leaves `experimental` to each server. The name is a placeholder
  that the maintainer approved. Every editor's extension reads it, so it is permanent from the first
  release on.
- **The server does nothing with the number but report it.** It refuses no editor. An extension that
  does not work with the number stops the server, as the design document for the VS Code extension
  describes, and an editor that runs `ferr lsp` with no extension of Ferrocup's ignores it.

### The unit for positions

If `general.positionEncodings` holds `utf-8`, the server answers `positionEncoding: "utf-8"`.
Otherwise it answers `utf-16`, which the protocol requires every editor to support. A position's
`character` is then a count of bytes, or of UTF-16 code units, from the start of the line. The unit
is fixed for the life of the server.

**Why:** Ferrocup's positions are byte offsets, so UTF-8 needs no counting within a line and cannot
land inside a character by a counting mistake. UTF-32 is never chosen: it gives nothing that UTF-8
does not.

The server does no counting itself. `ferrocup_text` turns a line and a column in either unit into an
offset, and back. For a document it holds, the server uses the index of lines and the conversions
that `ferrocup_text` offers over any string, because a held document may be text that source text
refuses. They are the same code that source text uses. A line ends at a line feed, a carriage
return, or a carriage return followed by a line feed, which is both Ferrocup's rule and the
protocol's. A line terminator written as a Unicode escape starts no new line, for the editor or for
Ferrocup.

### Turning a document's address into a path

The editor names each document by a URI. A file's settings come from the `ferrocup.toml` above it,
so the server needs a path.

- **Only the `file` scheme gives a path.** The scheme is compared without regard to case. A document
  with another scheme, such as one that was never saved, has no path, so no settings apply to it and
  it is never formatted.
- **A URI with a query or a fragment gives no path.**
- **The host** may be empty or `localhost`. Any other host gives a path only on Windows, where
  `file://host/share/x` is the share `\\host\share\x`. But a host that is `.` or `?`, or that holds
  a slash, a backslash or a colon once decoded, gives no path, because `\\.\` and `\\?\` start a
  path that can name a device. An address with no share gives none either.
- **The form with no host,** `file:/x`, is read as `file:///x`. RFC 8089 allows it, in section 2.
- **Percent escapes are decoded** in the host and the path, as section 2.1 of RFC 3986 describes
  them. A broken escape, bytes that are not UTF-8 once decoded, or a NUL give no path.
- **On Windows,** when the host is empty or `localhost`, the decoded path must start with a drive:
  `/C:/x` is `C:\x`. The escapes are decoded first, so `file:///c%3A/x` names the same file. Such a
  path with no drive gives no path, because it would depend on the current drive.
- **Nothing is looked up.** The path is not made canonical, and no link is followed. Turning an
  address into a path touches no file.
- **The other direction is never needed.** The server names only documents that are open, so it
  makes no address from a path.

- **A document that is open is always named by the URI the editor gave it,** character for
  character, in everything the server sends about it.

The functions are written in `ferrocup_lsp`, with no crate for URIs.

**Why:** the server reads one kind of URI and writes one kind. The rules fit on a page and are
tested on each platform. A general URI crate would be a dependency for the one scheme used.

### Keeping open documents in step

The server keeps, for each open document, the URI as the editor wrote it, the version the editor
gave, and the text. The text is shared with the work that reads it and is never changed in place: a
change makes new text.

- **`didOpen`** stores the text and the version. A document that is opened again without being
  closed is replaced, and the log says so.
- **`didChange`** applies its changes in order, each to the text the one before it left. A change
  with a range replaces that range. A change without one replaces the whole text. Then the version
  is set.
- **`didClose`** drops the document.
- **A column past the end of its line** means the end of the line, before its line ending, as the
  protocol says of a `Position`.
- **Text the engine would refuse is still held.** Text that starts with a byte-order mark, for
  example, is the editor's text all the same, and later changes are applied to it like any other,
  through the conversions of `ferrocup_text` over any string. The engine refuses it when asked to
  format, and words the refusal as it does for a file.

**A document is let go when the server can no longer be sure of its text.** That is: a message about
it that cannot be read, a change for a document that is not open, a version that is not higher than
the one held, a range whose end is before its start, or a position inside a character. The two ends
of a range are compared as the editor wrote them, before a column past the end of its line is taken
for that end. A change whose `range` is null is one that cannot be read. The server drops the text,
writes one line to the log, and shows one `window/showMessage` warning that names the document and
says to close it and open it again. Until the editor opens or closes it again, later changes to it
are dropped without a word, and a request to format it is answered with an error. The problems
published for a `ferrocup.toml` that is let go are cleared, with an empty list, because the server
no longer holds the text they were for. When one message makes the server let go of every open
document, it shows one notice, which says that every open document must be closed and opened again,
and not one for each document. The maintainer decided both.

**What a change costs.** Each change of a `didChange` copies the text and works out its lines again,
on the loop. That is nothing for typing. A message with thousands of changes to a large file is
slow: 1,000 changes to a text of 500 kB took 0.4 seconds in a release build on an Apple computer,
and 10,000 took 4. It stays so until the server's benchmarks, or a real editor's messages, give a
reason to keep the lines up to date in place.

**Why:** an edit computed from text that differs from the editor's damages unsaved work. Formatting
that stops and says so is the safer failure. For the same reason a change to this code, or to the
code that converts positions, is a high-risk change, as the maintainer decided.

**Why incremental changes,** and not the whole text at each keystroke: a large file would be sent
whole on every keystroke. Positions have to be converted correctly in any case, for the edits the
server sends back. The whole-text alternative removes one way to fall out of step and stays a
fallback if the checks below ever find the incremental path wrong.

### Finding the settings for a document

Work for a document starts from a snapshot taken on the loop's thread: the document's path and its
text.

- **Settings come from the disk alone.** The maintainer decided that only a saved `ferrocup.toml` is
  consulted. Where the `ferrocup.toml` that applies to a document is open in the editor with changes
  that are not saved, those changes do not count until the file is saved.
- **Only `ferrocup_workspace` reads the disk.** The server gives it the document's path, and gets
  back the facts of the path: its settings or why it has none, and what leaves it out. The server
  reads no file itself, and hands the workspace no text.
- **The document's own text is the editor's,** whether or not a file is at its path. The engine
  takes it as a value, so nothing reads the disk for it. If two open documents name one path, each
  is formatted from its own text.
- **Nothing read from disk is kept between two pieces of work.** Each piece of work finds the
  settings again.
- **The server's current folder is never used.** Every path it works with is absolute, because it
  came from a URI.

**Why nothing is kept:** settings that are out of date format a file wrongly, and an editor is not
bound to tell the server about every file that changes. Reading a few small files for each request
is cheap next to formatting. Whether it stays cheap enough is measured in this milestone, by the
server's benchmarks.

**What this means for property 6:** the server's edits give the bytes that `ferr fmt` gives for the
same text of the file. The configuration is the same by construction, because both read it from the
disk. Two things can make the text the server is handed differ from the file on the disk: changes to
the Java file that are not saved, and what the editor did to the file's bytes before it handed the
text over.

**Why the disk:** the editor then formats exactly as the command line would at that moment, and
nothing has to stand in for a file inside `ferrocup_workspace`. The problems of an open
`ferrocup.toml` are still shown as it is typed, as "Diagnostics, and the problems in
`ferrocup.toml`" says: that check runs on the text alone, through `ferrocup_config`. So a problem
can show for text that is not yet the settings in use, and it becomes so when the file is saved.

### Formatting a document, and a range

A request to format is work for one version of one document:

1. The loop takes the snapshot and the document's version, and hands the work to a worker.
2. The worker asks `ferrocup_workspace` for the facts of the path, and hands them, the text and the
   part asked for to `ferrocup_engine`.
3. The engine gives one of four results: the path is left out, the text was formatted and here are
   its edits, the file is left as it is and these diagnostics say why, or Ferrocup itself failed on
   the text.
4. The loop answers, unless the answer was dropped first, as "Staying responsive" describes.

- **The edits are the engine's,** each a byte range of the held text and the text that replaces it.
  The server changes nothing in them but the unit: each range becomes two positions in the unit
  agreed. The protocol asks that the ranges of one answer never overlap and all refer to the text
  before any of them is applied, which is how the engine gives them.
- **An edit never starts or ends between a carriage return and the line feed after it,** in the held
  text or in the text the edits give. An edit that would is widened to take the whole line ending:
  the character on the other side is added to its range and to its new text, before the unit is
  changed. Edits that touch are joined. So an edit that only puts a carriage return before a line
  feed that stays becomes one that replaces the line feed with both. There are two reasons. The
  protocol counts the two characters as one line ending, so the place between them has no position.
  And an editor that rewrites the line endings of new text must be given whole ones: a lone carriage
  return beside a line feed that stays would be taken for a line ending of its own.
- **The line endings in an edit's new text are the configured ones,** as the maintainer decided.
  What happens to them next is the choice of each editor's extension, which may keep them or change
  them. VS Code rewrites them to the document's own when it applies an edit, and the design document
  for the VS Code extension says what that extension does.
- **The text is the editor's.** The server formats the text it is handed, and reads no file from
  disk to compare. VS Code removes a byte-order mark, decodes UTF-16 and turns a byte that is not
  UTF-8 into U+FFFD before it hands a text over, so the server formats a file that `ferr fmt`
  refuses for its bytes. The maintainer decided that this is not checked.
- **A file that is formatted already** has no edits, and the answer is an empty list.
- **A file that is left out, or left as it is,** is answered with no edits too. The request did what
  was asked: Ferrocup decided that the file stays as it is.
- **A path whose facts cannot be read** is answered with no edits as well. That is when a
  `ferrocup.toml`, a `.gitignore` file or a folder the answer needs could not be read, and
  `ferrocup_workspace` gives an error in place of the facts. The error goes to the log, worded as
  the command line words it, as for a file that is left as it is.
- **`textDocument/rangeFormatting`** is the same work, with the request's range turned into a byte
  range. A range with a position inside a character is answered with `InvalidParams`. What the
  formatter does with a range belongs to the design document for the formatter. A range with nothing
  in it gives no edits.
- **A range that ends before it starts** is answered with `InvalidParams` too, compared as the
  editor wrote it, as for a change. The document is not let go, because a request changes no text.
- **A request has one range.** The server says nothing of requests with several, so an editor asks
  for each range on its own.
- **The options of the request are not read.** The size of a tab and the rest come from
  `ferrocup.toml` alone, so the editor's own settings cannot change the result.
- **A document with no path, one that is let go, or one that was never opened** is answered with an
  error and a message that says which. The server knows a `ferrocup.toml` by the last name of its
  path, and takes any other open document for a Java file. The error code is `RequestFailed`, which
  the specification defines for a request that is well formed and could not be carried out.
- **A result that says Ferrocup itself failed** is handled as a worker's panic is, as "Staying
  responsive" describes: the request is answered with `InternalError`, the log says that it is a bug
  in Ferrocup and where to report it, and the server stays up.

### How the server says a Java file was not understood

It says so in the log, and nowhere else. When a request to format leaves a file as it is, the server
sends `window/logMessage` with the engine's diagnostics, worded as the command line words them: the
file, the line and column, the message and its help. A file that is left out gets one line that
names what leaves it out: the line of a `.gitignore` file, the entry of `exclude`, or `include`.
Nothing is marked on the file's text, and no notice pops up.

A file that is left as it is is logged as an error, a `.gitignore` file that is a link and so is not
read as a warning, and a file that is left out as information. An editor's log can then be filtered
by them. `ferr fmt` says nothing of a file on standard input that is left out, because an editor may
show what it says. The log is only read by a person who looks for the reason, so the server says it
there.

**Why not a notice that pops up:** the request does not say whether a person asked for it or a save
did. With format on save, a file that is half typed would raise a notice at every save.

**Why not an error answer:** what an editor does with an error to a request to format is the
editor's choice, and may be a notice at every save. The file being left as it is is the answer.

**What this leaves open:** a person who formats a file and sees nothing happen has to open the log
to learn why. A state for each document, shown by the extension, would fix that at the cost of a
message of Ferrocup's own. It is an open question below, and milestone 7 meets the same need for a
file that cannot be linted.

### Diagnostics, and the problems in `ferrocup.toml`

The maintainer decided one rule for every file the server shows diagnostics for: they are checked
when the file opens and after each change, and cleared when it closes. A file that is not open has
none. The rule holds for a Java file and for a `ferrocup.toml` alike.

In milestone 5 only a `ferrocup.toml` has diagnostics, which are its problems. A Java file has none
until milestone 7 brings findings, because the server shows no syntax errors. The problems of a
`ferrocup.toml` are sent with `textDocument/publishDiagnostics`, since requests for diagnostics do
not exist before milestone 7.

- **Which files.** Each open `ferrocup.toml`, and no other.
- **From which text.** The text the editor holds, so a problem shows as it is typed.
- **When.** When the file opens, and after each change to it.
- **What is sent.** One protocol diagnostic for each problem `ferrocup_config` shows, which is at
  most 100 and one that says how many more there are: its range in the unit agreed, its severity,
  Ferrocup's code for it, whose form the design document for the configuration gives, the source
  `ferrocup`, and the message the command line prints with its help on the lines after. A problem
  with no place in the text is put at the start of the file. The one that says how many more there
  are has no place and no code. The notice carries the document's version.
- **By whom.** A worker looks for the problems, as "Staying responsive" says of everything that
  parses. When the text changes before it is done, its result is dropped, so a person who types
  quickly sees the problems of the text they stop at. When Ferrocup itself fails on the text, an
  empty list is sent, because what is shown is for a text that is gone.
- **Clearing.** When the file closes, an empty list is sent.
- **After `shutdown`** none is sent.

The server keeps nothing for this beyond the open documents themselves, and asks the editor to watch
no file. A change on disk to a file that is open reaches the server as a change to the document,
when the editor takes the new text in.

**What a person does not see:** a mistake in a `ferrocup.toml` that is not open. A Java file beneath
it is left as it is when it is formatted, and the reason goes to the log. How a person is told
without opening the log is an open question below, for milestone 7.

A problem that belongs to no `ferrocup.toml`, such as a Java file with none above it, is not a
diagnostic. It is one of the reasons a file is left as it is, and goes to the log.

### Staying responsive

Three kinds of thread, and no async runtime:

- **One thread reads.** It reads frames from the input and passes each body on. It does nothing
  else, so the server always takes what the editor sends.
- **One thread is the loop.** It owns all state: the stage of the protocol, the open documents and
  the work in progress. It handles messages in the order they arrived, and the results of work as
  they come, through one channel. It is the only thread that writes.
- **A few workers do the work.** Each is started with `STACK_SIZE` bytes of stack, the one constant
  of `ferrocup_java_syntax`, because the engine parses and formats on it, and both recurse. Their
  number follows the rules of `--threads` on the command line, as the maintainer decided, because a
  worker is a thread that does the same work. The initialization option is `workers`, which the
  extension fills from its setting `ferrocup.workers`. It is a whole number with no upper limit, and
  `0`, or no option, gives the number the system says it can run at once. A value that is not a
  whole number is a mistake, as it is on the command line: the server answers `initialize` with
  `InvalidParams` and a message that names the option, and waits for another `initialize`. That
  holds for null too, so an extension leaves the option out when it has no number. The server starts
  them itself, with `std::thread`. They are not the threads that `ferrocup_workspace` uses to walk
  many files: a server's work arrives one request at a time, and is answered in whatever order it
  finishes.

**When a worker is started.** A worker is started when a piece of work comes in and every worker
there is has one already, until there are as many as the number says. So a session that formats
nothing starts none, and a large number costs nothing until that much work comes in at once. When
the system starts no more threads, the workers there are do all the work. When it starts not even
the first, the request is answered with `RequestFailed`.

Applying a change to a document is done on the loop, in order, because every later message depends
on it. Everything that parses, formats or reads the disk is done by a worker.

Each piece of work has a number of its own and a flag. The rules for its answer:

- **The text changed.** When `didOpen`, `didChange` or `didClose` arrives for a document, or the
  document is let go, the loop answers every request still in progress for that document at once,
  with the error `ContentModified`, sets the flag, and drops the result when it comes. This is the
  decision recorded above: the edits would be positions in text the editor no longer has.
- **The editor cancelled.** On `$/cancelRequest` the loop answers the request it names at once, with
  the error `RequestCancelled`, sets the flag and drops the result. A cancel for a request that was
  answered already, or was never seen, is ignored.
- **Work that has not started is not started** once its flag is set. Work that has started runs to
  its end and its result is dropped by its number, so a late result is never taken for another
  request's.
- **The loop checks once more before it answers:** the document must still be open at the version
  the work read. The rules above already ensure it, and the check guards them.
- **A change to a `ferrocup.toml` on the disk drops nothing.** The answer is for the text of the
  Java file as it was when the request was read, and for the settings as the worker found them on
  the disk. Its edits still fit the text the editor has.

The specification advises against `ContentModified` when a server only finds a newer change among
the messages it has not handled yet, because a result for older text may still be of use. That is
not the case here: the server sends the error only once it has handled the change, and edits for the
older text would be applied to other text. In VS Code the error changes nothing and shows nothing,
as the test in a real editor showed. The same holds for `RequestCancelled`, `RequestFailed` and
`InternalError`. The last two leave a line in the log.

**A worker that panics does not end the server.** Library crates never panic, so a panic is a bug in
Ferrocup. The worker catches it at the edge of the piece of work. The request is answered with
`InternalError`. The same is done when the engine's result says that Ferrocup itself failed, which
is the same kind of bug without a panic. The panic's message goes to the log, with the words that it
is a bug in Ferrocup and where to report it, and the first one in a run is also shown with
`window/showMessage`. The alternative, ending the server with code 101, loses: one file that trips a
bug would then stop formatting for every file, each time it is saved. A panic on the loop or on the
reading thread does end the server with 101.

The log has each failure in the words that `ferr` itself uses for one, with the document it was
about. Only the last line differs: it asks for a report "with this message", because a person typed
no command. A backtrace, which `ferr` adds when `RUST_BACKTRACE` asks for one, is not in it. It is
reported even when nobody waits for the result any more, because it is a bug all the same.

**How the server gets the report of a worker's panic.** The design document for the command-line
frame has the frame's own panic hook put the place and the message of each panic into a list that
the frame owns, and print nothing. It also gives a command a way to take out of that list a panic
that the command caught and handled itself. The server uses it: `ferrocup_cli` hands that way to
`serve`, and when a worker's panic is caught, the server takes the panic's place and message out of
the frame's list and sends them to the log. The frame then reports nothing of that panic when the
server stops. A test has no frame, and hands in a function of its own.

**Such a failure does not change the code the server ends with,** as the maintainer decided. The
design document for the engine gives 101 to a run in which Ferrocup itself failed on a file, by a
panic or by a `Failed` result. It is written for a run over files, which ends when the files are
done. The server's code says how the server was stopped, and the failure was reported through the
protocol when it happened.

### Where the server's words go

- **Standard output** holds framed messages and nothing else.
- **`window/logMessage`** carries what a person should be able to read while the server runs: why a
  file was left as it is, a document that was let go.
- **`window/showMessage`** is used for two things only, each once: a document that was let go, and
  the first failure of a worker.
- **Standard error** carries what cannot go through the protocol: anything before `initialize` is
  answered, the reason a stream broke, and a crash of the server itself. A failure of a worker that
  the editor can no longer be told of, because it came after `exit` or because the editor is gone,
  goes there too.

`ferrocup_lsp` writes none of this to the process's streams itself. Its one entry point takes the
streams, a place to send diagnostics and a way to take the report of a panic, which "Staying
responsive" describes, and `ferrocup_cli` hands it the real ones:

```rust
pub fn serve(
    input: impl Read + Send + 'static,
    output: impl Write,
    log: impl FnMut(Subject<'_>, Diagnostic),
    take_panic: impl Fn() -> Option<PanicReport> + Send + Sync + 'static,
) -> Stopped;

pub enum Stopped {
    AfterShutdown,
    WithoutShutdown,
    StreamBroken,
}
```

`PanicReport` is a type of this crate that holds the place and the message of one panic. The frame
of `ferr` is in a crate below this one, so this crate cannot name the frame's type: `ferrocup_cli`
makes a `PanicReport` from what its list holds.

**Why:** the whole server can then be driven in a test, in the test's own process, with no binary
and no pipe. The reading thread is never joined, because a thread that waits for input cannot be
interrupted. It ends with the process.

### The end, and the exit codes

- **`shutdown`** is answered with null, and after it only `exit` is acted on. A request that came
  before it is still answered.
- **A message about a document after `shutdown`.** No editor should send one, and it is dropped. But
  the text of a document may be another one by then, so from there on every request to format that
  is still in progress is answered with `ContentModified`, and never with edits. The same holds
  after a message that cannot be read.
- **`exit`** sets the flag of all work in progress, waits for the work that has started, writes
  nothing more, and returns.
- **The input ends without `exit`.** No new message can come, so the work already asked for is
  finished and answered, and then the server returns as if `exit` had come. A write that fails then
  does not change the code: the editor has gone, and the code says how the server was stopped.

The product document gives the codes of `ferr lsp`. This document adds what each one covers:

| Code | What it covers                                                                                                                                                                                                                     |
| ---- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0    | The server was stopped after a `shutdown`: by `exit`, or by the end of the input                                                                                                                                                   |
| 1    | The server was stopped without a `shutdown`: by `exit`, or by the end of the input                                                                                                                                                 |
| 3    | The stream of messages is broken when a frame could not be read, or a write to standard output failed. Help that could not be written is such a write. The same code is given when the system does not start the thread that reads |

Code 1 is taken by the protocol, so a mistake in the arguments cannot have the number it has from
`ferr` with no command.

### The `ferr lsp` command

`ferr lsp` takes no arguments. It accepts `--stdio`, which changes nothing, because language clients
commonly pass it. The VS Code extension does not. `ferr lsp --help` prints help, and ends with code
3 when the help could not be written. Any other argument is a mistake, with code 2, and so is a
second `--stdio`, as an option given twice is for every command.

The help says:

```text
Runs the language server on standard input and standard output. An editor starts it.

Usage: ferr lsp [--stdio]

Options:
      --stdio  Changes nothing: it is taken because many editors pass it
  -h, --help   Print this help
```

The command hands `serve` the process's standard input and output, sends each diagnostic through the
one layer that all of `ferr`'s output goes through, to standard error, and turns `Stopped` into the
exit code. Standard input and output are used as bytes on every platform. That no line ending is
changed on the way on Windows is to be confirmed by the tests of the built binary.

### The benchmarks

The server is timed through `serve`, in the benchmark's own process, with one message sent at a
time, such as a request to format a document, a request to format a range or a change to a document.
Each is timed from the message going in to its answer coming out. The design document for the
benchmarks says how, on which inputs, and what is worked out from the numbers. A benchmark is a
check that is asked for, and it sets no threshold.

The benchmarks rely on one rule above: the loop handles messages in the order they arrived. A notice
has no answer, so the benchmark of a change sends a request with a method the server does not know
after it. The `MethodNotFound` error that answers it shows that the change was applied.

### What milestone 7 adds, and what is kept open for it

Milestone 7, Linter, revises this document for findings and fixes. Nothing above stands in its way:

- **A request for diagnostics and a request for code actions are work for one version of one
  document,** like a request to format, so the rules of "Staying responsive" hold for them as they
  are.
- **A finding becomes a protocol diagnostic by the same conversion** as a problem of
  `ferrocup.toml`.
- **A fix is an edit to the held text,** converted as a formatting edit is, and the engine decides
  which fixes are offered.
- **Findings are answers to requests,** as the maintainer decided. The editor asks when a file opens
  and after each change, and drops what it shows when the file closes. So the one rule for
  diagnostics holds as a person sees it, and the server publishes nothing for a Java file.
- **The problems of `ferrocup.toml` become answers to requests too,** as the maintainer decided.
  Both kinds of file then get their diagnostics one way, and the editor does the clearing when a
  file closes. The server goes on publishing them for an editor that makes no such requests.
- **A change to a `ferrocup.toml` brings the open Java files up to date,** as the maintainer
  decided. Each open Java document that the changed file applies to is checked again, and the
  diagnostics shown for it are replaced by the new ones. Findings are answers to requests, so the
  server does this by asking the editor to make its requests again, with the protocol's request to
  refresh diagnostics, `workspace/diagnostic/refresh`. That request names no document, so the editor
  asks again for every open document, and the answers for the ones the file does not apply to are
  the same as before. What an editor that does not support the request is sent is to be confirmed
  against the specification. A change means a change to the saved file, because only a saved
  `ferrocup.toml` gives settings. How the server learns of one is an open question below.

## How it is checked

The server carries the editor half of property 6 of
[the architecture document](../architecture.md#how-correctness-is-shown), and its framing carries
property 2 for the input it reads.

| Check                         | What is run, and against what                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         | Kind                                                        |
| ----------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------- |
| Framing                       | Unit tests of the reader and the writer: each limit, each broken header, input cut at every byte, input that arrives one byte at a time                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | Default test                                                |
| Framing, fuzzed               | The fuzz target described above                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | Asked for: 30 seconds while it changes, 3 minutes when done |
| Addresses                     | Unit tests of a URI turned into a path, on each platform's forms, and a property test that a path, written as a URI by the test's own encoder, comes back as the same path                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | Default test                                                |
| Documents in step             | A property test: a random text and a random run of changes, in each unit, applied by the server and by a second applier written apart from `ferrocup_text`, which works on a list of characters. The two texts must be equal, or the server must have let the document go                                                                                                                                                                                                                                                                                                                                                                             | Default test                                                |
| Sessions                      | Scripts of messages run through `serve` in the test's process, each with the messages the server must send and how it stops: the opening and the end, the protocol version in the answer to `initialize`, every row of the table of unknown and mistimed messages, changes, a request the server does not know that follows a change and is answered after it, formatting, a range, a cancel, a change that overtakes a request, a document that is let go for each reason, the problems of a `ferrocup.toml` as it is opened, typed in and closed, a document formatted while its `ferrocup.toml` is open with unsaved changes, which must not count | Default test                                                |
| Sessions, fuzzed              | A second fuzz target sends any run of messages and checks that the server never panics or hangs, that its output is well-framed JSON, that no request is answered twice and each is answered unless the server stopped first, that a document is let go when a model of the editor says so and at no other time, and, once an answer can show it, that no document's held text differs from the model's                                                                                                                                                                                                                                               | Asked for, as the first                                     |
| The same bytes as `ferr fmt`  | Tests that start the built `ferr` and speak the protocol to it. For each input of the formatter's own tests, in a folder made for the test: `ferr lsp` is asked to format, the edits are applied by the test's own applier, and the bytes are compared with what `ferr fmt` gives for the same text. Run in both units, for a document and for a range                                                                                                                                                                                                                                                                                                | Default test, on all three platforms                        |
| The same decision             | The same tests, for files that are left out or left as they are: a syntax error, a path with no `ferrocup.toml`, a `ferrocup.toml` with a mistake, a `ferrocup.toml` that cannot be read, an ignored file. The server must give no edits where `ferr fmt` leaves the file unchanged. One session has its `ferrocup.toml` written, changed, broken and removed between its requests, and each answer must follow what is on the disk then                                                                                                                                                                                                              | Default test                                                |
| The same bytes, on the corpus | The comparison with `ferr fmt` over the fetched corpus                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | Asked for                                                   |
| Exit codes                    | The built `ferr lsp` stopped in each way the table of codes lists, and given arguments it cannot use                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | Default test                                                |
| Deep nesting                  | The built `ferr lsp` is asked to format a document nested to the parser's limit, and one nested one level past it. The first is formatted, and the second is left as it is. This is the architecture document's test that the workers were started with the one stack size. It shows that only if the same input overflows a thread of the default size, which it does in a build with no optimization: `just parser-limits` runs it on one                                                                                                                                                                                                           | Default test                                                |
| The benchmarks                | The exchanges that the design document for the benchmarks lists, timed through `serve` in the benchmark's process, and read against earlier numbers by a person                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | Asked for                                                   |

The tests of the built binary need no network, no JVM and no editor. The test in a real VS Code
belongs to the design document for the VS Code extension. It also confirms, on each platform, that
the server stops by itself when the editor is stopped without a shutdown.

## What was consulted

- Ferrocup's product document, architecture document and roadmap.
- The Language Server Protocol specification, version 3.17, and the JSON-RPC 2.0 specification, for
  the messages named above. No copy was open while this document was written: each fact taken from
  them was written without it, and each is still checked against the specification when its code is
  written. The points marked "to be confirmed" are the ones that are not certain. When formatting
  was written, the specification was open for the codes of errors, positions and edits,
  `initialized`, `client/registerCapability`, `shutdown` and `exit`.
- RFC 3986, section 2.1, for percent escapes. RFC 8089 describes the `file` scheme and its forms for
  Windows paths: the sections are to be cited where the code is written.
- The crates.io metadata and the documentation of `gen-lsp-types` 0.11.0, and the metadata of what
  it depends on, for the row on it in "The options for the message types". For comparison,
  `lsp-types` 0.97.0: the MIT license, last released in June 2024, with `bitflags`, `fluent-uri` and
  `serde_repr` beyond `serde` and `serde_json`. No source was read and nothing was built for that
  comparison.
- The source of `gen-lsp-types` 0.11.0, under the MIT license, for the types it declares, when the
  server's messages were written. Its functions that build a whole message panic when a value cannot
  be written, so the server builds each message itself.
- No tool was run for this document. What VS Code does to a document's text and to an edit is taken
  from the run that the design document for the VS Code extension records.

## Open questions

| Question                                                                                                                                                 | Decided in                    | Recommendation                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| -------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| How does the server tell the extension the state of each document, so that a person sees why a file was not formatted or linted without opening the log? | Milestone 7, Linter           | None yet. It needs a message of Ferrocup's own, which every editor's extension would have to learn                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| Is finding the settings again for each piece of work fast enough?                                                                                        | Milestone 5, Editor           | Measure it, with the benchmarks that the design document for the benchmarks names for it. Keep nothing unless the measurement shows a need                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| How does the server learn that a saved `ferrocup.toml` changed, so that it can bring the open Java files up to date?                                     | Milestone 7, Linter           | Ask the editor to watch files named `ferrocup.toml` and to tell the server of each change. That covers a save from any program, where a notice of a save covers only a file open in the editor. A plain pattern is thought to cover only the folders open in the editor, which is to be confirmed, and the `ferrocup.toml` that applies may lie above them. So the server also asks for the folder of each `ferrocup.toml` in use, where the editor supports a pattern relative to a folder. It ends the rule that the server asks the editor to watch no file, from milestone 7 on |
| How are results kept up to date as files change in an editor, once rules need a whole project?                                                           | Milestone 8, Project analysis | None yet. It is the roadmap's question for that milestone, and it may end the rule that nothing is kept                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |

### The options for the message types

The maintainer chose `gen-lsp-types`. The table is kept as the record of what was weighed.

Milestone 5 needs about twenty small types: positions, ranges, edits, the parameters of the messages
listed above, and a diagnostic. Milestone 7 adds about as many again.

| Option                                                                     | What it gives                                                                                                                                                                                                                                                   | What it costs                                                                                                                                                                                                                                                                                                                                                                                                                  |
| -------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| A crate that has the protocol's types                                      | Every name and field as the specification has it, and the types of milestone 7 with no further work                                                                                                                                                             | A dependency and what it depends on, each with a license to check. Types that read a whole message refuse one whose unused field has an odd value, so the server would still pick out only the fields it uses, as this document asks                                                                                                                                                                                           |
| `gen-lsp-types`, a crate of types generated from the protocol's meta model | The same as any crate of the protocol's types. Its only dependencies in a default build are `serde`, with `derive`, and `serde_json`, which are approved here already. It has no build script. Two features that are off by default bring `url` or `fluent-uri` | One new crate, under the MIT license alone, so it goes into the notices of `ferr licenses`. It was first published in April 2026, has had twelve versions since, has one owner, and is at 0.11.0, so a new version may change its types. Its documentation does not say which version of the specification it covers: the newest `@since` tag seen is 3.18.0. The cost above of types that read a whole message holds here too |
| The types written by hand, with `serde`                                    | No new dependency. Each type holds only the fields the server uses, so the rule on reading is met by the type                                                                                                                                                   | A field's name can be mistyped, and only a test against a real editor finds it. Each new message is written and reviewed by hand                                                                                                                                                                                                                                                                                               |

With any of them the framing, the loop and the threads are Ferrocup's own. A crate that also
supplies a message loop is not among the options, because the rules of "Staying responsive" are the
heart of this design.
