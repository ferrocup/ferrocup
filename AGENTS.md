# AGENTS.md: Ferrocup

These are the main instructions for every coding agent working in this repository. Codex, Cursor,
Copilot, Gemini, Claude Code and others read this file. `CLAUDE.md` imports it.

The closest `AGENTS.md` to the file you are editing takes precedence. Keep this file short and put
details in `docs/`.

## What Ferrocup is

Ferrocup is a toolchain for Java, written in Rust: one native binary, `ferr`, that formats and lints
Java code. Its priorities are strictly ordered: correctness, user experience, performance. When they
conflict, they win in that order.

## Repository map

```
README.md             what Ferrocup is, for people
CHANGELOG.md          what each version changed, for people: its text is that of the release
LICENSE-MIT           the MIT license
LICENSE-APACHE        the Apache License 2.0
SECURITY.md           how to report a security problem, for people
AGENTS.md             these instructions
CLAUDE.md             imports AGENTS.md and adds what only Claude Code needs
Cargo.toml            the workspace: its version, its lints
.cargo/config.toml    what Cargo passes to the compiler for the Windows builds
rust-toolchain.toml   the pinned Rust toolchain
clippy.toml           the settings of Clippy's lints
rustfmt.toml          the settings of rustfmt
justfile              the checks, each a recipe; `just` alone runs the default ones
deny.toml             what is checked of the dependencies
.oxfmtrc.json         the settings of oxfmt, which formats Markdown, JSON, YAML, TOML, TypeScript
package.json          the npm tools the checks use, installed by `just setup`
pnpm-workspace.yaml   how pnpm installs them
crates/               the crates, one folder for each
editors/vscode/       the VS Code extension, a package of its own in TypeScript
playground/           the page that runs the formatter in a browser, a package of its own in TypeScript
tools/stable/         the workspace for stable Rust, which holds the tools, each in its folder
tools/nightly/        the workspace for nightly Rust, which holds what the fuzz targets are built in
tools/javac/          the Java program that prints what a JDK's javac reads from a file
tools/doc-comments/   the Java programs that print how a JDK reads documentation comments, and the
                      hand-written comments with the JDKs' recorded answers
tools/release-run/    the fixed set of Java files that a release is tried on, and the
                      script that does it
tools/jdks.txt        the build of the JDK that answers for each Java version in a check
docs/product.md       what Ferrocup promises, and to whom
docs/architecture.md  the planned crates and the rules between them
docs/benchmarks.md    the numbers of the benchmarks, as measured
docs/design/          the design documents, one for each component
docs/roadmap.md       the milestones, in order
docs/guide/           the user guide, for the people who use Ferrocup
docs/agents/          agent guidance: provenance, high-risk areas, Rust, verification
.agents/skills/       task playbooks any agent can follow (see "Skills" below)
.claude/              Claude Code settings and hooks (other agents: ignore)
.github/              the pull request template, the workflows, the check of a title, the
                      settings of actionlint
```

Update this map in the change that adds, moves or removes something it lists.

## Plans and designs

The plan documents say what Ferrocup will be: the product document, the architecture document, the
design documents and the roadmap. Read the ones that cover your task before you start.

- **[The product document](docs/product.md)** says what Ferrocup promises, and to whom.
- **[The architecture document](docs/architecture.md)** names the crates and the rules that hold
  across them.
- **A design document,** `docs/design/<component>.md`, is lasting. It is written, and approved by
  the human, before the code that depends on it. It says what the component is for, its decisions
  and the reason for each, how it is checked and against what, what was consulted, and its open
  questions. It holds no work orders, branch names or progress notes. A component is a part of
  Ferrocup whose decisions are approved together: usually one crate, sometimes a command, a check
  against an outside tool, a style or a process. Every crate in the architecture document's table is
  covered by a design document, its own or one it shares, unless the roadmap says why it needs none.
- **[The roadmap](docs/roadmap.md)** lists the milestones in order, and what each must decide, build
  and show. The change that closes a milestone marks it done there.

Two rules cover all of them:

- **If two disagree, the earlier in the list above is right** and the other changes.
- **An open question lives in the document that owns it,** and names the milestone that decides it.
  When it is answered, the answer is written in and the question is deleted.

## Guidance arrives with what it governs

This file and `docs/agents/` describe only what is in the repository, or what a plan document in it
records. A rule about a part of Ferrocup, such as a component, a command, a file or a check, is
added in the change that designs or builds that part, and not before. If you are about to write a
rule for something that doesn't exist yet, stop: it belongs in that later change.

## Rust code

Before you write Rust or run Cargo, read [docs/agents/rust.md](docs/agents/rust.md). It says how a
crate is set up, how an exception to a lint is written, and which commands to run. `just` runs every
default check, and `just format` formats Rust, Markdown, JSON, YAML, TOML and TypeScript.

## High-risk changes

Before you start, check whether the task makes a change listed in
[docs/agents/high-risk-areas.md](docs/agents/high-risk-areas.md).

If it does, say so in one line at the start of your work, and follow the extra requirements for the
area. Before the change is called done it gets a second review, by the most capable model available
or by the human, working from the diff and not from the author's summary.

Stop and report, rather than trying another variation, when:

- The same failure has survived two fix attempts.
- The change turns out to touch a high-risk area you didn't expect.
- Something starts failing that you did not mean to touch.
- The plan doesn't settle a question about Java semantics, an upstream tool's behavior, or possible
  design.

## Guardrails

### Never

- Read, copy or translate source from another project, the web or a dependency, unless its license
  is compatible with both the MIT license and the Apache License 2.0. That includes test files.
  Reading has one exception: source of a project that is not related to lexing, parsing, formatting
  or linting may be read where its license allows that, though nothing of it is copied or translated
  unless its license is compatible with both. The source of a tool that Ferrocup competes with, or
  is checked against, is never read, whatever its license. Otherwise run the tool instead: its
  output, command line and user documentation may be used. When you do read or copy from a project,
  say so in a comment where it is used and in the description of the change, and follow the
  requirements of the license the code is taken under. A test reduced from fetched test input is the
  exception: neither the test nor the description of the change names where it came from.
  [docs/agents/provenance.md](docs/agents/provenance.md) has the full rules.
- Fetch the tests of a tool Ferrocup competes with, for any purpose. They are never downloaded,
  stored or read, so that no license conflict or concern can arise.
- Commit content fetched from another project, unless its license allows it. The requirements of
  that license are followed, and they must still let Ferrocup be offered under the MIT license or
  the Apache License 2.0, at the user's choice. Code fetched as test input is never committed,
  whatever its license.
- Edit the license files, `LICENSE-MIT` and `LICENSE-APACHE`. The human changes them.
- Edit `Cargo.lock` or `pnpm-lock.yaml` by hand. Cargo and pnpm write them.
- Edit a file in a `src/generated/` folder by hand. `just generate` writes them.
- Publish, yank or tag releases. Never force-push. Never push to `main`.
- Read or print real credentials. That includes `~/.cargo/credentials*`, `.env` files and tokens in
  environment variables. Never log URLs that contain userinfo.
- Change a test's expectation just to make it pass, without explaining why the old expectation was
  wrong.

### Ask first (stop and get a human yes)

- Adding a dependency, a new crate, or `unsafe` code.
- Moving the Rust toolchain, or loosening a lint for the whole workspace, in the root `Cargo.toml`
  or in `clippy.toml`.
- Allowing a license or a source in `deny.toml`, or ignoring an advisory there.
- Loosening a setting of `pnpm-workspace.yaml`, such as letting a package run a build script.
- Departing from a decision a plan or design document records. Change the document first.
- Removing or loosening a rule in any `AGENTS.md`, in `CLAUDE.md` or in `docs/agents/`. Adding a
  rule, or updating the map as things land, needs no ask.
- Choosing a permanent public identifier, such as a package's name on a registry.

### Always

- Start from what is written down. Once a plan or design document covers an area, don't reopen the
  decisions it records. If the work shows it is wrong, stop and say so, then change the document in
  the same change as the code, with the human's agreement.
- Keep each change small and about one thing. A change of more than ~400 lines of non-test code
  should only be done when necessary.
- Add a regression test that fails before the fix and passes after it.
- Update docs in the same change as the behavior they describe, and the plan or design document a
  change departs from.
- When Java semantics are involved, cite the JLS, JVMS or JEP section in a comment rather than
  quoting it at length. When the behavior of a tool whose source may not be read is involved, find
  out by running the tool, and encode the answer in a test. Don't guess, and don't write expected
  output from memory.

## Pitfalls

- **Unicode escapes in tool input.** A literal Java Unicode escape (a backslash, `u` and four hex
  digits) written through an agent's edit or write tool, or a heredoc, can arrive as the decoded
  character. The file is then wrong without breaking any build. Build the backslash in a script
  (such as Python `chr(92) + "u007d"`), then grep the file to confirm it landed.

## Definition of done

1. The checks in [docs/agents/verification.md](docs/agents/verification.md) that cover the change
   pass, and you list exactly which you ran and which you skipped.
2. New behavior has tests. Bug fixes have a regression test.
3. Docs are updated (see "Always").
4. For high-risk changes, the second review was done and is noted in the PR.
5. The PR description discloses AI assistance: exact model and version, and reasoning effort. If you
   don't know the exact model or effort, say so; don't guess.

## Skills

Task playbooks live in `.agents/skills/<name>/SKILL.md`. When a task matches one, read the whole
file before you start.

| Skill                                          | Use it when                                                           |
| ---------------------------------------------- | --------------------------------------------------------------------- |
| [pr-writer](.agents/skills/pr-writer/SKILL.md) | Writing a PR title or description, or before opening or updating a PR |

## Commits and PRs

- **PR titles and commit subjects** are scoped Conventional Commits, `type(scope): subject`. The
  subject states what changes, not the file. Example:
  `docs(agents): say when a change needs a second review`. CI checks a PR's title.
- **Every commit stands alone.** Each one does one thing and passes the checks that apply to it.
  Nothing in it refers to something that only a later commit adds or documents. That covers a file,
  a command or a check, and equally a part of Ferrocup: a component, a feature, a behavior or a
  decision. Guidance, comments and messages count as much as links and code.
- **Two things are exempt.** A plan document, because it exists to describe what isn't built: it may
  name, as plain text, something a later change will add, though a link still waits for the file.
  And the permission rules and hooks in `.claude/`, because a guard is in place before what it
  guards: they may name a file or command that doesn't exist yet.
- History on `main` is linear: rebase, never merge.
- Agents do not push or open PRs unless the human asks them to.
- Write PRs with the pr-writer skill, and fill in
  [the PR template](.github/pull_request_template.md) completely, including the risk areas and the
  AI disclosure. A change in behavior shows before and after output captured by actually running it.
