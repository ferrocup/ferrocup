# Product: what Ferrocup promises

This document says what Ferrocup is, who it is for, and what it promises them. It is the first of
the plan documents. Where another document disagrees with it, this one is right and the other
changes.

Nothing described here is built yet. [The roadmap](roadmap.md) gives the order it is built in.

## What it is

Ferrocup formats and lints Java code. It is one native binary, `ferr`, used from the command line,
in CI, and from an editor through a language server.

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
   formatting and linting are each measured. No threshold is set yet.

## The formatter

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
  tool's style is an open question below.
- **The formatter has options:** the width of an indent, the longest line, the line ending, and
  whether the formatter sorts imports, removes unused imports, reorders modifiers, reflows long
  strings and formats documentation comments. What each is called, which values it takes and what
  its default is, is an open question below.
- **The line ending is an option.** The formatter writes the line ending the configuration names: a
  line feed, a carriage return followed by a line feed, or a carriage return. It never works out
  which one a file uses.
- **A comment can turn formatting off for a region.** Which comments do is an open question below.
- **A file with a syntax error is reported and left as it is.** Ferrocup doesn't guess at the layout
  of code it could not read. In an editor, the syntax errors of a Java file are not marked on its
  text.
- **The result depends only on the file, the Java version and the configuration.** It is the same
  from the command line and from an editor, on every platform, at any number of threads.
- **`ferr fmt` formats files in place.** It can also check without writing, format text from
  standard input, and format a range of a file. For text from standard input, the option
  `--stdin-filepath` names the path the text belongs to, and that path decides which `ferrocup.toml`
  applies.

## The linter

- **A rule reports only what it can show.** When the answer depends on something Ferrocup can't see,
  such as a class it has no description of, the rule stays silent. It never guesses.
- **Rules that need names and types need a description of the project.** A build tool writes it: a
  model file that lists the project's sources, its dependencies and its JDK. Ferrocup runs no build
  tool. Until Ferrocup has an integration with a build tool, those rules can't be used.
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
  reported. After the tenth round fixing stops, and any finding still left is reported like any
  other.
- **One option of `ferr lint` chooses the format of its output.** The default is the pretty format,
  written for a person to read. JSON is the only other format at first. A later format is a new
  value of the same option, and never a new option. In either format, the order files are reported
  in is not fixed.

## Java

- Ferrocup reads Java 8 through the newest release that is generally available.
- A file is read as one Java version, the one its `ferrocup.toml` names. Something newer than that
  version is an error that names the version it needs.
- Preview features are not supported.

## Files

- **A Java file is UTF-8.** A file that isn't is reported and left as it is.
- **A byte-order mark is refused.** A file that starts with one is reported and left as it is.
- **A file that is too large is refused.** A file of more bytes than a `u32` can count is reported
  and left as it is.
- **A file may use any line ending.** A line ends with a line feed, a carriage return, or a carriage
  return followed by a line feed, and one file may hold more than one of them.
- **A line terminator written as a Unicode escape is read as Java reads it.** It ends a line where
  Java translates the escape, and it stays an escape in the file. It does not start a new line for a
  line number: the line number in a message counts the line endings in the file's bytes.
- **A file that a `.gitignore` file ignores is skipped.** Ferrocup reads the `.gitignore` files from
  a file's folder up to its root, and nothing else of Git's: not a person's global ignore file, and
  nothing inside a `.git` folder. A file's root is the closest folder, its own or one above it, that
  holds an entry named `.git`, whether a file or a folder. So a submodule is its own root, as it is
  for Git. Where no folder holds one, the root is the folder of the `ferrocup.toml` that applies to
  the file. Which files are skipped then depends only on the files, and is the same from the command
  line and from an editor, wherever `ferr` is run. A command-line argument turns the skipping off.

## Configuration

- One file, `ferrocup.toml`, in TOML.
- The file closest to a Java file, in its folder or a folder above it, is the one that applies.
  Files further up are not read or merged.
- The Java version is a required key. Ferrocup doesn't guess it, because the same text can mean
  different things in different versions.
- The formatter's options are the keys of a `formatter` table, and the linter's settings are the
  keys of a `linter` table.
- Which files are included and which are left out is written in the syntax of a `.gitignore` file.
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
  as the editor protocol asks of a server. Its other codes are not decided yet.
- **Which codes a command uses, and what each means,** is an open question below.

## License notices

`ferr licenses` prints the licenses Ferrocup is offered under, and every notice of another project
that Ferrocup must pass on to meet the license of something it is built from.

## Releases

A release has eight builds, all made from one commit:

| Platform | Builds                                                                     |
| -------- | -------------------------------------------------------------------------- |
| Linux    | x86-64 and ARM64, each built twice: for glibc 2.28 and later, and for musl |
| macOS    | x86-64 and ARM64                                                           |
| Windows  | x86-64 and ARM64                                                           |

The musl build links nothing from the system when it runs, so it runs on any Linux. The glibc build
is the one most Linux systems use.

Before a release, every build is run and the runs are compared:

- each build runs on its own platform;
- the musl builds also run on Alpine, and the glibc builds on AlmaLinux 8, whose glibc is 2.28;
- all twelve runs must give the same results, byte for byte, whatever order the files are reported
  in;
- a glibc build that needs a glibc newer than 2.28 fails the release, and so does a Windows build
  that needs a C runtime DLL.

### Where a release is published

- **The builds of `ferr` are published to GitHub releases.**
- **The VS Code extension is published to GitHub releases, the VS Code Marketplace and the Open VSX
  Registry.**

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
- **A binary that a person names by its path is used as it is.** The VS Code extension has a setting
  for the path of `ferr`. When it is set, nothing is downloaded and no signature is checked.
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

| Question                                                                                         | Decided in                                                    |
| ------------------------------------------------------------------------------------------------ | ------------------------------------------------------------- |
| Which exit codes does each command use, and what does each mean?                                 | Milestones 1, 3, 4, 5, 6 and 7, each for the commands it adds |
| Where does Ferrocup depart from the style of google-java-format?                                 | Milestone 4                                                   |
| What is each option of the formatter called, which values does it take, and what is its default? | Milestone 4                                                   |
| Which comments turn formatting off for a region?                                                 | Milestone 4                                                   |
| How are rules named, which are on by default, and how is a finding suppressed in source?         | Milestone 7                                                   |
| How far does type analysis go?                                                                   | Milestone 8                                                   |
