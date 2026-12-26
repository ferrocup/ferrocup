# High-risk areas

A change of a kind listed below needs the extra requirements listed for its area, and a second
review before merge: by the most capable model available or by the maintainer, working from the diff
and not from the author's summary. The PR says who did it.

An area describes a kind of change, not a directory. Each one says what it covers, why a mistake
there is costly, and what a change to it must do.

Correctness is Ferrocup's first priority, and an area is where a mistake produces a result that
looks right and isn't. The rules in [provenance.md](provenance.md) apply to every change, in every
area, and are not repeated here.

## Areas

The change that designs or builds a part of Ferrocup adds its area here.

### CI and supply-chain configuration

- **Covers:** the workflows and actions in `.github/`, `deny.toml`, `.cargo/config.toml`, each
  `rust-toolchain.toml`, each `package.json`, `pnpm-workspace.yaml`, the files that `.oxfmtrc.json`
  leaves out, and the recipes of the `justfile` that CI runs. Adding a dependency is not in this
  area: it needs its own yes.
- **Why:** this decides whose code runs in CI and on a developer's machine, and what a green result
  means. A check that no longer checks still passes.
- **A change must:** keep every action from outside this repository pinned to a full commit, with
  its version in a comment, and read the commit from the action's own repository. Keep a workflow's
  own permissions at none, and give each job only what it needs. Never use `pull_request_target`.
  Never put text that anyone can write, such as a title or a branch's name, into a `run` step with
  `${{ }}`: pass it through `env`. Pin each tool that CI installs to one version. Never loosen
  `deny.toml` or `pnpm-workspace.yaml` without a written reason and the maintainer's yes. Show that
  a check that was added or changed fails when it should. Say in the PR what no run on GitHub has
  tried.

### Public contracts

- **Covers:** what a person or a script relies on when it runs `ferr`: its commands and options, the
  exit codes, the line that `ferr --version` prints, the lines of the header that `ferr config`
  prints, the words and the shape of every message, the help, and which stream each thing is written
  to. The code is `ferrocup_cli` and the text form in `ferrocup_diagnostics`.
  [The product document](../product.md#exit-codes) has the exit codes,
  [the design document for the command-line frame](../design/cli.md) what every command shares,
  [the one for the engine and `ferr fmt`](../design/engine.md) what `ferr fmt` takes and prints,
  [the one for the language server](../design/language-server.md) what `ferr lsp` takes and sends,
  and [the one for diagnostics](../design/diagnostics.md) the text form.
- **Why:** once Ferrocup is released, a change to any of these can break a script that nobody here
  can see. Something refused now can be allowed later, and the reverse is not true.
- **A change must:** follow the words, the codes and the streams that those documents record, or
  change the document first. Refuse what no document gives a meaning. Hold what is printed in a
  snapshot that runs the built `ferr`, the same on every platform, with the exit code and both
  streams. Say in the PR what changes for a script that works today.

### Java syntax

- **Covers:** the lexer, the syntax tree, the parser, the placing of comments and the documentation
  comment parsers. That includes the grammar description, the generator that reads it, and what it
  writes. The design documents describe them: [the lexer](../design/lexer.md),
  [the syntax tree](../design/syntax-tree.md), [the parser](../design/parser.md),
  [where a comment belongs](../design/comments.md) and
  [documentation comments](../design/doc-comments.md).
- **Why:** everything after it believes it. A wrong token or a wrong tree makes every later result
  wrong while it still looks right.
- **A change must:** cite the section of the Java Language Specification, or the JEP, for each rule
  it adds. Learn what javac or the JDK does by running it, and hold it with a test. Keep every byte
  of a file in exactly one token. Never edit a generated file by hand.

### The configuration file

- **Covers:** what a `ferrocup.toml` means: its keys, the values each takes, its defaults, the form
  of the line that sets `ferrocup-version` and the expression that finds it, the code of each
  problem, and how settings are written as such a file. Also what a pattern matches, in its lists
  and in a `.gitignore` file alike, what leaves a path out, and which `ferrocup.toml` applies to it.
  [The design document for the configuration](../design/config.md) describes them.
- **Why:** a key is a contract with every project that sets it. A key that changes its meaning
  breaks a project without a word: a file is left out, or read as another Java version, and the
  result still looks right. A pattern that matches other files than Git's does the same. An editor's
  extension and a build tool hold copies of the expression.
- **A change must:** change the design document first when a key, a value, a default or the
  expression changes, with the maintainer's yes. Keep what an accepted file means: a text that was
  read before is read the same way, or is reported as an error that says what to do. Report a
  mistake, and never pass over it. Keep each code as it is once it is released. Keep the settings a
  function of the text alone. Match a path as Git does, but for the differences that the design
  document lists: record Git's answer for each new case with `just record-git-ignore`, and never
  write one by hand. Run the fuzz targets `config` and `gitignore`.

### Writing files

- **Covers:** the code of `ferrocup_workspace` that changes a file on the disk: how the file is
  opened, the check that it still holds what was read, the order of the steps of a write, what puts
  the old text back after a failure, one write at a time, and the stop flag that keeps a write from
  starting. [The design document for the workspace](../design/workspace.md#writing-a-file-in-place)
  describes it.
- **Why:** a mistake loses a person's source, or a save they made a moment ago. A write goes into
  the file itself, so there is no other copy to go back to.
- **A change must:** finish everything that can fail, but the write itself, before the first byte of
  the file changes. Never write into a file that does not hold what was read from it. Never make,
  empty, rename or remove a file. Never cut short a write that has begun because a stop was asked
  for. Say in the error what the file holds afterwards, and never report a file that may be damaged
  as one that is as it was. Test a failure at every step of a write, and of putting the old text
  back, and what it leaves in the file as well as the error. Run the tests on Linux as an ordinary
  user too, because nothing holds the superuser back.

### The check of a download

- **Covers:** the check of a downloaded or installed `ferr`, the public keys a checker carries, what
  is downloaded and from where, and which program an editor's extension starts: the one a setting
  names, or the copy it downloaded. [The design document for the check](../design/download-check.md)
  describes the check, and [the one for the VS Code extension](../design/vscode-extension.md) the
  choice of program.
- **Why:** it decides which program runs on a person's machine.
- **A change must:** keep the keys and the address where no setting, environment variable or test
  can change them in the package that ships. Test with keys that the test makes, never with the real
  ones. Leave the real keys to the maintainer, who supplies them. Read the path of `ferr` only from
  a person's own settings, never from a workspace or a folder. Let a repository choose only the
  version of a signed release, never a path or an address.

### The release job and the signing tool

- **Covers:** the workflow that makes a release, the tool that signs, and the tools the job's stages
  run. [The design document for a release](../design/release.md) describes them.
- **Why:** a mistake reaches every user at once and cannot be taken back.
- **A change must:** keep every action pinned to a full commit and every container image to a
  digest. Keep a job that holds a secret to one thing. A change to a stage that a dry run reaches is
  tried in one, which the maintainer starts, before it is called done. A change to a stage, or to a
  part of one, that only a real release runs says in the PR that no run has tried it. No agent sees
  a private key or a token, starts a release, publishes or tags.

### The comparison with javac

- **Covers:** the code that compares Ferrocup with javac, the Java program that drives javac, and
  the list of known differences.
  [The design document for the comparison](../design/javac-comparison.md) describes them. It also
  covers the comparison of the documentation comment parsers with the JDK: its comparing code, its
  Java programs and its list of known differences, which
  [the design document for documentation comments](../design/doc-comments.md) describes.
- **Why:** this is the check behind property 3, so a mistake in it hides a real difference and
  nothing else shows it. The comparison of the documentation comment parsers is the one outside
  check of those parsers, so the same holds for it.
- **A change must:** get the maintainer's yes for each new entry in the list, and keep an entry as
  narrow as its rule can be made. A recorded answer is written only by running javac, and a change
  to one says why the old answer was wrong or what moved it.

### The formatter's output

- **Covers:** what `ferrocup_java_format` writes: the document and its count of tokens, the layout,
  and each rewrite, with what it is allowed to do to the tokens it replaces.
  [The design document for the formatter](../design/formatter.md) describes the crate, and
  [the one for its style](../design/format-style.md) says what it writes.
- **Why:** it changes source code in place. A wrong rule can drop a token or a comment, or change
  what a program means, while the result still looks like Java.
- **A change must:** keep every token and every comment, but for what a rewrite that the style lists
  may do. Never let text that is not in the file be made outside a rewrite. Never loosen what a
  rewrite may do beyond what the style says of it. Keep a mistake an error that leaves the file as
  it is, in a release build too. Test the count with a rule that is written wrong on purpose for
  each thing it guards. Run the fuzz target `format`.

### The check that formatting kept the program

- **Covers:** `ferrocup_java_format_check`, which checks property 5, and each change it allows
  between the input and the result. [The design document for the formatter](../design/formatter.md)
  describes it.
- **Why:** it is the guard against a formatter that changes a program. A mistake in it lets such a
  result through, and the result still looks formatted.
- **A change must:** allow only a rewrite that the style lists, as narrowly as its rule can be made,
  and refuse it when its option is off. Keep the crate free of the formatter's code, so that one
  mistake cannot be in both. Come with a pair of files that the check must refuse for each thing it
  guards. Run the fuzz target `format`.

### Keeping open documents in step with the editor

- **Covers:** the code of the language server that applies an editor's changes to the text it holds,
  and that turns the editor's positions into offsets and Ferrocup's edits into the editor's units.
  [The design document for the language server](../design/language-server.md) describes it.
- **Why:** an edit worked out from text that differs from the editor's damages unsaved work, and
  nothing reports it.
- **A change must:** let go of a document whose text the server can no longer be sure of, and never
  guess. Be tested in each unit for positions the server offers, with each line ending, and with
  characters outside ASCII.

### The code that catches an interrupt

- **Covers:** the module `interrupt` of `ferrocup_cli`, the one place in what ships with `unsafe`
  code. [The design document for the command-line frame](../design/cli.md) describes it.
- **Why:** on Linux and macOS it runs in the middle of whatever a thread was doing. A call that is
  not allowed there can hang or damage the process, on rare runs that no test shows.
- **A change must:** do only what POSIX allows in a signal handler, which rules out allocating,
  taking a lock, printing and anything that can panic. Keep the `unsafe` code to calls of the
  system. Run the tests that send an interrupt on Linux and macOS, and check the types for Windows
  with Clippy.

### The allocator that counts memory

- **Covers:** the global allocator in the benchmark package, which is the only `unsafe` code outside
  tests and `ferr`. [The design document for the benchmarks](../design/benchmarks.md) describes it.
- **Why:** a mistake in an allocator corrupts memory in ways no test of Ferrocup's own would show.
- **A change must:** keep it to one small file that passes each call on to the system's allocator
  and adds to a counter. It stays in the benchmark package and is never built into anything that
  ships. `unsafe` code anywhere else still needs the maintainer's yes.
