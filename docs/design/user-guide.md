# Design: the user guide

This document covers the user guide: what it covers, where it lives, how an example in it is
written, and the test that runs every example and compares the output. The guide is Markdown and
belongs to no crate; its test is one of `ferrocup_cli`'s. Milestone 6, "First release", of
[the roadmap](../roadmap.md#6-first-release) builds it. Where it disagrees with
[the product document](../product.md) or [the architecture document](../architecture.md), they are
right and this one changes.

## What it is for

The guide is what a person reads to install Ferrocup and use it. The roadmap's test of it is plain:
a person who has only the guide can install Ferrocup and format a project.

A guide that says something Ferrocup doesn't do is worse than no guide, and a guide written once
goes wrong one change at a time. So the guide's examples are run, and the guide's lists of commands,
options, exit codes and keys are compared with what Ferrocup has.

The other documents in the repository say what Ferrocup will be. The guide says only what the
Ferrocup in the same commit does.

## Already decided

| What                 | Decision                                                                                                                                                                                                                                       | Recorded in                                                                           |
| -------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------- |
| The guide exists     | Milestone 6 builds the user guide, and its examples are run as tests                                                                                                                                                                           | [The roadmap](../roadmap.md#6-first-release)                                          |
| What it must achieve | A person who has only the guide can install Ferrocup and format a project                                                                                                                                                                      | [The roadmap](../roadmap.md#6-first-release)                                          |
| Where it lives       | In the repository, beside the other documents                                                                                                                                                                                                  | Decided by the maintainer; recorded here                                              |
| An example           | Each names its input and its command, and a test runs it and compares the output                                                                                                                                                               | Decided by the maintainer; recorded here                                              |
| Default tests        | They need no network, no JVM and no fetched files                                                                                                                                                                                              | [The architecture document](../architecture.md#rules-that-hold-everywhere)            |
| Documents and code   | A document is updated in the same change as the behavior it describes                                                                                                                                                                          | [AGENTS.md](../../AGENTS.md)                                                          |
| The order of reports | The order files are reported in is not fixed                                                                                                                                                                                                   | [The architecture document](../architecture.md#rules-that-hold-everywhere)            |
| Where a build is got | The builds of `ferr` from GitHub releases; the VS Code extension from there, the VS Code Marketplace and the Open VSX Registry                                                                                                                 | [The product document](../product.md#where-a-release-is-published)                    |
| Exit codes           | 0 means success and 101 means Ferrocup itself failed. One table gives the codes 1 to 5 of `ferr` when no command runs, `ferr config`, `ferr fmt`, `ferr lsp` and `ferr licenses`                                                               | [The product document](../product.md#exit-codes)                                      |
| The version          | `ferr --version` prints one line, `ferr <version>`, and nothing that differs between builds                                                                                                                                                    | Decided by the maintainer; recorded in the design document for the command-line frame |
| The shells           | The getting started page shows the install steps for a POSIX shell, on Linux and macOS, and for PowerShell, on Windows                                                                                                                         | Decided by the maintainer; recorded here                                              |
| The links            | The guide's links are checked by hand, as the verification rules say. No tool is added for it                                                                                                                                                  | Decided by the maintainer; recorded here                                              |
| A site               | The guide has no site at first. It is read in the repository                                                                                                                                                                                   | Decided by the maintainer; recorded here                                              |
| The extension's page | The page that the registries show for the extension is the extension's own README: a short text of its own that links to the guide. It is not made from the guide. What each registry shows is confirmed when the extension is first published | Decided by the maintainer; recorded here                                              |

## Decisions

### The guide is five pages in `docs/guide/`

| Page                 | What it covers                                                                              |
| -------------------- | ------------------------------------------------------------------------------------------- |
| `README.md`          | What Ferrocup is in two sentences, a table of the other pages, and what Ferrocup doesn't do |
| `getting-started.md` | Installing `ferr`, a first `ferrocup.toml`, formatting a first project, and the editor      |
| `command-line.md`    | Each command: what it does, its options, its output and its exit codes                      |
| `configuration.md`   | Every key of `ferrocup.toml`: what it means, its values and its default                     |
| `editor.md`          | The VS Code extension: installing it, its settings, how it gets `ferr`, and what it shows   |

The pages are Markdown that GitHub shows as it is. There is no site and no tool that builds one.

**Why:** the guide then needs nothing but the repository, it is reviewed like code, and the test
reads the same text a person does. A site can be added later without changing a page.

### It describes the commit it is in

- The guide says what Ferrocup does, in the present tense. It never says what is planned.
- A change that alters what a command prints, an option, an exit code, a key or a setting of the
  extension changes the guide in the same change. The checks below make that hard to forget.
- A person who installed a release reads the guide at that release's tag. The release notes link to
  it there. The guide on `main` may be ahead of the newest release.
- `README.md` lists what Ferrocup does not do yet, such as linting until the linter is released, so
  that a person does not look for it.

### What each page must hold

**Getting started** takes a person from nothing to a formatted project, in order:

1. Which file of a release is for which system, with the choice between the two Linux builds: a
   glibc build needs glibc 2.28 and `libgcc_s`, which a bare image may lack, and a musl build
   neither.
2. Downloading and unpacking it from a terminal, and putting `ferr` where the shell finds it. On
   macOS and Windows, what the system does with a program that was downloaded, and what to do.
3. Checking the download: against `SHA256SUMS`, and with GitHub's attestation.
4. Running `ferr --version`.
5. A `ferrocup.toml` with its two required keys, the version of Ferrocup and the Java version, and
   `ferr config` to see it applied.
6. Formatting the project, and checking it without writing, as a CI job would.
7. Installing the VS Code extension and formatting on save.

**The command line** has one section for each command, `ferr` with no command included. Each section
shows the command's help as an example, says what the command writes to standard output and to
standard error, and has a table of its exit codes with what each means. The page also says when
output is colored: on a terminal, unless `NO_COLOR` is set to any value that is not empty.

**Configuration** has one section for each key, headed by the key's name, grouped by table. Each
section gives the values the key takes, its default and an example. The page also says how the
`overrides` list sets keys for some paths, which `ferrocup.toml` applies to a file and how files are
left out. It says that a path is handled as text: a `..` after a link to a folder drops the link's
name, and does not go to the folder above what the link leads to, as the system would.

**The editor** covers the extension's settings, one section each; the setting for the path of
`ferr`; the download, its offer and its check; where installed copies are kept; and what to do when
the extension says `ferr` can't be started.

### An example names its files and its command

An example is written so that a person sees everything the test uses. There are no hidden files.

- **A file label** is a paragraph that holds only a path in code font and a colon. The fenced block
  that follows is that file.
- **A command** is a line that starts with `$ ferr` in a fenced block marked `console`. The lines
  after it, up to the next line that starts with `$` or the end of the block, are what the command
  prints.
- **A result label** is a paragraph that holds only a path in code font, the word `afterwards` and a
  colon. The fenced block that follows is what that file must hold once the commands before it have
  run.

A small example, as it is written in a page:

````markdown
`ferrocup.toml`:

```toml
ferrocup-version = "0.1.0"
java-version = 21
```

`src/Hello.java`:

```java
class Hello{}
```

```console
$ ferr fmt src/Hello.java
```

`src/Hello.java` afterwards:

```java
class Hello {}
```
````

- **A project is a section.** The files and commands between one heading and the next are one
  project, and they take effect in the order they are written. The next heading starts with an empty
  folder.
- **A file is its block's lines, each ended by a line feed.** A file with another line ending, or
  with no line ending at its end, can't be written as an example. Those cases belong to the tests of
  the part concerned.
- **A command may end with `< path`,** which gives it that file of the project on standard input.
  Nothing else of a shell is understood: no pipe, no variable, no quoting. An argument is what lies
  between two spaces.

**Why labels a person can read:** the decision is that an example names its input. A file hidden in
a comment would be run by the test and could not be followed by a reader.

The small example above only shows the form. Its command, its key and its files are not from a run:
the options of `ferr fmt` belong to the design document for the engine and the names of keys to the
one for the configuration, and the real examples are written by running `ferr` when the pages are
written.

### Marks that only the test reads

Three marks are HTML comments on the line before a `console` block. A reader of the rendered page
does not see them.

| Mark                                  | Meaning                                                                                            |
| ------------------------------------- | -------------------------------------------------------------------------------------------------- |
| `<!-- example: exits N -->`           | The last command of the block must exit with `N`. Without the mark, every command must exit with 0 |
| `<!-- example: any order -->`         | The block's output is compared after its lines are sorted, because it reports more than one file   |
| `<!-- example: not run, <reason> -->` | The block is not run. The reason is required                                                       |

A block that needs an exit code other than 0 from a command that is not its last is split in two.

**Why a mark for the exit code and not a line in the block:** a `console` block shows what a
terminal shows. The page's own text says which code the command gives, and the table of exit codes
is checked separately.

### How an example is run

The test is an integration test of `ferrocup_cli`, so Cargo builds `ferr` for it and gives it the
binary's path. It is a default test, and it runs on all three platforms.

For each project, the test:

1. Makes an empty temporary folder, and an entry named `.git` in it. The folder is then the root for
   every file in it, so no `.gitignore` file from outside can change the result.
2. Goes through the section in order. A file label writes its file. A command runs `ferr` in the
   folder, with the arguments given, with nothing on standard input unless the command names a file,
   and with standard output and standard error going to one stream in the order they were written. A
   result label compares a file's bytes.
3. Deletes the folder.

A command's output is compared line by line with the lines shown, and they must be the same. One
line that is only `...` stands for any number of lines, none included. A command has at most one.
With `any order`, it stands for the lines that the page does not show, wherever they are. The exit
code is always compared.

- **No shell runs.** The test starts `ferr` itself, so the same example means the same on every
  platform.
- **Nothing outside the folder is written,** and nothing uses the network.
- **One thing outside the folder can be read.** The entry named `.git` stops the search for
  `.gitignore` files, and not the search for a `ferrocup.toml`. For a project that has none, `ferr`
  looks in the folders above the temporary folder, as the design document for the workspace says. So
  before it runs anything, the test fails when a `ferrocup.toml` lies in a folder above its
  temporary folder, and names the file.

This needs one thing from the design document for the workspace: `ferr` prints the same bytes on
every platform for the same project, the separator in a path included. The twelve runs of a release
need the same.

### No example goes missing

- **The test names its pages.** A Markdown file in `docs/guide/` that the test does not name fails
  it.
- **A line that starts with `$ ferr` outside a `console` block fails the test,** and so does a
  `console` block whose first line is not a command.
- **A label with no block after it fails the test.**
- **The test holds three numbers:** how many commands it ran, how many files it compared after them,
  and how many blocks are marked as not run. Any of them changing fails the test until the number is
  changed by hand, so an example can't drop out, or be newly skipped, without someone seeing it. The
  test prints each block that is not run with its reason.

Blocks in another language, such as the `sh` commands that download and unpack a build, are not
examples and are not run. A `console` block may be marked as not run only for a reason the test
can't remove.

### The lists in the guide are compared with Ferrocup

Running examples shows that what the guide says is true. These checks show that it leaves nothing
out. Each is a default test.

| The guide's                                   | Is compared with                                                                                   | It needs                                                                                                |
| --------------------------------------------- | -------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| Help shown for `ferr` and for each command    | What `ferr --help` and each command's `--help` print, as examples                                  | Nothing more: a new command or option changes the help, and the example fails                           |
| Table of exit codes in each command's section | The codes that command can give                                                                    | From the design document for the command line: each command's codes are listed in one place in the code |
| Sections of the configuration page            | The keys `ferrocup_config` knows                                                                   | From the design document for the configuration: a list of every key, with its table                     |
| `toml` blocks                                 | `ferrocup_config`: each block must be read without a problem, unless its example shows the problem | Nothing more                                                                                            |
| Sections of the editor page for settings      | The settings the extension's manifest declares                                                     | A reader of JSON, for the manifest. The paragraph below gives it without a new dependency               |
| Mentions of a version of Ferrocup             | The one version, in the root `Cargo.toml`                                                          | Nothing more                                                                                            |

**The editor page.** The manifest is JSON, and the test of the examples is written in Rust, where
reading JSON would need a dependency that no plan document names. So the extension's own tests make
this one comparison: they read the manifest with the runtime's own reader of JSON, and the headings
of `editor.md` as text. They are default tests too, and run in the one command that runs every
default check. The design document for a release decides the same for the manifest's version.

**The version.** The guide names a version where it must: in the name of a file to download, in a
tag and in the line that `ferr --version` prints. Each is a copy of the one version, and the test
fails when one differs, so preparing a release updates the guide. Only 0.0.0 may stand beside it, in
the example of a project that names another version: no `ferr` has that number. The example of
`ferr --version` shows that line whole, because nothing in it differs from one build to the next.

The extension's own README names the version too: in its links to the guide, which are whole
addresses at a tag because the registries show the page, and in its example of a `ferrocup.toml`.
The extension's tests hold each to the one version. They also ask that each linked page is in the
repository and has the heading that the link names.

**Exit codes.** A command's table gives each code the meaning the product document gives it. Each
code in the table also has an example that ends with it, where a test can reach it. Code 101 can't
be reached on purpose, and the page says what it means without an example.

### Checks that need a release

Some of the guide can't be run by a default test, because it needs a published release or another
system:

- the commands that download, unpack and check a build;
- what macOS and Windows do with the downloaded file;
- installing the extension from a registry.

These are checked once, on the first release, by the maintainer following the getting started page
from nothing on Linux, macOS and Windows. What is found is fixed in the guide, and the README says
that Ferrocup can be installed only after that. The same walk is repeated when one of those steps
changes.

**Why by hand:** the roadmap's test is about a person and a page. A script that follows the page
would show that the script works.

### The guide follows the repository's rules for Markdown

The pages are formatted by `oxfmt` like every other Markdown file, and their relative links and
anchors are checked as the repository's verification rules say. Links between the guide's pages are
relative, so they work at any tag.

The repository's map in [AGENTS.md](../../AGENTS.md) gains `docs/guide/` in the change that adds the
first page.

## How it is checked

The guide carries none of the numbered properties of
[the architecture document](../architecture.md#how-correctness-is-shown). Its checks are the ones
above:

| Check                                                                                            | Against                                                        | Kind                  |
| ------------------------------------------------------------------------------------------------ | -------------------------------------------------------------- | --------------------- |
| Every example prints what the page shows and exits as the page says                              | The built `ferr`, on all three platforms                       | Default test          |
| Every result label holds the file's bytes                                                        | The built `ferr`                                               | Default test          |
| No page, command, label or skipped block goes unseen                                             | The pages, and the three numbers the test holds                | Default test          |
| The guide's commands, options, exit codes, keys, settings and versions are the ones Ferrocup has | `ferr`, `ferrocup_config`, the manifest, the root `Cargo.toml` | Default test          |
| The test fails when a `ferrocup.toml` lies above its temporary folder                            | A temporary folder with one above it                           | Default test          |
| The reader of examples itself: labels, marks, `...`, a command that names a file                 | Made-up pages inside the test                                  | Default test          |
| A person with only the guide installs Ferrocup and formats a project                             | The first release, on Linux, macOS and Windows                 | By hand, on a release |

Each page arrives with the tests of its own examples, so no page is ever in the repository
unchecked.

## What was consulted

- [The product document](../product.md), [the architecture document](../architecture.md),
  [the roadmap](../roadmap.md) and [AGENTS.md](../../AGENTS.md).
- The Cargo book that comes with Rust 1.99.1, for the variable through which Cargo gives an
  integration test the path of a binary it built.

## Open questions

| Question                                                                  | Decided in          | Recommendation |
| ------------------------------------------------------------------------- | ------------------- | -------------- |
| How is a rule's page written, and is its example one of the rule's tests? | Milestone 7, Linter | None yet       |
