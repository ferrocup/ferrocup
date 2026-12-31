# Product: what Ferrocup promises

This document says what Ferrocup is, who it is for, and what it promises them. It is the first of
the plan documents. Where another document disagrees with it, this one is right and the other
changes.

The formatter of `ferr` can be used, and the linter is not built yet. [The roadmap](roadmap.md)
gives the order it is built in.

## What it is

Ferrocup formats and lints Java code. It is one native binary, `ferr`, used from the command line,
in CI, and from an editor through a language server.

A playground, a page on Ferrocup's site, runs the same formatter in the browser, for trying it and
for sharing a small example. It sends nothing that a person types.

`ferr` runs without a JVM, and it never uses the network.

## Who it is for

Teams that format Java with google-java-format and lint it with Checkstyle or PMD, and want one fast
tool with one configuration file in their place.

## Priorities

They are strictly ordered. When two conflict, the earlier one wins.

1. **Correctness.** A tool that rewrites source code has to be trusted, and a tool that reports
   problems has to be believed.
2. **User experience.** Output and errors clear enough to act on, and the same result wherever
   Ferrocup is run.
3. **Performance.** Fast enough to run on every save and across a large codebase. Lexing, parsing,
   the parsing of documentation comments, formatting, linting and the language server are each
   measured. No threshold is set yet.

## The formatter

- **What is the formatter's and what is the linter's.** A change belongs to the formatter when it
  cannot change what the program does and can be decided from the syntax tree of one file. A change
  that may change the program, or that needs more than one file's tree, belongs to the linter, as a
  rule with a fix.
- **Formatting keeps the program.** An edit of the formatter never changes what the program does.
  The formatter changes layout: where lines break, how they are indented, and the space between
  tokens. Beyond layout it applies only safe rewrites, ones that cannot change what the program
  does, such as putting imports in order or reflowing a documentation comment. The style lists every
  rewrite it makes.
- **The style is the Google Java Style Guide's, as google-java-format applies it.** The formatter is
  built from
  [the style guide](https://github.com/google/styleguide/blob/c0dac57f2c52b7ddd228d5ffdf4040436f4d8880/javaguide.md)
  first, at the commit that link names, and google-java-format is run when the guide is not enough.
  The formatter's output is tested against google-java-format 2.0.0. Ferrocup runs that tool, and
  never reads its source. Where the guide and the tool disagree, neither is followed by default: the
  maintainer is asked, and the answer is written into the style. Where Ferrocup departs from the
  tool's style is listed in [the design document for the formatter's style](design/format-style.md).
- **The formatter has options.** They are keys of the `formatter` table of `ferrocup.toml`:

  | Key                                   | Values                     | Default            | What it sets                                                                          |
  | ------------------------------------- | -------------------------- | ------------------ | ------------------------------------------------------------------------------------- |
  | `indent-width`                        | An integer from 1 to 16    | `2`                | The number of spaces in one indent                                                    |
  | `line-width`                          | An integer from 1 to 1000  | `100`              | The longest line, counted in Unicode code points                                      |
  | `line-ending`                         | `"lf"`, `"crlf"` or `"cr"` | `"lf"`             | The line ending the formatter writes                                                  |
  | `sort-imports`                        | `true` or `false`          | `true`             | Whether imports are put in order                                                      |
  | `remove-unused-imports`               | `true` or `false`          | `true`             | Whether unused imports are removed                                                    |
  | `reorder-modifiers`                   | `true` or `false`          | `true`             | Whether modifiers are put in the style's order                                        |
  | `reflow-long-strings`                 | `true` or `false`          | `true`             | Whether long strings are reflowed                                                     |
  | `format-doc-comments`                 | `true` or `false`          | `true`             | Whether documentation comments are formatted                                          |
  | `remove-redundant-semicolons`         | `true` or `false`          | `true`             | Whether a semicolon that adds nothing is removed                                      |
  | `remove-empty-annotation-parentheses` | `true` or `false`          | `true`             | Whether an annotation's empty parentheses are removed                                 |
  | `remove-lambda-parameter-parentheses` | `true` or `false`          | `true`             | Whether the parentheses around a lambda's single parameter are removed                |
  | `sort-module-directives`              | `true` or `false`          | `true`             | Whether a module's directives are put in the guide's order                            |
  | `add-braces`                          | `true` or `false`          | `true`             | Whether braces are put around the body of every `if`, `else`, `for`, `do` and `while` |
  | `uppercase-long-suffix`               | `true` or `false`          | `true`             | Whether the suffix of a `long` literal is written `L`                                 |
  | `sort-doc-tags`                       | `true` or `false`          | `true`             | Whether the block tags of a documentation comment are put in the guide's order        |
  | `off-marker`                          | A string                   | `"@formatter:off"` | The content of the comment that turns formatting off                                  |
  | `on-marker`                           | A string                   | `"@formatter:on"`  | The content of the comment that turns it on again                                     |

  The three removals are on by default because google-java-format 2.0.0 makes each of them.

  Six rewrites follow the guide where google-java-format changes nothing. Four are in the table,
  each on by default because the guide asks for it: the order of a module's directives, braces, the
  uppercase `L`, and the order of block tags. Two more have no key yet, and neither is built before
  it has one: a special escape in place of an octal or a Unicode one in a literal, and one variable
  in a declaration with no C-style arrays. [The roadmap](roadmap.md#later-not-ordered) lists them
  among what comes later.

- **The line ending is an option.** The formatter writes the line ending the configuration names: a
  line feed, a carriage return followed by a line feed, or a carriage return. It never works out
  which one a file uses.
- **A comment can turn formatting off for a region.** A comment whose content is exactly
  `@formatter:off` starts a region that is left as written, and one whose content is exactly
  `@formatter:on` ends it. The region's line endings are the one exception: they become the
  configured one, so that a file has one line ending. Ferrocup has no marker of its own. A project
  can set another text for each, with `off-marker` and `on-marker`.
- **A file with a syntax error is reported and left as it is.** Ferrocup doesn't guess at the layout
  of code it could not read. In an editor, the syntax errors of a Java file are not marked on its
  text.
- **The result depends only on the file, the Java version and the configuration.** The configuration
  can give some paths other settings than the rest. The result is the same from the command line and
  from an editor, on every platform, at any number of threads. From an editor, the file is the text
  the editor hands over. What an editor does to a file before it hands the text over, or to an edit
  as it applies it, is the editor's, and Ferrocup does not check it. The playground gives the same
  result too, with two exceptions. A browser may lack the stack for code nested deeper than any
  ordinary code is, and the page then says so and formats nothing. And the page has no paths, so
  settings that the configuration gives to other paths do not apply there.
- **The first interrupt never cuts a write short.** When a run of `ferr fmt` that writes files is
  interrupted, it finishes the file it is writing, starts no other, and stops with exit code 5. A
  second interrupt ends it at once, with the same code, and the file it is writing may then be left
  part written.
- **`ferr fmt` formats files in place.** It can also check without writing, format text from
  standard input, and format a range of a file. For text from standard input, the option
  `--stdin-filepath` names the path the text belongs to, and that path decides which `ferrocup.toml`
  applies.

## The linter

- **A rule reports only what it can show.** When the answer depends on something Ferrocup can't see,
  such as a class it has no description of, the rule stays silent. It never guesses.
- **A rule may resolve a name from one file alone,** where no other file could change the answer.
- **Rules that need other names, or types, need a description of the project.** A build tool writes
  it: a model file that lists the project's sources, its dependencies and its JDK. Ferrocup runs no
  build tool. Until Ferrocup has an integration with a build tool, those rules can't be used.
- **A file that can't be linted is skipped and reported.** A file with a syntax error is one: no
  rule runs on it. So is a file that is refused for another reason, such as one that isn't UTF-8.
  Each skipped file is reported, and by default it changes the exit code. A file that a `.gitignore`
  file or the configuration leaves out is not such a skip, and is not reported.
- **A fix is applied only when a person asks for it.** From the command line, an option of
  `ferr lint` asks for fixes, and without it `ferr lint` changes no file. In an editor, a person
  picks the fix.
- **Only safe fixes are applied.** A safe fix is one that is known never to leave a syntax error. It
  may change what the program does, which an edit of the formatter never does. A fix that isn't
  known to be safe is not applied.
- **Fixing goes on until no fix is left, for up to ten rounds.** After each round of fixes the file
  is read and linted again, because one fix can uncover another finding. If a round leaves a syntax
  error, that round is dropped, the file keeps the last text that had none, and the failure is
  reported. The same is done when a round would leave a file that is too large. After the tenth
  round fixing stops, and any finding still left is reported like any other.
- **A comment can suppress a finding.** There are three kinds. One turns a rule off until its
  opposite turns the rule on again, some lines later. One turns a rule off for the next line. One
  turns a rule off for the line it is on. A comment names one or more rules, separated by commas,
  and may end with an explanation after `--`:

  ```java
  // ferrocup-disable rule-one, rule-two -- generated code
  // ferrocup-enable rule-one, rule-two
  // ferrocup-disable-next-line rule-one -- the name is part of a public interface
  int x = 0; // ferrocup-disable-line rule-one
  ```

  A comment that names no rule suppresses nothing. The word is the start of the comment's content,
  and is matched exactly. A finding is on the line its range starts on.

- **One option of `ferr lint` chooses the format of its output.** The default is the pretty format,
  written for a person to read. JSON is the only other format at first. A later format is a new
  value of the same option, and never a new option. In either format, the order files are reported
  in is not fixed.

## Java

- Ferrocup reads Java 8 through the newest release that is generally available.
- A file is read as one Java version, the one its `ferrocup.toml` names. Something newer than that
  version is an error that names the version it needs.
- A file is read as the Java compiler of its version reads it, and not as a newer compiler does when
  it is told to act as that version.
- Preview features are not supported.

## Files

- **A Java file is UTF-8.** A file that isn't is reported and left as it is.
- **A byte-order mark is refused.** A file that starts with one is reported and left as it is.
- **A file that is too large is refused.** A file of more bytes than a `u32` can count is reported
  and left as it is. So is a file that formatting would make that large.
- **A file may use any line ending.** A line ends with a line feed, a carriage return, or a carriage
  return followed by a line feed, and one file may hold more than one of them.
- **A line terminator written as a Unicode escape is read as Java reads it.** It ends a line where
  Java translates the escape, and it stays an escape in the file. One that is written half as an
  escape and half as bytes, such as an escaped carriage return before a line feed, is the exception:
  the formatter writes the configured line ending in place of all of it. It does not start a new
  line for a line number: the line number in a message counts the line endings in the file's bytes.
- **A file that a `.gitignore` file ignores is skipped.** Ferrocup reads the `.gitignore` files from
  a file's folder up to its root, and nothing else of Git's: not a person's global ignore file, and
  nothing inside a `.git` folder. A file's root is the closest folder, its own or one above it, that
  holds an entry named `.git`, whether a file or a folder. So a submodule is its own root, as it is
  for Git. Where no folder holds one, the root is the folder of the `ferrocup.toml` that applies to
  the file. Which files are skipped then depends only on the files, and is the same from the command
  line and from an editor, wherever `ferr` is run. A walk of folders differs in three ways from a
  file that is named, or open in an editor. It does not look inside a folder that is left out, so it
  never reaches a repository or a `ferrocup.toml` nested there, while a file inside it that is named
  or open is judged from its own root. It passes over symbolic links. And it does not enter a folder
  named `.git`. A command-line argument turns the skipping off.

## Configuration

- One file, `ferrocup.toml`, in TOML.
- The file closest to a Java file, in its folder or a folder above it, is the one that applies.
  Files further up are not read or merged.
- The Java version is a required key. Ferrocup doesn't guess it, because the same text can mean
  different things in different versions.
- The formatter's options are the keys of a `formatter` table, and the linter's settings are the
  keys of a `linter` table.
- Which files are included and which are left out is written in the syntax of a `.gitignore` file.
- A `ferrocup.toml` can set the Java version and the settings of the formatter and the linter for
  some of its paths, in the entries of an `overrides` list, whose paths are written in the same
  syntax.
- A project names the version of Ferrocup it uses in its `ferrocup.toml`, with the required key
  `ferrocup-version`, which holds one exact version. An editor's extension and a build tool read it
  there, so that every person and every CI run use the same version. They find it with a regular
  expression, and need no TOML parser for it. A `ferr` of another version reports that
  `ferrocup.toml` as an error, and does nothing to the files under it.
- `ferr config` prints the settings that apply to the path it is given, in TOML, as `ferrocup.toml`
  is written. A setting that the path's `ferrocup.toml` doesn't set is printed with its default
  value, and a comment in the TOML marks it as a default. It also says whether the path is left out,
  and by which: a `.gitignore` file, or the configuration.

## Exit codes

- **0 means success,** from every command.
- **Each command numbers its own exit codes, from 1 up.** The same number can mean different things
  from different commands, and the command that ran tells which.
- **101 means Ferrocup itself failed,** from every command. No command gives 101 another meaning.
- **`ferr lsp` exits 1 when it is stopped without a shutdown,** and 0 when it is stopped after one,
  as the editor protocol asks of a server. A failure on one piece of work, which the server reports
  and survives, does not change its code: 101 is for a failure that ends the server.
- **When more than one code applies to a run of `ferr fmt`, the highest is given.**
- **Output that can't be written is a failure, with one exception.** On Linux and macOS, a standard
  output that was closed, or opened for reading only, before `ferr` started is not seen as one. The
  output is lost, and the exit code is the one the run would have had without that. A full disk and
  a reader that has gone are seen.

| Command                      | 1                           | 2                                                                                                             | 3                                                               | 4                               | 5                       |
| ---------------------------- | --------------------------- | ------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------- | ------------------------------- | ----------------------- |
| `ferr`, when no command runs | The arguments can't be used | Help or the version could not be written                                                                      |                                                                 |                                 |                         |
| `ferr config`                | The arguments can't be used | No settings apply to the path, the path can't be used, or a file or folder the answer needs could not be read | The output could not be written                                 |                                 |                         |
| `ferr fmt`                   | The arguments can't be used | A check found a file that would change                                                                        | A file or a folder was reported, or the run could not start     | The output could not be written | The run was interrupted |
| `ferr lsp`                   | Stopped without a shutdown  | The arguments can't be used                                                                                   | The stream of messages was broken, or help could not be written |                                 |                         |
| `ferr licenses`              | The arguments can't be used | The output could not be written                                                                               |                                                                 |                                 |                         |

The codes of `ferr lint` are an open question below.

## License notices

`ferr licenses` prints the licenses Ferrocup is offered under, and every notice of another project
that Ferrocup must pass on to meet the license of something it is built from. It reports what the
build that runs holds, and nothing of another build's, so what it prints differs between the builds
for different systems and CPUs.

## Releases

A release has eight builds, all made from one commit:

| Platform | Builds                                                                     |
| -------- | -------------------------------------------------------------------------- |
| Linux    | x86-64 and ARM64, each built twice: for glibc 2.28 and later, and for musl |
| macOS    | x86-64 and ARM64                                                           |
| Windows  | x86-64 and ARM64                                                           |

The musl build links nothing from the system when it runs, so it runs on any Linux. The glibc build
is the one most Linux systems use.

Each build is run in CI on a machine of its own system and CPU, and made on one too, but for the
x86-64 build for macOS, which is made on ARM64. If there is no such machine for one of those pairs,
the pair is dropped: its builds are not made, and this list changes to say so.

Before a release, every build is run and the runs are compared:

- each build runs on its own platform;
- the musl builds also run on Alpine, and the glibc builds on AlmaLinux 8, whose glibc is 2.28;
- all twelve runs must give the same results, byte for byte, whatever order the files are reported
  in. The notices that `ferr licenses` prints are the one exception, because each build has its own;
- a glibc build that needs a glibc newer than 2.28 fails the release, and so does a Windows build
  that needs a C runtime DLL.

### Where a release is published

- **The builds of `ferr` are published to GitHub releases.**
- **The VS Code extension is published to GitHub releases, the VS Code Marketplace and the Open VSX
  Registry.**
- **The playground is published to Ferrocup's site,** built from the commit of a release. It is not
  one of the eight builds. No package of the formatter for other sites or programs is published.

### How a download is checked

Anything that downloads a build for a user, such as an editor extension, must be able to tell a real
release from anything else.

- **Each build is signed with a key of Ferrocup's own that only the release job holds.** The check
  needs no network and no other service.
- **The signature is a detached ECDSA signature on P-384 with SHA-384, in DER.** ECDSA is used
  rather than Ed25519 because one checker will run on Java 8 and must work there with nothing added,
  and Java 8 has no Ed25519. The release job signs by RFC 6979, so signing needs no random numbers.
- **What is signed** is the ASCII line `ferr <version> <target>`, then a line feed, then the bytes
  of the binary. A checker builds that line from what it asked for, so a binary served under another
  version's or another platform's name fails the check without being run.
- **The targets are named as Rust names them:** `x86_64-unknown-linux-gnu`,
  `aarch64-unknown-linux-gnu`, `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl`,
  `x86_64-apple-darwin`, `aarch64-apple-darwin`, `x86_64-pc-windows-msvc` and
  `aarch64-pc-windows-msvc`.
- **A checker uses its platform's own cryptography,** with no library added for it.
- **A checker carries two public keys:** the one in use and the next one. A change of key is then an
  ordinary update: a checker that is one change of key behind can still check a new release. One
  that is two behind cannot, and must be updated first.
- **A download whose signature doesn't check is deleted** and never run.
- **An installed copy keeps its signature beside it,** and is checked again before it is started. A
  copy that fails is moved aside, not deleted.
- **A binary that a person names by its path is not downloaded, and its signature is not checked.**
  The VS Code extension has a setting for the path of `ferr`, for special cases such as a build that
  a person made themself. When it is set, nothing is downloaded and no signature is checked. Without
  it, the extension runs the build of the version that the project names, from a cache directory
  that every client tool of Ferrocup shares, and downloads it when it is not there.
- **An extension and `ferr` agree on a protocol version, and not on a version of `ferr`.** The
  language server reports the version of its own protocol when it starts, and an extension works
  with the protocol versions it knows. It holds no list of versions of `ferr`, and it does not ask a
  binary for its version before it starts it. A server that speaks another protocol version is
  stopped, with a clear message.
- **Each release also gets an artifact attestation,** a public record that ties each build to the
  job that made it. Nothing in Ferrocup checks that record; a person can.
- **The private key is a secret that only the release job can read.** The next key's private half
  stays offline with the maintainer. No agent sees a private key, and no agent starts a release.
- **The key is changed when it may have been exposed, or when the maintainer changes,** and not on a
  schedule.

## Not goals

- Compiling Java, or replacing javac's errors.
- Reading the configuration of google-java-format, Checkstyle, PMD or any other tool.
- A public interface to the parser or the syntax tree.
- Code completion or navigation in the editor.

## Open questions

Each is answered in a design document of the milestone named. When one is answered, the answer is
written into this document and the question is deleted.

| Question                                          | Decided in  |
| ------------------------------------------------- | ----------- |
| Which exit codes does `ferr lint` use?            | Milestone 7 |
| How are rules named, and which are on by default? | Milestone 7 |
| How far does type analysis go?                    | Milestone 9 |
