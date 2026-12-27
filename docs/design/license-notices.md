# Design: the license notices and `ferr licenses`

This document covers the notices that Ferrocup passes on for what it is built from: what they hold,
the tool that lists them, the check that the list is current, and the `ferr licenses` command of
`ferrocup_cli`, which prints them. Milestone 6, "First release", of
[the roadmap](../roadmap.md#6-first-release) builds it. Where it disagrees with
[the product document](../product.md) or [the architecture document](../architecture.md), they are
right and this one changes.

## What it is for

Ferrocup is built from other projects' code and data, and their licenses ask that a notice goes with
every copy. A copy of `ferr` often travels alone: an editor extension installs the binary with no
file beside it. So the notices are inside the binary, and one command prints them.

The work has two halves. A tool makes a list for each release target when the dependencies change,
and the lists are committed. `ferr licenses` only prints what the build already holds, which is the
list for its own target.

## Already decided

| What                         | Decision                                                                                                                                                                                                                                                                                                                    | Recorded in                                                                                                                |
| ---------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| The command                  | `ferr licenses` prints the licenses Ferrocup is offered under, and every notice of another project that Ferrocup must pass on to meet the license of something it is built from                                                                                                                                             | [The product document](../product.md#license-notices)                                                                      |
| Ferrocup's own licenses      | The MIT license or the Apache License 2.0, at the user's choice                                                                                                                                                                                                                                                             | [The provenance rules](../agents/provenance.md)                                                                            |
| Unicode's data               | The identifier tables are made from Unicode's data files, which are committed with Unicode's license text beside them                                                                                                                                                                                                       | [The architecture document](../architecture.md#rules-that-hold-everywhere)                                                 |
| Unicode's notice             | Unicode's license for the identifier tables is among the notices that `ferr licenses` prints                                                                                                                                                                                                                                | Decided by the maintainer; recorded here                                                                                   |
| A dependency's license       | It must allow Ferrocup to be offered under both licenses. `cargo-deny` checks dependencies and their licenses                                                                                                                                                                                                               | [The provenance rules](../agents/provenance.md), and [the roadmap](../roadmap.md#1-groundwork)                             |
| Exit codes                   | 0 is success and 101 means Ferrocup itself failed. `ferr licenses` exits 1 when the arguments can't be used, and 2 when the output could not be written                                                                                                                                                                     | [The product document](../product.md#exit-codes)                                                                           |
| Who prints                   | Library crates never print. Only `ferrocup_cli` and `ferrocup_lsp` write to standard output or standard error                                                                                                                                                                                                               | [The architecture document](../architecture.md#rules-that-hold-everywhere)                                                 |
| The network                  | `ferr` never uses it                                                                                                                                                                                                                                                                                                        | [The product document](../product.md#what-it-is)                                                                           |
| Making the notices           | A tool lists every dependency that is built into `ferr` with its license text, a check fails when the list is out of date, and each build carries the list for its own target                                                                                                                                               | Decided by the maintainer; recorded here                                                                                   |
| What a build reports         | `ferr licenses` reports only what is relevant for the build that runs. The notices differ between the builds for different systems and CPUs                                                                                                                                                                                 | Decided by the maintainer; recorded here                                                                                   |
| The tool                     | It is Ferrocup's own: a new crate in the `tools/` workspace for stable Rust, in the folder `tools/stable/notices`, with the package name `ferrocup_tool_notices`. It copies each license text or stops, so nothing is judged. What reads Cargo's JSON is chosen when the tool is built, and is a dependency to approve then | Decided by the maintainer; recorded here and in [the architecture document](../architecture.md#rules-that-hold-everywhere) |
| The toolchain's part         | The notices name what the Rust toolchain builds into `ferr`, as a part kept by hand: the standard library, from the document its toolchain ships, and the C library that a musl build links in. A check ties that part to the pinned toolchain, so a new toolchain makes a person read it again                             | Decided by the maintainer; recorded here                                                                                   |
| The licenses of npm packages | A package that the extension bundles may have the licenses that the check of crates allows. The tool for the extension's notices reads the same list, from the same file                                                                                                                                                    | Decided by the maintainer; recorded here                                                                                   |
| What a linker adds           | The toolchain's part also names what a linker puts into `ferr` from outside the Rust toolchain: the C runtime that the Windows builds link in, and the start files and GCC runtime files of the glibc builds. One line for each, with the terms it is passed on under                                                       | Decided by the maintainer; recorded here                                                                                   |

## Decisions

### The notices have four parts

What `ferr licenses` prints, in this order:

1. **Ferrocup's own part:** its name, the choice of license, and the full text of `LICENSE-MIT` and
   of `LICENSE-APACHE` from the root of the repository.
2. **The crates:** one entry for each crate of another project that is built into this build of
   `ferr`, from the committed list for its target.
3. **The toolchain's part:** what the Rust toolchain builds into this build, kept by hand.
4. **What is not a crate:** Unicode's data files, with each license text the committed data files
   came under.

**Why this order:** a person who asks what license Ferrocup has gets the answer in the first lines.

A linker also puts into `ferr` code that comes from outside the Rust toolchain: the C runtime that
the Windows builds link in, as the design document for a release describes, and the start files of
the glibc builds. The maintainer decided that the third part names these too: one line for each,
with the terms it is passed on under. Each is named only in the builds that hold it. Which files a
real build takes in, and whether Microsoft's terms cover a runtime that is linked in, are an open
question below.

### Each build lists what it holds

The maintainer decided that `ferr licenses` reports only what is relevant for the build that runs.
So there is one list for each of the eight release targets, and a build prints the list for its own
target and nothing of another's.

A crate is on a target's list when it is built into `ferr` for that target:

- it is reached from `ferrocup_cli` through normal dependencies only, so nothing that is needed only
  to build or to test;
- it is not a procedural macro, whose code runs while Ferrocup is compiled and is not in the binary;
- it is not one of Ferrocup's own crates, which the first part covers.

The toolchain's part is chosen the same way. Each of its items names the targets it holds for, and a
target's list holds only the items that name it: the C runtime in the two Windows lists, the start
files in the two glibc lists, the C library in the two musl lists, and the standard library in all
eight.

**Why a list for each target:** a notice then says what the binary beside it holds, and no more. The
builds do differ: a crate that is used only on Windows is in no Linux build. An alternative is one
list for all eight, with each entry naming the targets it is built into. Every build then prints the
same bytes, and a build names crates it does not hold. The maintainer decided against it.

**A target with no list cannot be built.** Ferrocup makes lists only for the eight targets it
releases, and the maintainer decided that no `ferr` is built without its license texts. So
`ferrocup_cli` does not compile for any other target: the build stops with a message that says what
the target is and names the eight that have a list. A new target is added by adding it to the tool,
which writes its list, and to `ferrocup_cli`.

The compiler tells code the parts of a target's name, and not the name, so the target is told by its
CPU, width, byte order, vendor, system, C library and variant, and the message gives those. A build
that links glibc in does not compile either, because no list names glibc. Rust has a few targets of
its own that code can't tell from a released one, such as `x86_64h-apple-darwin` and the ones that
add a sanitizer, `x86_64-unknown-linux-gnuasan` among them. Those get the list of the released one,
which does not name a sanitizer. No release is built for them.

Cargo gives each list: `cargo tree` with `--edges normal,no-proc-macro` and `--target` says which
crates they are, and `cargo metadata` with `--filter-platform` where each is on disk. Run with Cargo
1.101.0 on macOS, they list the crates of all eight targets, and for macOS on ARM64 the crates are
the ones that a release build of `ferr` compiled. The other seven are compared with a real build
when there is one.

### An entry holds the texts the crate ships

Each entry is the crate's name and version, the license expression from its manifest, and then every
license text the crate ships:

- a file at the crate's root whose name starts with `LICENSE`, `LICENCE`, `UNLICENSE`, `COPYING`,
  `NOTICE` or `COPYRIGHT`, in any case;
- the file its manifest names as `license-file`.

The texts are copied, never written from a license's name. Each is read as UTF-8, a byte-order mark
is dropped, every line ending becomes a line feed, and the text ends with one line feed.

**Why copy:** a license such as MIT asks for its own notice, with that project's copyright line. The
text of the same name from somewhere else has another line.

**A crate that ships no license text stops the tool,** which names the crate. A person then finds
the text in that project's repository at the version used, and commits it in a folder of supplied
texts with a line that says where it came from. The tool uses a supplied text only for the exact
name and version it was supplied for, so a new version stops the tool again. The provenance rules
allow the commit, because the license of a dependency lets its notice be passed on.

**A text that is the same as one already printed is named, not printed again.** That holds within
one target's list, so a list never names an entry of another's. Two texts are the same when their
bytes are the same after the steps above. The Apache License 2.0 is then printed once, and each MIT
text, which has its own copyright line, is printed in full.

### The form of the list

Each list is plain text in UTF-8 with line feeds. Its first line names its target. The crates are
ordered by name and then by version, as numbers. A heading comes before the crates, before the
toolchain's part and before Unicode's. An entry looks like this:

```text
example-crate 1.4.2
license: MIT OR Apache-2.0


--- LICENSE-MIT
<the text>

--- LICENSE-APACHE: the same text as LICENSE-APACHE of another-crate 0.3.1 above
```

The form is for a person to read. It is not promised to a script, and it may change in any release.

### Where the lists live

- The lists are eight committed files inside the `ferrocup_cli` crate, each named for its target.
  When the crate is compiled it includes the one for the target it is compiled for, which it tells
  from the CPU, the system and the C library that the compiler reports, and it does not compile for
  a target that has none. Nothing is read from disk when `ferr licenses` runs, and no build script
  is needed.
- `ferrocup_cli` includes `LICENSE-MIT` and `LICENSE-APACHE` from the root of the repository in the
  same way.
- Unicode's license texts are committed beside the data files, as the architecture document says.
  The tool that writes the lists reads each text from there and writes it into the last part of each
  list, with the Unicode versions it covers, which are the names of the folders the data files are
  in. Nothing in `ferrocup_java_lexer` gives the text, and this document needs nothing from that
  crate. The design document for the lexer says the same.
- The toolchain's part is a committed file of its own beside the tool, kept by hand. Its first line
  names the toolchain version it was written for. Each item in it names the targets it holds for.
  The tool copies a target's items into that target's list, after the crates and before Unicode's
  texts, and stops when that version is not the pinned one. That is the check that makes a person
  read the part again when the toolchain moves.
- The supplied texts live in `tools/`, beside the tool, in a folder for each crate and version. The
  line that says where they came from is in a file of its own there, `origin.txt`.
- The toolchain's part has the form of the list, with a line for the targets in each item. An item
  may have no text, when its terms ask for no notice. The line with its license then says so, and
  the tool stops on an item with neither. What a linker takes from outside the toolchain is not in
  the part yet: see "Open questions".
- Git is told never to convert the line endings of the lists, the two license files, the toolchain's
  part and the supplied texts. A list then has the same bytes wherever it is checked out, which the
  check of the lists and the release job's check of what a build prints both need.

**Why committed:** a change to the dependencies then shows the change to the notices in the same
diff, where a reviewer reads it, target by target.

**Why eight whole files, and not one file that `ferr` picks entries from:** what a build prints is
then a file that a person can read in the repository, and `ferr` holds no code that chooses entries
or works out which text was printed before. It costs texts that are committed up to eight times.

### The tool, and the check that the lists are current

The tool has two ways to run. One writes all eight lists. The other writes nothing and fails when a
committed list differs from what it would write, naming the list and the command that writes it. The
second is a default check, so the one command that runs every default check fails on a stale list,
on all three platforms. Each platform checks all eight, and not only its own.

The tool must:

- use the locked dependencies and no network, reading only what Cargo has already put on disk. An
  ordinary build may fetch only the crates of its own system, so where a crate of another target is
  not there the tool stops, names it, and names `cargo fetch --locked`, which fetches the crates of
  every target. The setup for the default checks runs that command first. With Cargo 1.101.0 it
  fetched every crate that the lock file names, and Cargo then answered for all eight targets with
  no network;
- give the same bytes on every platform, whatever the platform's path separator or line ending;
- stop rather than guess: on a crate with no license text, on a text that isn't UTF-8, and on a
  crate that is built in from a path and isn't one of Ferrocup's own.

The tool is Ferrocup's own, as the maintainer chose. The options that were weighed are kept under
"Open questions".

**Why the check is separate from `cargo-deny`:** `cargo-deny` decides whether a license is allowed.
This tool collects the text of the ones that are. Neither does the other's work.

### `ferr licenses`

```text
ferr licenses
```

- It takes no argument and no option but `--help` and `-h`.
- It needs no `ferrocup.toml` and reads no file. It gives the same output from any folder.
- It writes the four parts to standard output, through the one layer all output goes through, and
  nothing to standard error. The second and third parts are the ones of the build that runs.

The product document gives its exit codes: 1 when the arguments can't be used, such as an option it
doesn't have, and 2 when the output could not be written. 0 means the notices were printed. A failed
write is the only way this command can fail once its arguments are read.

What happens when the reader of the output goes away, as in `ferr licenses | head`, is a rule of the
output layer, and the design document for the command-line frame owns it. That document decides that
it is a failed write like any other, and never a quiet end with 0. This command follows it, so the
code is 2. The output is long, so that case is the common one for this command, and whether Ferrocup
sees the reader go depends on how much was still to be written.

### The same notices travel as a file

Each archive of a release holds a `NOTICES.txt`, which is exactly what the build in that archive
printed for `ferr licenses` in the runs the release job compared. So the eight archives hold
different notices, each its own build's. The design document for a release says how the archive is
packed.

**Why the printed output:** there is then one way the notices are put together, and the file can't
differ from the command.

### The extension's package has notices of its own

The VS Code extension's package holds code from npm packages, which `ferr licenses` knows nothing
about. The package carries a notices file for them, made on the same terms:

- the packages listed are the ones whose code the bundler put into the package, taken from the
  bundler's own record of what it bundled and not from the manifest's list of dependencies, and
  every package that those depend on. A package may ship one file that has its dependencies' code in
  it already, as `minimatch` does, and the bundler's record then doesn't name them;
- each entry holds the license texts the package ships, and a package with none stops the tool;
- a package whose license is not one that Ferrocup's check of dependencies allows stops the tool,
  unless the tool names the package with that license as an exception. The maintainer approved
  three, which the language client brings: `minimatch` and `@isaacs/nonrecursive-glob-match` under
  BlueOak-1.0.0, and `semver` under ISC. `deny.toml` is for the crates, so they are not listed
  there;
- the file is committed, and a default check fails when it is out of date.

The tool is Ferrocup's own, `scripts/notices.ts` in the extension's package, and no dependency is
added for it. It runs the bundler with the settings that build the extension, writes no bundle, and
takes the id of every module that Rolldown reads for it. That can be more than what is in the
bundle, and never less: Rolldown does not name a module of which only constants are used, though it
writes their values into the bundle. A module that is neither the extension's own nor in an npm
package stops it. The file is `editors/vscode/NOTICES.txt`, in the form of the list above without
its headings, and `just notices` writes it with the other lists.

Rolldown writes a few helpers of its own into a bundle, so Rolldown itself is on the list whenever
they are there. Its package ships a second file of texts, for the projects it takes code from. So
for an npm package a name that starts with `third-party-` or `thirdparty` before one of the words
above counts as a license text too, and a file of code never does.

The package also holds `LICENSE-MIT` and `LICENSE-APACHE`. The extension's bundler is Rolldown, as
the design document for the VS Code extension records, so the tool for this file is one that reads
what Rolldown records of what it bundled. The maintainer decided that an npm package may have the
licenses that the check of crates allows: the tool reads the same list, from the same file.

## How it is checked

The notices carry none of the numbered properties of
[the architecture document](../architecture.md#how-correctness-is-shown). They are checked on their
own terms.

| Check                                                                                                                                                                                                                                                       | Against                                                             | Kind          |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------- | ------------- |
| Each of the eight committed lists is what the tool would write                                                                                                                                                                                              | The locked dependencies                                             | Default check |
| The tool orders entries, names a repeated text within one list only, gives each target the crates and the items of the toolchain's part that are its own, and stops on a crate with no license text and on a toolchain's part written for another toolchain | Made-up crates in a temporary folder                                | Default test  |
| `ferr licenses` prints the two license files and then the committed list for the target it was built for, which ends with the toolchain's part and Unicode's texts, and exits 0                                                                             | The files in the repository                                         | Default test  |
| `ferrocup_cli` does not compile for a target that has no list, and the message says what the target is and names the eight                                                                                                                                  | A build for a ninth target, tried by hand when the command is built | By hand       |
| `ferr licenses` with an argument it doesn't have exits 1 and prints nothing to standard output                                                                                                                                                              | The built binary                                                    | Default test  |
| `ferr licenses` whose output can't be written exits 2                                                                                                                                                                                                       | The built binary, with a standard output that refuses the write     | Default test  |
| Each of the twelve runs prints the two license files and then the committed list for its build's target, and the two runs of one Linux build print the same bytes                                                                                           | The comparison of runs in the release job                           | Asked for     |
| The extension's notices file is what its tool would write                                                                                                                                                                                                   | What the bundler recorded                                           | Default check |

## What was consulted

- [The product document](../product.md), [the architecture document](../architecture.md),
  [the roadmap](../roadmap.md) and [the provenance rules](../agents/provenance.md).
- The text of `LICENSE-MIT` in the repository, which asks that its notice go with every copy or
  substantial portion.
- Cargo 1.88.0, run for its help: the options of `cargo tree` and `cargo metadata` named above.
- `cargo-about` 0.8.2, run for its help only: it has `--target`, `--offline`, `--locked` and
  `--fail`, takes a template, and has a threshold for how sure it must be that a file is a known
  license.
- The Rust 1.88.0 toolchain as installed: it ships a document titled "Copyright notices for The Rust
  Standard Library" and a folder of twelve license texts.
- The Rust 1.101.0 toolchain as installed, for the toolchain's part: the folder of each target's
  standard library, which shows what crates it holds; the documents COPYRIGHT-library.html and
  COPYRIGHT.html; and its folder of license texts. The first document leaves out two of the crates,
  `addr2line` 0.27.1 and `object` 0.39.1, and the second has them. Neither has an entry for the C
  library of a musl target, musl 1.2.5, or for the start files beside it.
- The GCC Runtime Library Exception, version 3.1, as SPDX publishes it. It lets a program that GCC's
  runtime is linked into be passed on under terms of the author's choice, when the program was
  compiled by GCC or with no work based on GCC. It asks for no notice.
- The license comment of glibc's start files for x86-64, `start.S` and `crti.S`. They are under the
  GNU Lesser General Public License, version 2.1 or later, with an exception that gives unlimited
  permission to link the compiled file into other programs and to pass those programs on. It asks
  for no notice.
- The maps that the linker wrote for four real builds. The two for ARM64 Linux are, byte for byte,
  the ones that the release tool built, on AlmaLinux 8.10 for glibc and on Debian 12 for musl. The
  two for macOS were made on ARM64.
  - A macOS build takes in no code from outside the toolchain, only lists of what macOS has.
  - A musl build takes in nothing from outside the toolchain either.
  - The glibc build takes in `crtbeginS.o` and `crtendS.o` of GCC 8.5.0, and nothing of `libgcc.a`.
    Of glibc 2.28 it takes in `Scrt1.o`, `crti.o`, `crtn.o`, and `elf-init`, `stat64`, `fstat64`,
    `lstat64` and `fstatat64` of `libc_nonshared.a`.
- The license comments of those files' sources in glibc 2.28 and GCC 8.5.0. GCC's `crtstuff.c` has
  the GCC Runtime Library Exception 3.1. Glibc's files are under the GNU Lesser General Public
  License, version 2.1 or later. All but two have the exception above. The two are part of
  `Scrt1.o`: `start.S` for ARM64, which has it in today's glibc and in 2.28 for x86-64, and
  `init.c`, which holds one constant and has it in neither. Whether AlmaLinux changed them was not
  read.
- The license terms of Visual Studio 2022 Community, and the list of what may be passed on that they
  point to. Code on the list may be passed on in object form when the program adds significant
  function of its own and those who receive it agree to terms that protect that code at least as
  much. The list names the runtime's merge modules and its folder of DLLs, and no static library.
  The terms of the edition on GitHub's runners, and of the Windows SDK, were not read.

## Open questions

| Question                                                                                                                                                                                                                                            | Decided in                 | Recommendation                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Which files from outside the Rust toolchain does a real build take in, and do Microsoft's terms cover a C runtime that is linked into `ferr`?                                                                                                       | Milestone 6, First release | Find the files from the first real builds, and read the terms of each before the part is written: for Windows, the terms of the Visual Studio edition on the runner and of the Windows SDK. What was read so far is under "What was consulted". The list those terms point to names the runtime's DLLs and no static library, and they ask that those who receive the code agree to terms that protect it. If the terms do not cover a runtime that is linked in, that is brought to the maintainer before a Windows build is published |
| What does a glibc build owe for glibc's `Scrt1.o`? Two of its sources, `start.S` for ARM64 and `init.c`, are under the GNU Lesser General Public License in glibc 2.28 without the exception that the other files have                              | Milestone 6, First release | The maintainer decides before a glibc build is published. One way is to name the file with its license, print that license's text, and say where the source is, and to have it confirmed that this is enough. Another is to replace the start file of the ARM64 build by one from a glibc whose `start.S` has the exception, which leaves `init.c`. Until then the glibc lists name none of glibc's files                                                                                                                               |
| Does what the lists say of musl do? The toolchain ships no copy of musl's own `COPYRIGHT` file. The musl lists name musl's authors and its license as the license of `libm` gives them, and that text leaves out the authors of other parts of musl | Milestone 6, First release | Copy the `COPYRIGHT` file of musl 1.2.5 from musl's own release into the toolchain's part before a musl build is published                                                                                                                                                                                                                                                                                                                                                                                                              |

### Options for the tool

The maintainer chose the first. The table is kept as the record of what was weighed.

| Option                                                                     | Costs and what is known                                                                                                                                                                                                                                                                                                                            |
| -------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Ferrocup's own tool, a new crate in the `tools/` workspace for stable Rust | A new crate. It asks Cargo for the dependencies of each target, which Cargo gives as JSON, so it needs a reader of JSON. Every rule above is then Ferrocup's to write and to test, and nothing is judged: a text is copied or the tool stops                                                                                                       |
| `cargo-about`, installed and pinned as `cargo-deny` is                     | A tool to install and pin, a configuration file and a template in its own language. It decides what a license file is by comparing it with known texts, so what it prints can be a judgement and not a copy. Whether it can give a list for each of eight targets, and whether it stops on a crate with no text, are to be confirmed by running it |

The list's form above is what the tool writes.
