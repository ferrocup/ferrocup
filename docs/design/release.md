# Design: a release

This document covers a release of Ferrocup: how versions are numbered, the job that builds, checks,
signs and publishes the eight builds of `ferr` and the VS Code extension's package, the tool that
signs, and the keys. Milestone 6, "First release", of [the roadmap](../roadmap.md#6-first-release)
builds it. Where it disagrees with [the product document](../product.md) or
[the architecture document](../architecture.md), they are right and this one changes.

## What it is for

A release is the only way `ferr` reaches a person who did not build it. A mistake in one reaches
every user at once and cannot be taken back, so a release is made by one job that checks everything
it can before anything is signed, and signs before anything is public.

Three other design documents cover parts of a release and are not repeated here: the one for the
license notices (the list each build carries, and `ferr licenses`), the one for the check of a
download (what the VS Code extension does with a build and its signature), and the one for the user
guide.

## Already decided

| What                              | Decision                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | Recorded in                                                                                                                |
| --------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| The builds                        | Eight, from one commit: Linux for glibc 2.28 and later and for musl, macOS and Windows, each for x86-64 and ARM64. The musl build links nothing from the system when it runs                                                                                                                                                                                                                                                                                                 | [The product document](../product.md#releases)                                                                             |
| The runs                          | Each build runs on its own platform, the musl builds also on Alpine and the glibc builds also on AlmaLinux 8. All twelve runs give the same results, byte for byte, whatever order files are reported, but for the notices, which are each build's own                                                                                                                                                                                                                       | [The product document](../product.md#releases)                                                                             |
| Builds that need too much         | A glibc build that needs a glibc newer than 2.28 fails the release, and so does a Windows build that needs a C runtime DLL                                                                                                                                                                                                                                                                                                                                                   | [The product document](../product.md#releases)                                                                             |
| Where a release is published      | The builds of `ferr` to GitHub releases. The VS Code extension to GitHub releases, the VS Code Marketplace and the Open VSX Registry                                                                                                                                                                                                                                                                                                                                         | [The product document](../product.md#where-a-release-is-published)                                                         |
| The signature                     | A detached ECDSA signature on P-384 with SHA-384, in DER, signed by RFC 6979, over the ASCII line `ferr <version> <target>`, a line feed, and the bytes of the binary                                                                                                                                                                                                                                                                                                        | [The product document](../product.md#how-a-download-is-checked)                                                            |
| The targets                       | Named as Rust names them; the product document lists the eight names                                                                                                                                                                                                                                                                                                                                                                                                         | [The product document](../product.md#how-a-download-is-checked)                                                            |
| The keys                          | The private key is a secret that only the release job can read. A checker carries two public keys. The next key's private half stays offline with the maintainer                                                                                                                                                                                                                                                                                                             | [The product document](../product.md#how-a-download-is-checked)                                                            |
| A change of key                   | When the key may have been exposed, or when the maintainer changes, and not on a schedule                                                                                                                                                                                                                                                                                                                                                                                    | [The product document](../product.md#how-a-download-is-checked)                                                            |
| The attestation                   | Each release gets an artifact attestation that ties each build to the job that made it. Nothing in Ferrocup checks it; a person can                                                                                                                                                                                                                                                                                                                                          | [The product document](../product.md#how-a-download-is-checked)                                                            |
| The network                       | `ferr` never uses it                                                                                                                                                                                                                                                                                                                                                                                                                                                         | [The product document](../product.md#what-it-is)                                                                           |
| Agents                            | No agent sees a private key, starts a release, publishes or tags                                                                                                                                                                                                                                                                                                                                                                                                             | [The product document](../product.md#how-a-download-is-checked), and the guardrails of [AGENTS.md](../../AGENTS.md)        |
| The crates                        | They are not published                                                                                                                                                                                                                                                                                                                                                                                                                                                       | [The architecture document](../architecture.md#the-crates)                                                                 |
| Where the signing tool lives      | In `tools/`, in the workspace for stable Rust, outside the main workspace                                                                                                                                                                                                                                                                                                                                                                                                    | [The architecture document](../architecture.md#rules-that-hold-everywhere)                                                 |
| Starting a release                | The maintainer, by hand. Nothing else can                                                                                                                                                                                                                                                                                                                                                                                                                                    | Decided by the maintainer; recorded here                                                                                   |
| What `ferr --version` prints      | The version alone: one line, `ferr <version>`, with no commit, target or build time                                                                                                                                                                                                                                                                                                                                                                                          | Decided by the maintainer; recorded in the design document for the command-line frame                                      |
| The signing tool                  | A crate of its own, outside the crates that ship, so that no signing code is in `ferr`                                                                                                                                                                                                                                                                                                                                                                                       | Decided by the maintainer; recorded here                                                                                   |
| Reports of security problems      | Made privately, through GitHub's private vulnerability reporting, and not in a public issue. The policy aims to acknowledge a report within seven days                                                                                                                                                                                                                                                                                                                       | Decided by the maintainer; recorded here                                                                                   |
| The checks before a release       | Every check that is asked for, can fail and has a CI job of its own must have passed on the commit before a real release starts: the comparisons with javac, with the JDK's reading of documentation comments and with the reference formatter, the check of the identifier tables, and any other such check that exists then. A benchmark never fails, a check made by hand has no CI job, and a fuzz target gives another answer each time, so none of these is waited for | Decided by the maintainer; recorded here                                                                                   |
| The image for the glibc builds    | AlmaLinux 8 itself, with the pinned toolchain installed in it. It is one image for building and for the run                                                                                                                                                                                                                                                                                                                                                                  | Decided by the maintainer; recorded here                                                                                   |
| The signing library               | The `p384` crate gives the signing tool ECDSA on P-384, in the `tools/` workspace only, on one condition: the vectors of RFC 6979 pass with it. It brings `subtle`, which is under the BSD 3-Clause license, so the check of licenses allows that license for the `tools/` workspace. None of it is built into `ferr`                                                                                                                                                        | Decided by the maintainer; recorded here, and named in [the roadmap](../roadmap.md#6-first-release)                        |
| The systems' own signing          | The macOS and Windows builds are not signed with those systems' own schemes, at first                                                                                                                                                                                                                                                                                                                                                                                        | Decided by the maintainer; recorded here                                                                                   |
| The last stages                   | No stage downloads a published build to try it, and the Publish stage does not download the draft release's files to check them before it makes the release public. The Extension stage follows the Publish stage directly                                                                                                                                                                                                                                                   | Decided by the maintainer; recorded here                                                                                   |
| The tool for the job's checks     | `ferrocup_tool_release`, a new crate in `tools/stable/release`, holds the logic of the stages that decides pass or fail. It signs nothing, holds no secret and publishes nothing                                                                                                                                                                                                                                                                                             | Decided by the maintainer; recorded here and in [the architecture document](../architecture.md#rules-that-hold-everywhere) |
| The maintainer's approvals        | A real release takes four: to start it, before the key is read, before anything is public, and before the extension goes to the registries                                                                                                                                                                                                                                                                                                                                   | Decided by the maintainer; recorded here                                                                                   |
| The publishing tools              | The Extension stage publishes with each registry's own tool: `@vscode/vsce` for the VS Code Marketplace and `ovsx` for the Open VSX Registry, each pinned to one version                                                                                                                                                                                                                                                                                                     | Decided by the maintainer; recorded here, and named in [the roadmap](../roadmap.md#6-first-release)                        |
| Signing in to the registries      | The extension goes to the VS Code Marketplace and to the Open VSX Registry with each registry's own trusted publishing, so no token for either is stored                                                                                                                                                                                                                                                                                                                     | Decided by the maintainer; recorded here                                                                                   |
| What `tools/` holds for a release | Besides the tools: the fixed set of Java files that the twelve runs format, which is a small project, and one POSIX `sh` script, which drives a run                                                                                                                                                                                                                                                                                                                          | [The architecture document](../architecture.md#rules-that-hold-everywhere), and decided by the maintainer; recorded here   |
| Programs the job runs             | The runner's own `readelf`, to read what a glibc build needs and imports; the macOS runner's own `otool`, `nm` and `codesign`, to read a macOS build's libraries, imports and signature; `llvm-readobj`, from the `llvm-tools` component of the pinned toolchain, to read what a Windows build imports; and the runner's own `tar`, `zip` and `unzip`, to make and open archives. No dependency is added for any of them                                                     | [The roadmap](../roadmap.md#6-first-release), and decided by the maintainer; recorded here                                 |
| The first versions                | The version starts at 0.0.1. Releases may be made before 0.1.0, which is the first official release, meant for early public use                                                                                                                                                                                                                                                                                                                                              | Decided by the maintainer; recorded here                                                                                   |
| A linker for the glibc builds     | If the AlmaLinux 8 image holds none, the job installs one from AlmaLinux's own repositories, with each package pinned to an exact version. No image of Ferrocup's own is made                                                                                                                                                                                                                                                                                                | Decided by the maintainer; recorded here                                                                                   |
| A pair with no runner             | A pair of system and CPU that GitHub offers no runner for is dropped: its builds are not made                                                                                                                                                                                                                                                                                                                                                                                | [The product document](../product.md#releases), and decided by the maintainer; recorded here                               |
| The tracer of system calls        | `strace`, for the four native runs on Linux. The runner's own copy is used if it has one. If not, the job installs it from Ubuntu's archive at an exact version                                                                                                                                                                                                                                                                                                              | [The roadmap](../roadmap.md#6-first-release), and decided by the maintainer; recorded here                                 |

## Decisions

### A version is three numbers, and one release holds everything

A version is `MAJOR.MINOR.PATCH`: three decimal numbers with no leading zero, joined by full stops,
in the form Semantic Versioning 2.0.0 gives. There is no prerelease part and no build part. The
version starts at 0.0.1, which the root `Cargo.toml` holds from its first change. Releases may be
made before 0.1.0. 0.1.0 is the first official release, the one meant for early public use. The
maintainer decided this.

One release holds the eight builds of `ferr` and the VS Code extension's package, all with the same
version and all made from one commit. There is never a release of one without the other.

**Why:** the version is written into the line that is signed, into file names and into a tag, so its
form has to be small enough for every checker to test before it uses it. A trial of the release job
is a dry run (below), so no prerelease form is needed. One version for `ferr` and the extension
means one number names a release, and one set of notes covers both. The extension does not run only
the `ferr` of its own version: it runs the version a project names, and the two agree on a protocol
version, as the design document for the VS Code extension describes.

An alternative is to give the extension a version of its own. It lets the extension be fixed without
a new `ferr`, and it costs a second number for a person to follow and a second kind of release. It
loses while there is one editor extension and one maintainer.

### What stays the same between versions

In every version, whatever its number:

- the form of a version, the tag `v<version>`, the names of a release's files, the names of the
  targets, the line that is signed and the algorithm of the signature;
- the line that `ferr --version` prints, which is `ferr <version>`;
- that 0 means success and 101 means Ferrocup itself failed.

**Why:** a checker or a script written for one release has to be able to read another.

Between two versions that differ only in `PATCH`:

- the formatter's output for the same file, Java version and configuration is the same, except where
  the old output was wrong: it broke a property of
  [the architecture document](../architecture.md#how-correctness-is-shown), or it was not the
  written style;
- every key of `ferrocup.toml`, its values and its default stay; so do every command, option and
  exit code;
- the version of its own protocol that `ferr lsp` reports is the same, so an extension that works
  with one of the two works with the other.

While `MAJOR` is 0, a change of `MINOR` may change anything not in the first list. The release notes
name each change that alters the formatter's output, or that changes or removes a key, an option or
an exit code.

**Why:** a team that checks formatting in CI needs to know which updates can make that check fail. A
patch release then never does, unless the team's files were formatted wrongly before.

What 1.0.0 promises is an open question below.

### One place holds the version

The version is the `version` of `[workspace.package]` in the root `Cargo.toml`. Every crate that
ships takes it from there. `ferr --version` prints what Cargo gives the build, and nothing else in
Rust code writes the number.

The extension's manifest has a `version` of its own, because its format has to hold one. It is a
copy. A default test fails when it differs from the root `Cargo.toml`. The extension's own tests
make that comparison: they read the manifest with the runtime's own reader of JSON, and the one
`version` line of the root `Cargo.toml` as text, so no dependency is added for it. The user guide's
mentions of a version are copies too, and its own design document says how they are checked.

The fixed set that the twelve runs format holds a copy in each of its `ferrocup.toml` files, because
`ferr` takes no other version than its own there. A default test of the release tool holds each to
the root `Cargo.toml`.

**Why:** a copy that is checked on every change cannot drift, and each format keeps a file its own
tools can read. An alternative is to write the manifest's version when the package is made. It loses
because the extension, run from the repository, would then carry no real version.

### Release notes are part of a release

The repository has one `CHANGELOG.md` at its root, with a heading for each version, newest first.
The text under a version's heading becomes the text of its GitHub release. A release does not start
when the heading for its version is missing. That text links to the user guide at the tag
`v<version>`, which the design document for the user guide relies on, and a release does not start
when the link is missing.

**Why:** the promise about what stays the same is only useful if each release says what changed.

### One job makes a release, in stages

A release is made by one workflow of GitHub Actions with one trigger: it is started by hand, with
the version typed in and a `dry-run` choice that is on unless it is turned off. It has no schedule
and no trigger from a push, a tag or a pull request. Its stages, in order:

| Stage     | What it does                                                                                                                                                                                                         | Holds a secret |
| --------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------- |
| Ready     | Checks that the release may start, and checks it again right before Sign (below)                                                                                                                                     | No             |
| Build     | Builds the eight targets from the one commit, and the signing tool                                                                                                                                                   | No             |
| Run       | The twelve runs                                                                                                                                                                                                      | No             |
| Check     | Compares the runs; checks what each build but the musl ones needs of its system; checks that no traced run used the network                                                                                          | No             |
| Pack      | Makes the archives and the extension's package                                                                                                                                                                       | No             |
| Sign      | Waits for the maintainer, then signs each build. Does nothing else                                                                                                                                                   | The key        |
| Verify    | On each platform but macOS on x86-64, checks each signature with the extension's own checker and the public keys in the packed extension. One job then makes the list of checksums, now that every other file exists | No             |
| Publish   | Waits for the maintainer, then publishes to GitHub releases with the attestation                                                                                                                                     | No             |
| Extension | Straight after Publish, waits for the maintainer, then sends the extension's package to the VS Code Marketplace and to the Open VSX Registry, each in a job of its own                                               | No             |

Rules that hold for every stage:

- **Every stage uses the same commit,** the one the workflow was started on.
- **A job that holds a secret does one thing.** It builds nothing, restores no cache, and runs only
  a program that an earlier job built. A job that publishes to a registry holds no stored secret,
  but it can get a credential, so it keeps the same rule with one exception: it runs the publishing
  tool for that registry, at a pinned version: `@vscode/vsce` for the VS Code Marketplace and `ovsx`
  for the Open VSX Registry, as the maintainer decided. Each file passes from job to job with its
  SHA-256, which is an output of the job that made it and may be handed on by another, and the
  receiving job checks the hash before it uses the file.
- **Every action is pinned to a full commit, and every container image to a digest,** with a comment
  that says how it is raised.
- **The workflow's own permissions are none,** and each job asks for only what it needs.
- **A dry run does every stage up to Verify and stops.** It signs with a key pair made inside the
  run, names no protected environment and reads no secret. Its Verify stage checks against that
  run's public key. Its Pack stage does not fail for a package that holds no public keys: it lists
  that, as Ready lists what a real run would still need. It may run on any branch, once the
  workflow's file is on `main`: GitHub's documentation says that it offers a start by hand only for
  a workflow on the default branch.
- **A version that the real key has signed is published or never used again.** If a real run stops
  after Sign, the next release takes a new number. The Ready stage holds a real run to this, as the
  maintainer decided. GitHub does not keep a run for ever, so the check covers the runs that it
  still lists.

Ready checks, for any run: the version typed is three numbers and equals the root `Cargo.toml`'s.
For a real run it also checks that the run is on `main`, at its newest commit; that the default
checks passed on that commit; that every check that is made on macOS passed on it, which run every
night or by hand and not on each push; that the checks that are asked for passed on it too, as the
job learns from the runs of their CI jobs on that commit, which it asks GitHub for; that the
extension's manifest has the version and `CHANGELOG.md` has its heading, with the link to the user
guide at the tag under it; that no tag `v<version>` exists; that no earlier real run for that
version reached the Sign stage, which it asks GitHub for; that the extension carries two different
public keys; and that the protected environments exist, require the maintainer's approval and take
only `main`. Last, the stage runs `just advisories`, which looks for security advisories against
what ships. A dry run lists what a real run would still need and goes on.

The maintainer decided that a real release waits for every check that is asked for, can fail and has
a CI job of its own, such as the comparisons with javac and with the reference formatter. A
benchmark never fails, and a check made by hand has no CI job, so neither is waited for. Neither are
the fuzz targets, as the maintainer decided: each run tries other random input, so what a run finds
can be much older than the commit it ran on, and a pass does not say that nothing is there.

How Ready checks these, and what else holds for a real run:

- **A real run waits for every workflow in `.github/workflows`** but the ones that the tool names
  with a reason, so a new check is waited for until a person decides otherwise. The newest run of
  each on the commit must have passed. It has to be a run on `main` that a push, the schedule or a
  person started. A run for a pull request does not count, because it checks what a merge would
  give. A nightly run stops early when the newest finished run on the same commit passed, and that
  counts: the checks have passed on that commit.
- **Everything on macOS is in one workflow, `macos.yml`,** but for the jobs of a release: the
  default checks, the test in a real editor, the parser's limits and the playground's page. It runs
  every night when `main` has changed, and by hand. Every other workflow that is waited for runs on
  Linux or Windows, for each push to `main` and for each pull request that can change what it
  checks. The maintainer decided this, because GitHub's Macs often came late or not at all, and the
  ones that are used now are paid for by the minute. The newest run of a workflow is the one that
  counts, so a workflow that did both would pass on a push with nothing run on macOS. A test of the
  tool holds this.
- **The formatter is checked on the corpus by a workflow of its own, `corpus.yml`,** which runs
  `just format-corpus` and `just compare-corpus` on Linux. It runs for each push to `main`, so a
  release waits for it on its commit. It does not run at night too: the corpus and the formatters
  are pinned, so a second run on the same commit would show nothing new.
- **The fuzz targets run in `fuzz.yml`, and no release waits for it.** Each runs for 3 minutes on
  Linux, in a job of its own, every night when `main` has changed, and by hand. A run that fails is
  red, and keeps the input that did it for as long as GitHub keeps such files. It is tried again the
  next night, and can then pass with nothing changed, so a failed one has to be looked at. A test of
  the tool holds its list of targets to the ones that are there.
- **Before a real release the maintainer starts `macos.yml` by hand,** or waits for the night,
  because it has not run on a commit that has just landed.
- **A Mac has an ARM64 CPU, but where x86-64 is needed,** as the maintainer decided. That is one
  job, the run of the x86-64 build, and it is on GitHub's Mac.
- **The Macs with ARM64 are Namespace's,** a paid service, as the maintainer decided. They run the
  checks in `macos.yml`, and in a release both builds for macOS, the check of what those need, the
  run of the ARM64 one, and Verify. GitHub's own came late or not at all: from 27 to 29 December
  2026, about a third of the jobs that asked for one were cancelled without it. Every other runner
  is GitHub's. None of the jobs that Namespace runs holds a secret, may write to the repository or
  names a protected environment, and a test of the tool holds that for the release. The label is the
  name of a profile in Namespace's settings, which holds the version of macOS and the size of the
  machine, so a change of either there is not seen in the repository. The profile is to have no
  cache, so that a build takes in nothing that an earlier job left. **What it costs in trust:**
  Namespace's machines make the two builds for macOS that are then signed, so a build that was
  changed there would be signed too. The runs would show it only if it behaved otherwise on the
  fixed set of files. No other build can be changed there unseen: a job can set every output that it
  declares, and so can a program that it runs. So the builds for macOS are made in a job of their
  own and run in another, on GitHub's Mac too. Neither declares a hash for another system, and a
  test holds that. A check that runs there could report a pass that is false.
- **What Namespace's GitHub app may do is part of that trust.** Its documentation says that it asks
  to write to actions, to the organization's runners and to the repository's administration, and
  that runners for the whole organization need fewer permissions, which its support sets up. As far
  as is known, the right to administer reaches the environments that guard signing and publishing.
- **A pull request from outside starts nothing until the maintainer approves it,** by a setting of
  the repository. No workflow sends a pull request to a Mac, but a pull request can change a
  workflow to ask for one. GitHub advises against runners other than its own for a public repository
  for that reason, and by default a runner group of an organization refuses one.
- **Security advisories are looked for here and nowhere else, and only for what ships:** the crates
  that are built into `ferr`, and the packages under `dependencies` in the extension's manifest. No
  tool that builds, tests or signs is looked at. Any advisory stops a real run. The maintainer
  decided this: a flaw in a tool that ships to nobody is no reason to hold back a change or to
  override a version. What it costs is that an advisory against a version that is already released
  goes unseen until the next run, or until a person runs the recipe.
- **An environment waits for the maintainer's account alone.** Its setting that lets administrators
  pass the approval by is off, and so is the one that keeps a person from approving a run they
  started, because the maintainer does both.
- **A job that was to sign and was refused, stopped or failed counts as one that signed.** Only one
  that was skipped does not. That can cost a version number, and never uses one twice. While another
  real run for the version is not over, no second one starts, because GitHub does not list a job
  before the ones it waits for are done.
- **Ready checks twice: when the run starts, and again right before Sign,** by the same steps, in a
  job of its own. The first saves a run that could not end in a release. The second is the one that
  Sign goes by, because the jobs between them can take hours, and may be started again. A job that
  gets no runner fails too: the first real run failed three times in a row because GitHub had no Mac
  with ARM64 to give.
- **A run that failed is started again with GitHub's "Re-run failed jobs",** at any stage but Sign,
  and but for a Publish job that had already made the release public. The jobs that passed are kept,
  and the failed ones and all that follow them run. Before Sign, the second check is among those
  that follow, so it checks again. After Sign, the signatures are kept, and nothing is signed twice.
  GitHub allows it for 30 days after the run was first started, and 50 times.
- **The Sign stage is skipped when the second check did not run in the same start,** and the run
  then fails. That is so when Sign itself was refused, stopped or failed, or got no runner, and the
  failed jobs were started again. By the rule above that version is used up. When all of the jobs
  are started again, the first check refuses it.
- **A Sign that got no runner uses up its version too,** though it signed nothing. The maintainer
  decided to keep it so: telling such a job from one that signed would rest on what GitHub says of a
  job that failed, and a mistake there could sign one version twice. A lost number costs little.
- **Nothing else lands on `main` until the second check of a real run has passed,** because it asks
  again that the commit is the newest one of `main`. If something did, a new run is needed, and it
  may have the same version, since nothing was signed. The second check can also refuse because a
  workflow that is waited for, such as a nightly one, has started again on the commit or has failed.
  Then the failed jobs are started again once that workflow has passed.
- **A real run needs a job for every stage in the table above,** and for each of the three parts of
  Check, which are the runs, the builds and the traced runs, and for each of the two registries. A
  workflow that lacks one can be tried in a dry run, and can't make a release.
- **A real run asks for musl's own `COPYRIGHT` in the notices of the two musl builds,** which the
  design document for the license notices asks for before such a build is published. It also asks
  that each of the two glibc lists has an item whose name starts with `Start files of GCC `, and
  each of the two Windows lists one whose name holds `C runtime`. That document says that those
  lists name these files, and the later stages only compare what `ferr` prints with the list that is
  committed. The maintainer approved the part on GCC's files and the C runtime.
- **While a real run is not over, no change to a file in `.github/workflows` lands on `main`.**
  GitHub's documentation of its API for releases says that a token without the permission to change
  workflows can't make a release of a commit whose workflows differ from those of `main`, and the
  job's token can't have it. The version is signed by then, and could be lost.
- **A file that a job hands on is kept for 35 days,** because GitHub lets an approval wait for 30.
- **Publish refuses a version that has a release, a draft or a tag already.** When it fails before
  anything is public, the maintainer deletes the draft, if there is one, and starts that job again.
  Once the release is public the job can't be started again. The notes of the release are what
  `CHANGELOG.md` says under the version. After it publishes, it checks that the tag is on the commit
  that was built.
- **The extension's package is made in a job of its own.** Code from npm makes it, so that job holds
  nothing else of the release. Sign waits for it, so a package that the check refuses stops a run
  before the version is used up.
- **Verify reads the keys from the packed extension** and asks that they are, to the letter, the
  ones of the extension's source, which it then checks the signatures with. It has a reader of its
  own for a `.zip` file, because it runs on every platform. Each runner checks all eight signatures.
  The Mac has an ARM64 CPU, and one with x86-64 would read the same files with the same checker, so
  there is none. A dry run compares the keys too, and then checks with its own. It stops when the
  extension's manifest has another version than the root `Cargo.toml`, because there is then no
  package of the version.
- **GitHub is asked for the jobs of two kinds of run of the release workflow:** the run that asks,
  and each one whose title is `Release <version>` for the version typed. The jobs of another dry
  run, or of a release of another version, say nothing about whether this version was signed. The
  job's token may ask a limited number of times in an hour, 1,000 by GitHub's documentation, so
  asking about every run there ever was would fail one day. The list of the runs is still asked for
  whole. The tool picks out the runs that it needs by itself, and takes it for a problem when the
  jobs of one are not there.
- **An answer of GitHub's that is missing, not whole or of another form is a problem,** and never
  read as a yes.

**Why:** stages with no secret can be written and reviewed by anyone, an agent included, and tried
in a dry run, which the maintainer starts. The dry run is how a change to the job is tried, because
a published release can't be tried twice.

**What a dry run does not reach:** the Publish and Extension stages, and a part of four others.
Those parts are the Ready checks that only a real run makes, as they run against GitHub itself; the
Sign stage's environment, its approval, its reading of the real key and its being skipped when the
run was started again; the Pack stage's refusal of a package with no public keys; and, in the Verify
stage, the check of the signatures with the two keys the extension ships and the notes of the
release. Each is tested on made-up inputs where it can be, and runs whole for the first time in a
real release. A change to one of them says so.

The logic of the stages that decides pass or fail is a Rust tool, `ferrocup_tool_release`, in the
folder `tools/stable/release` of the `tools/` workspace for stable Rust: the comparison of runs, the
three checks of what a build needs, the packing and the Ready checks. Making a `.tar.gz` and a
`.zip`, and opening the extension's package, needs code for those formats. The maintainer decided
that the tool runs the runner's own `tar`, `zip` and `unzip` as programs for it, and no dependency
is added. The maintainer approved the new crate, and
[the architecture document](../architecture.md#rules-that-hold-everywhere) lists it among the tools.
The alternative, shell in the workflow file, can't be tested by the one command that runs every
default check.

### Only the maintainer starts a release

- The signing key is the one secret of a protected environment, `release-sign`, which only the Sign
  job names. The secret is called `FERROCUP_SIGNING_KEY`, as the variable that the signing tool
  reads.
- The Publish stage names a second environment, `release-publish`, which holds no secret. It is
  there for the approval.
- The two Extension jobs name a third, `release-registries`, which holds no secret either. It is
  there for the approval, and each registry's trusted publishing names it.
- Each environment requires the maintainer's approval and takes only `main`.
- The only account that can approve is the maintainer's. If anyone else starts the workflow as a
  real run, it stops before the key is read, and signs and publishes nothing, so it is no release.
- A rule on the repository that keeps every tag that starts with `v` to the release workflow is
  wanted. GitHub's documentation describes none that is for a workflow, so whether to go without is
  an open question below.
- [AGENTS.md](../../AGENTS.md) forbids an agent to start a release, publish or tag.

So a real release takes the maintainer's hand four times, as the maintainer decided: to start it,
before the key is read, before anything is public, and before the extension goes to the registries.
The maintainer also decided that the approvals before signing and before publishing both stay for
the next few releases. Each is a last look before a step that can't be taken back, and only one real
release has gone through the job so far.

**Why three environments:** a job can reach every secret of the environment it names. Keeping the
key alone in its environment means no publishing job can reach it. A registry gives a credential to
a job in the environment its trusted publishing names, so an environment of their own keeps that to
the two Extension jobs, and neither of them can write to the repository.

How GitHub's environments and their approvals behave is to be confirmed when the repository is set
up, and the Ready stage's check of them is the test.

### The eight builds

- **Each target is built on a runner of its own architecture and system,** with two exceptions. A
  musl build is made on the glibc Linux runner of the same CPU. The x86-64 build for macOS is made
  on the ARM64 macOS runner, because GitHub's x86-64 one can be far slower: in the first dry run its
  build had not ended after 30 minutes, and one on ARM64 took less than one. Apple's linker and SDK
  make both. The maintainer decided this. Nothing is emulated, and that build is still run on an
  x86-64 runner. The build refuses to start when the compiler's host is not the one expected.
- **All eight run the same build command,** with the locked dependencies and the release profile.
  The build refuses to start when `RUSTFLAGS` or `CARGO_ENCODED_RUSTFLAGS` is set, because either
  would replace the flags the repository's Cargo configuration gives. That holds for an empty one
  too. It also refuses the other variables that are known to change a build, such as
  `CARGO_PROFILE_RELEASE_DEBUG`, `RUSTC_WRAPPER` and `MACOSX_DEPLOYMENT_TARGET`. The tool has the
  list, which can't be complete. `LD_RUN_PATH`, of which GNU's linker makes a run path, is on it,
  which the maintainer approved.
- **The glibc builds are made inside a container whose glibc is 2.28,** on each architecture's own
  runner. The image is AlmaLinux 8 itself, with the pinned toolchain installed in it. A Rust build
  also needs a linker, which it starts through a C compiler. The image for AlmaLinux 8.10 holds `ld`
  and no C compiler, so the job installs `gcc` 8.5.0 from AlmaLinux's own repositories, with it and
  each package it brings pinned to an exact version, as the maintainer decided. The image then stays
  AlmaLinux 8 itself. The job fails when a pinned version is no longer offered, and a dry run finds
  that before a release does. The toolchain is installed inside the container by the runner's own
  `rustup`.
- **The Windows builds link the C runtime into `ferr`,** with the `crt-static` target feature, set
  for the two Windows targets in the repository's Cargo configuration. The maintainer decided that
  all of it is linked in. An alternative is to link in `libcmt` and `libvcruntime` and to use the
  Universal C Runtime that Windows 10 and later have. Windows then keeps that part up to date, and
  `ferr` is about 73 KB smaller, some 2%. It loses because a build that needs a C runtime DLL fails
  a release, and because it takes linker flags or a dependency of its own.
- **A release is built once.** The bytes that are run, checked, signed and published are the same
  files. Ferrocup does not promise that building the commit again gives the same bytes.

GitHub's list of the runners it hosts has a standard runner for each of the six pairs of system and
CPU, macOS on x86-64 among them, for public and for private repositories. So no pair is dropped.
Macs with ARM64 are taken from Namespace all the same, for the reason given above. The job names
each label with its version, never `-latest`, so that a new system arrives in a change of its own.
The maintainer decided that a pair with no runner of its own is dropped. No build for it is made,
and none is run under emulation. [The product document](../product.md#releases) says so, and its
list of builds changes in the change that drops the pair.

### A build says its version, and nothing of how it was made

`ferr --version` prints the version alone: no commit, no target and no time. No build script or
macro of Ferrocup's reads the clock, the machine's name or a path on the machine. What ties a build
to its commit is the attestation, which records the job that made it.

The compiler itself leaves paths of the runner in a build's bytes. Each of the eight builds of 0.0.1
holds about 85 paths into Cargo's folder in the home folder of the runner's account, such as
`/Users/runner/.cargo/registry/src/`, followed by a file of a dependency. They are the places that
the message of a panic names. The accounts are those that every runner has, and no path names a
person. Ferrocup's own files are there by their paths in the repository. Whether the paths are taken
out is an open question below.

**Why:** the twelve runs compare `ferr --version` byte for byte, and the one line it prints is the
same from all eight builds.

### The twelve runs

Each run does the same thing with one build: it formats a fixed set of Java files and records what
`ferr` printed.

The fixed set is a small project committed under `tools/`, written for Ferrocup, with a
`ferrocup.toml` of its own for each Java version, each in its own folder. It holds files at more
than one Java version, a file with characters outside ASCII, files with each line ending, a file
with a syntax error, a file that is refused (one with a byte-order mark), a file that a `.gitignore`
file leaves out, and a documentation comment in each of the two forms. Git is told never to convert
the line endings of these files. The set is in `tools/release-run/project`, and a default test holds
it to this list. Each of its folders is named for its Java version, and the settings of one ask for
lines that end with a carriage return and a line feed, so that a run writes such lines too. The set
is not a tool. The maintainer approved it as an addition to what `tools/` holds, and
[the architecture document](../architecture.md#rules-that-hold-everywhere) lists it.

A run records, for each command below, the bytes of standard output, the bytes of standard error and
the exit code:

1. `ferr --version`, `ferr --help` and `ferr licenses`.
2. `ferr config` for two paths of the set, one of them left out.
3. Each Java file of the set alone, formatted from standard input to standard output.
4. The whole set at once, checked without writing.
5. A copy of the whole set, formatted in place. The run then records the bytes of every file of the
   copy.
6. The formatted copy, checked without writing.

The options that ask `ferr fmt` for each of these are the ones the design document for the engine
gives. The run is driven by one small POSIX `sh` script, `tools/release-run/run.sh`, because it must
also run inside a bare Alpine container, which has a shell and nothing of Rust. The script decides
nothing: it runs the commands and keeps what they printed. Every command runs in the one copy of the
set, with paths from there, so nothing it prints depends on where the run was made. An empty folder
`.git` makes the copy a root of its own, so no `.gitignore` file above it is read. A shell script is
an addition to what `tools/` holds too. The maintainer approved it, and the architecture document
lists it.

The twelve runs are the eight builds, each on a runner of its own system and CPU, which is the one
that built it but for macOS on x86-64; the two musl builds again in an Alpine container; and the two
glibc builds again in an AlmaLinux 8 container. Both containers run with the network turned off. A
run is named for its target, with `-alpine` or `-almalinux` after it for one in a container. Its job
checks the hash of the build before it runs it, and hands on what the run kept with one hash over
every file of it and its path.

**Why:** the commands that take one file have one right output, so they can be compared exactly. The
commands that take the whole set show that many files at once, on real threads, still give each file
the same bytes.

### The comparison of the runs

The comparison passes when:

- there are exactly twelve runs, the expected ones;
- for commands 1, 2 and 3, standard output, standard error and the exit code are the same bytes in
  every run, with one exception: what `ferr licenses` writes to standard output is each build's own,
  as the maintainer decided, so it is the same bytes only in the two runs of one Linux build;
- for commands 4, 5 and 6, the exit code is the same in every run, the lines of standard output and
  of standard error are the same in every run once each is sorted, and after command 5 every file of
  the copy has the same bytes in every run;
- for command 6, the output and the exit code are the expected ones, the same in every run. Command
  6 does not exit with 0: the set holds a file with a syntax error and a file that is refused, so
  every check of it ends with the code for a file that was reported. What is expected is that code,
  those two files reported, and no file named as one that would change. That last part is property 4
  of [the architecture document](../architecture.md#how-correctness-is-shown) on the release builds;
- `ferr --version` prints `ferr`, a space and the version typed, and nothing else. This checks the
  version alone. That a build was made from the commit is what the attestation records, and no
  output of `ferr` says it;
- in each run, `ferr licenses` prints the two license files and then exactly the committed list for
  the target of the build that ran, which the design document for the license notices describes;
- after command 5, each file of the copy that `ferr` formats has the bytes that command 3 gave for
  it in the same run, and every other file has the bytes of the committed set: the two that are
  reported, the one that is left out, and each that is no Java file. The maintainer approved this.

When runs differ, the output that most runs gave is taken as the reference and each run that differs
is named, with a short difference.

Two more things are asked, so that builds that all fail in the same way do not pass: every run holds
the files that the script makes for the fixed set and no other, and each command ended with the
right exit code. That is 3 for the commands on the whole set and for each of the two files that are
reported, and 0 for every other.

Nothing more is asked of what the runs print. Twelve runs whose output is wrong in one same way,
with the right exit codes, pass. The maintainer decided to leave it so: the default tests compare
that output, on each of the three systems.

**Why sorted lines:** the order files are reported in is not fixed. Sorting the lines takes the
order away and still shows any byte that differs. The exact form of one file's report is already
compared by command 3.

This needs one thing from the design document for the workspace: a path is printed the same way on
every platform. If Windows printed another separator, the runs could not be the same byte for byte.

### A glibc build that needs too much is refused

The tool runs `readelf --wide --program-headers --dynamic --version-info --dyn-syms` on each glibc
build and reads its output. `readelf` is a tool of the runner's. The maintainer approved its use
here, and the roadmap names it. The build is refused when:

- it asks for a `GLIBC_` symbol version above 2.28, or one that is not a number;
- it needs a library that is not on a short list: glibc's own libraries, the loader of its CPU, and
  the unwinder `libgcc_s`;
- the loader it asks the system to start it with is not the path the tool expects for its CPU;
- its dynamic section has an entry that changes which files are loaded: a run path, which is `RPATH`
  or `RUNPATH`, or one of `AUDIT`, `DEPAUDIT`, `FILTER` and `AUXILIARY`. The needed libraries are
  compared by their names alone, and a run path decides where they are looked for. The maintainer
  approved this;
- the output names no needed library or no glibc version at all, which means it was not the output
  of that command for a glibc build.

A build from the container needs `libgcc_s.so.1`, `libpthread.so.0`, `libdl.so.2` and `libc.so.6`,
and no glibc above 2.28. `libgcc_s` comes with GCC and not with glibc, so a system can have glibc
and not have it: a bare container image is the likely one. The getting started page of the user
guide says so, and names the musl build as the way out.

The design document for the check of a download needs the loader's path: the extension picks the
glibc build only when its own runtime was started by the same loader. A default test holds the path
the extension carries for each CPU equal to the tool's.

**Why:** building in a container with glibc 2.28 is how the builds are kept old enough, and this
check is how it is shown. Running on AlmaLinux 8 shows only that the fixed set's paths through the
code start there. The list of libraries fails closed: a new library is a failure until a person adds
it.

What `readelf` printed for a build of each CPU is kept as an input of the tool's tests. Those builds
were made in the image that the job builds in, the one for x86-64 under emulation. The program was
the one of LLVM, which prints the form of GNU's. GNU's own, which the runner has, is still to be
confirmed by running. An alternative is to read the ELF file in the tool itself. It needs either a
dependency or a hand-written reader of a format the job's own `readelf` already reads, so it loses.

### A macOS build that needs a library outside the list is refused

The tool runs `otool -arch all -L` on each macOS build and reads its output. `otool` is the macOS
runner's own. The build is refused when it needs a library whose whole path is not on a list, and
when the output names no library. The list holds `/usr/lib/libSystem.B.dylib`, which is part of
every macOS and the one library that a build of `ferr` needs on each CPU. What `otool` printed for a
build of each CPU is kept as an input of the tool's tests. Both were read on macOS 27, and the one
for x86-64 was cross-built. The runner's `otool` is still to be confirmed by running.

**Why:** a build that links a library which only the runner has, such as one of Homebrew's, starts
there and passes every other check, and then does not start for a person. The path is compared
whole, because a library of the same name in another folder is another library. The list fails
closed, as the one for glibc does.

### A Windows build that imports a DLL outside the list is refused

The tool runs `llvm-readobj --coff-imports` on each Windows build, from the `llvm-tools` component
that goes with the pinned toolchain, and reads its output. The maintainer approved installing that
component, and the roadmap names it. The build is refused when it imports, directly or by delayed
loading, a DLL that is not on a list of the system DLLs a build is known to need. When the name is
one of the C runtime's, the message says so and names `crt-static`.

**Why:** the runners have the C runtime installed, so running a build there shows nothing. A list of
what is allowed fails closed, where a list of the C runtime's names would pass a DLL nobody thought
of.

The list holds four of the DLLs that Rust's standard library takes functions from: `kernel32.dll`,
`ntdll.dll`, `bcryptprimitives.dll` and `api-ms-win-core-synch-l1-2-0.dll`. The library also takes
the folder of a user from `userenv.dll` and the network from `ws2_32.dll`, and `ferr` uses neither.
The two builds of 0.0.1 import these four and nothing else, and the output for them is an input of
the tool's tests. The names of the C runtime's DLLs are from Microsoft's documentation. Rust 1.88.0
has an `llvm-tools` component, and as installed with Rust 1.100.1 on macOS for ARM64 that component
holds `llvm-readobj`. How it prints a DLL whose loading is delayed, and a function that is imported
by its number, is to be confirmed by running.

### The files of a release

A release is the tag `v<version>` and these files:

| File                                                             | What it is                                              | For                              |
| ---------------------------------------------------------------- | ------------------------------------------------------- | -------------------------------- |
| `ferr-<target>`, or `ferr-<target>.exe` for a Windows target     | The binary alone                                        | A checker, which unpacks nothing |
| `ferr-<target>.sig`                                              | The signature of that binary, in DER                    | A checker                        |
| `ferr-<version>-<target>.tar.gz`, or `.zip` for a Windows target | An archive of the binary with the license files         | A person                         |
| `<name>-<version>.vsix`                                          | The VS Code extension's package, one for every platform | A person, and the registries     |
| `SHA256SUMS`                                                     | The SHA-256 of every other file, one line each          | A person                         |

That is eight binaries, eight signatures, eight archives, one package and one list: 26 files.
`<name>` is the extension's name, which the design document for the VS Code extension settles.

- **An archive has no signature of its own.** The attestation covers it. A signature that only
  Ferrocup's checkers can read adds nothing for a person.
- **The extension's package holds no binary,** so one package serves every platform.

**Why both a bare binary and an archive:** a checker should not need code that unpacks, and a person
should get a file that keeps its permission to run and has the licenses beside it.

### How the files are packed

- An archive holds four files and no folder: `ferr` (or `ferr.exe`), `LICENSE-MIT`, `LICENSE-APACHE`
  and `NOTICES.txt`. `NOTICES.txt` is what the build in the archive printed for `ferr licenses` in
  the compared runs, so each archive holds its own build's notices. Pack refuses a text that does
  not hold the two license files and end with the target's committed list.
- The files are added in that order, each with the commit's time, and `ferr` may be run by everyone
  and written by its owner. The same input always gives the same archive. `tar` writes the `ustar`
  form with no owner's name, through `gzip`, and `zip` leaves out its extra fields.
- The binary in an archive is the same bytes as the bare binary, and the tool checks that before it
  packs.
- The extension's package is made by `@vscode/vsce` from the same commit, with the commit's time on
  every file, so the same input gives the same package on the Linux runner. It is given a folder
  with the files that ship and no other: the bundled code, the manifest, the README, `NOTICES.txt`
  and the two licenses. The source map stays out. `ferrocup_tool_release` then opens it and checks
  that it holds exactly those files, each with the bytes of the repository that it was made from,
  beside the two lists that the packaging tool writes; that its manifest has the version; and that
  its code holds the two public keys, and the ones of the extension's source. The list that the
  registries read has to have the name, the publisher and the version of the manifest, and to mark
  the package neither for one platform nor as a prerelease.

The packaging tool and the tools that publish to the two registries are dependencies of the
extension's package. The maintainer chose each registry's own tool to publish, `@vscode/vsce` and
`ovsx`, each pinned to one version, and `@vscode/vsce` to make the package too. The design document
for the VS Code extension has the versions and the licenses of both.

### The signing tool

The tool is the package `ferrocup_tool_sign`, in the folder `tools/stable/sign`, named as the
architecture document names a tool. It has two commands:

```text
ferrocup_tool_sign keygen <private key file> <public key file>
ferrocup_tool_sign sign <version> <target> <binary> <signature file>
```

- **`sign` reads the private key from the environment variable `FERROCUP_SIGNING_KEY`,** never from
  an argument, which other programs on a machine can see, and never from a file.
- **It signs the bytes** of `ferr <version> <target>`, one line feed, and the binary, with ECDSA on
  P-384 and SHA-384, choosing its number as section 3.2 of RFC 6979 says. The same key and input
  always give the same signature. It writes the signature in DER.
- **It checks each signature against the key's public half before it writes it.** A fault while
  signing can give a key away, so nothing leaves unchecked.
- **It refuses** a version that is not three numbers, a target that is not one of the eight, and an
  empty binary.
- **`keygen` writes a new pair:** the private key as PKCS#8 in PEM, to a file that only its owner
  can read where the system allows that, and the public key as an X.509 `SubjectPublicKeyInfo` in
  PEM. It is the only part that needs random numbers.
- **It never replaces or deletes a file,** and it stops when a file it would write exists.
- **No message holds any part of a key.** A library's own error about a key is never passed on, and
  the type that holds a private key cannot be printed.

```rust
pub const TARGETS: [&str; 8];
pub fn sign(private_key_pem: &str, version: &str, target: &str, binary: &[u8])
    -> Result<Vec<u8>, SignError>;
```

**Why a tool of Ferrocup's own:** the signature must be made by RFC 6979, and the line that is
signed is Ferrocup's. A tool that takes the version and the target as arguments can refuse the
mistakes a general tool would sign. The library that gives it ECDSA on P-384 is the `p384` crate, in
the `tools/` workspace only, approved on the condition that the vectors of RFC 6979 pass with it.

### The keys

- **The maintainer makes both key pairs, with `keygen`, on a machine of their own,** in a folder
  that nothing copies elsewhere. No agent runs `keygen` for a real key or opens a private key's
  file.
- **The first private key becomes the secret of `release-sign`,** put there from its file, so that
  it passes through no clipboard and no shell history. The copy on the machine is then destroyed.
- **The second private key stays offline.** How is the maintainer's choice, and the options are
  under "Open questions".
- **The two public keys are committed** in the VS Code extension, where the design document for the
  check of a download says.
- **Tests never use a real key.** The signing tool's tests use the example key that RFC 6979
  publishes, and a dry run makes its own pair and throws the private half away.

### A key that may have been exposed

A checker that is already installed goes on trusting the two keys it carries until it is updated.
Nothing can tell it otherwise, because its check uses no network and no other service. So an exposed
key is answered by replacing the checkers, and by what the exposed key still cannot do alone.

When the key in use may have been exposed, the maintainer:

1. Removes the secret.
2. Makes the next key the key in use, and makes a new next pair.
3. Publishes a release signed with the new key. Its extension carries the new key in use and the new
   next key, and no longer the exposed one. A checker that is one change of key behind can still
   check this release, because it already carries the key that signed it. The VS Code extension is
   such a checker: it downloads the version a project names, which may be newer than itself. A later
   integration with a build tool may be another.
4. Publishes a security advisory on the repository that names the exposed public key and says which
   versions of the extension still trust it.

What limits the harm before a person updates:

- **A checker asks for a release by its tag, over HTTPS.** The extension downloads the `ferr` of the
  version a project names from the release with that tag, in Ferrocup's own repository. Someone who
  holds the exposed key must also change what that address serves, or write into the person's own
  folders, before a forged build reaches a checker.
- **The extension itself does not rule out a version published after the key was exposed.** It holds
  no list of versions, as the maintainer decided, so it asks for whatever version a project names.
  An installed extension that still trusts the exposed key is protected by the point above and the
  one below, and by nothing of its own, until it is updated.
- **A published release can't be changed.** GitHub's setting for that is on, and GitHub's API says
  of release 0.0.1 that it is immutable. By GitHub's documentation its files can't be changed, its
  tag can't be moved, or deleted while the release is there, and the name of its tag can't be used
  again even once the release is deleted. Its title and its notes can still be edited.

If both keys may have been exposed, or the next key is lost while the key in use is exposed, no
installed checker carries the key that signs the next release. An installed extension then cannot
check a release signed with the new key: a project that names such a version gets no `ferr` until
the extension is updated from its registry, and the advisory says so. The extension goes on checking
the releases that its own keys signed.

**Why not a list of revoked keys that a checker fetches:** the product document decides that the
check needs no network and no other service.

### The attestation

In the Publish stage, before the release is made public, the job asks GitHub for an artifact
attestation of each binary, each archive and the extension's package. The signatures and the list of
checksums get none: each is checked through the files it is about. Only this workflow asks for the
permission to write attestations. No setting of GitHub's is known to hold every other workflow to
that, so a person relies on the check below, which names the release workflow as the signer.

A person checks one with GitHub's command-line tool, naming the repository and the release workflow
as the signer. `gh attestation verify` in version 2.105.0 has `--repo` and `--signer-workflow` for
this. The user guide shows the command, and it can only be tried once a release exists.

### Publishing, and the order it goes in

1. The job makes a draft GitHub release for `v<version>`, on the commit that was built and not on
   whatever `main` holds by then, with every file and the release notes.
2. It writes the attestations.
3. It publishes the release, which makes the tag.
4. The Extension stage is next, with no other stage between. Once the maintainer approves it, the
   extension's package goes to the VS Code Marketplace and to the Open VSX Registry, each in a job
   of its own.

**Why the extension goes last:** the extension downloads the release, so it must never be in a
person's editor before the release it downloads is public.

No stage downloads a published build to try it, as the maintainer decided. Before anything is
public, each binary has been run on its platform and each signature has been checked with the
extension's own checker. What is left is that the extension asks for the files by the names the job
gave them, and a default test holds the two lists of names equal.

If one registry fails, its job is run again with the same package. A version that a registry already
has is an error: `vsce` asks the Marketplace for the versions it has before it sends a package, and
`ovsx` reports what the Open VSX Registry answers. Neither is told to pass over such a version, so
that a job which published nothing never looks like one that did.

If the Publish job makes the release public and fails after that, the Extension jobs never run: that
job can't be started again, and Ready refuses the version. The maintainer then uploads the
extension's package from the GitHub release, whose attestation can be checked first, on each
registry's own site.

### Signing in to the two registries

The maintainer makes the publisher's account on each registry. Each registry has a job of its own,
which publishes to that registry and does nothing else, and which cannot write to the repository.

Both jobs sign in with trusted publishing. GitHub gives the job a signed statement of which
repository, workflow and environment it runs in. The registry checks it against what the maintainer
registered there, and answers with a credential that lasts minutes: 15 at the VS Code Marketplace,
and 5 by default at the Open VSX Registry.

- **What is registered is the same in both:** the owner `ferrocup`, the repository `ferrocup`, the
  release workflow's file and the environment `release-registries`. The Marketplace calls it a
  policy, and it is made for the publisher. The Open VSX Registry calls it a trusted publisher, and
  it is made for the extension. Renaming any of the four means registering again.
- **Each job asks for `id-token: write`,** which lets it ask GitHub for the statement, and for no
  permission to write to the repository.
- **The commands** are `vsce publish --oidc`, which needs `@vscode/vsce` 4.0.0 or later and Node 22
  or later, and `ovsx publish --trusted-publishing`. Each gets the package that Pack made, with
  `--packagePath`, and sends it as it is.
- **Each job installs the npm packages of the lock file,** because both tools come from there. No
  package runs a script of its own while it is installed, and nothing of them runs but the tool and
  the packages it loads. Those, `pnpm` and the actions of the job could ask GitHub for the statement
  too. Pinned versions, the lock file and the approval limit that risk, and do not remove it.
- **The extension's first version is uploaded by hand,** by the maintainer, on each registry's own
  site and before the first release. It is 0.0.0, a placeholder that contains no code and says so.
  The Open VSX Registry registers a trusted publisher only for an extension that has a version there
  already, and only for an owner of the namespace, which a person asks for in a public issue. The
  Marketplace's documentation does not say whether its policy needs the extension to exist, and with
  the placeholder there it does not matter. Both registries document that the number of a deleted
  version is never free again, so the placeholder leaves 0.0.1 to the first release.

**Why:** whoever can publish an extension can reach every user's editor, which installs a new
version by itself. A credential that is never stored cannot be read from a store, and nothing has to
be renewed. The alternative is a stored token for each registry. For the Marketplace that is an
Azure DevOps token, which its documentation advises against, and Azure DevOps retires its global
tokens on January 27, 2027.

Both commands were run against a made-up registry on one machine, with made-up credentials. Each
sent the package byte for byte, and ended with an error when the registry refused the credential or
had the version already. The public Open VSX Registry names an audience for trusted publishing in
what it says of itself, which it would not need if it had left that off.

To be confirmed by the first release, because no dry run reaches these jobs:

- that each registry takes the package from the job;
- that each registry refuses a job outside the environment that is registered, because the Publish
  job asks for `id-token: write` too, for the attestation.

### What macOS and Windows do with a downloaded build

Both systems mark a file that a browser downloads, and may refuse or question a marked program that
its maker has not signed with the system's own scheme. The builds of `ferr` are not signed that way
at first: Ferrocup holds no Apple Developer ID and no Windows code-signing certificate, and does not
notarize.

What Ferrocup does:

- **The ARM64 macOS build carries the ad hoc signature the linker gives it,** which that system
  needs before it runs any program. Rust 1.88.0 on macOS 27 gives one, marked `adhoc` and
  `linker-signed`. A build with the pinned toolchain has the same. The Check stage reads what
  `codesign --display --verbose=4` prints of the ARM64 build, and refuses one that is not marked
  with both.
- **The user guide tells a person how to get a build that is not marked,** by downloading it from a
  terminal, and how to clear the mark from one that is.
- **The extension's own download is tried in a real editor** on Windows, because whether a file it
  writes is marked decides whether a person has anything to do. On macOS a file that an extension
  wrote was not marked, in the run that the design document for the VS Code extension records.

What each system does with a marked `ferr`, started from a terminal and from an editor, is to be
confirmed by trying a real release on each, and the guide is written from what is seen.

**Why:** each scheme needs a paid account in the maintainer's own name, more secrets in the release
job and, for macOS, a service that the job must reach. Ferrocup's own signature and the attestation
already let a person tell a real build. If either system's signing is added later, it changes the
bytes of the binary, so it must happen before Ferrocup's signature is made.

### How it is shown that `ferr` never uses the network

Three checks, each of a different kind:

1. **The code.** A lint forbids `std::net`, and `std::process::Command`, which could start a program
   that uses it, in every crate that ships, and the check of dependencies forbids a list of crates
   that open connections. Both are default checks.
2. **The builds.** The job reads what each build imports, with `readelf --dyn-syms` for a glibc
   build, `nm -u` for a macOS build and `llvm-readobj --coff-imports` for a Windows build. It fails
   when the output lists no import at all, since each of these builds has some, and when the build
   imports a function that opens a connection, looks up a name or runs a command on another machine,
   such as `socket`, `connect` or `getaddrinfo`. The tool has the list. It also fails for a function
   that a Windows build imports by its number alone, which does not say what it is. On macOS with
   Rust 1.88.0, a program that never uses `std::net` imports none of these and one that does imports
   all three. The macOS, glibc and Windows builds of `ferr` import none of them. A musl build
   imports nothing, so this check does not cover it.
3. **The runs.** On Linux, each of the four native runs is made under a tracer of system calls, and
   the job fails if `ferr` makes any network call. The four runs in containers are made with the
   network off and must still give the same results.

**Why three:** the first is cheap and catches the mistake when it is made. The second covers code
that the fixed set never reaches. The third covers what only happens when `ferr` runs. The tracer is
`strace`, as the maintainer decided. The job uses the runner's own copy if the runner has one. If it
has none, the job installs `strace` from Ubuntu's archive, pinned to an exact version, 6.8-0ubuntu2.
GitHub's list of what a runner has does not name it. Ferrocup only runs `strace` and links nothing
from it.

`strace` is asked for the calls that use the network, `io_uring_setup`, through which a program can
use it without such a call, and the calls that start a program or end one. The check refuses every
call but the last kind. It also refuses a trace that does not show `ferr` started as often as the
run says, or that does not show the end of every process, because a trace that was cut short or
never made has no network call in it either. One line without a call is accepted: the one that
`strace` writes when a thread is ended before the call it was about to make, as long as the end of
the thread is the next thing the trace says of it. In 400 traces of one command of the glibc build,
`strace` wrote 20 such lines. The programs that the script of a run starts beside `ferr` are held to
the same.

Both ARM64 Linux builds were run this way in Docker's `ubuntu:24.04` image, on ARM64, with `strace`
6.8-0ubuntu2. Neither made a network call. The test data of the check is the trace of the glibc
build and, as one that has to be refused, that of `getent hosts localhost`. A dry run has to confirm
the x86-64 builds, that this version of `strace` can be installed on both kinds of runner, and that
a runner lets it trace what it starts.

### Reports of security problems

The repository has a `SECURITY.md` at its root. It says that a report is made privately, through
GitHub's private vulnerability reporting, and not in a public issue; what a report should hold; that
the maintainer aims to acknowledge it within seven days; and that only the newest release gets
fixes. It covers `ferr`, the VS Code extension, the release job and the signing key.

## How it is checked

A change to the release job, the signing tool, the tools the job's stages run or the keys a checker
carries is high-risk: a mistake reaches every user at once and cannot be taken back. It gets the
second review that [AGENTS.md](../../AGENTS.md) describes.

The twelve runs carry property 6 of
[the architecture document](../architecture.md#how-correctness-is-shown) for release builds on every
platform, and command 6 of a run carries property 4 there: it names no file that would change.

| Check                                                                                                                       | Against                                                                                                                                    | Kind                                                                                                                                |
| --------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------- |
| The signing tool signs RFC 6979's messages as the RFC does                                                                  | The P-384 and SHA-384 vectors of RFC 6979, appendix A.2.6                                                                                  | Default test                                                                                                                        |
| The same key and input give the same signature; each refusal refuses; no message holds a key                                | The tool's own tests                                                                                                                       | Default test                                                                                                                        |
| Every signature the tool makes is accepted by the extension's checker, and a changed version, target or byte is not         | The extension's checker, run in Node                                                                                                       | Default test                                                                                                                        |
| The tool's list of targets is the extension's and the job's                                                                 | Each other                                                                                                                                 | Default test                                                                                                                        |
| The manifest's version is the root `Cargo.toml`'s                                                                           | Each other                                                                                                                                 | Default test                                                                                                                        |
| The fixed set holds a file of each kind, and its `ferrocup.toml` files have the version of the root `Cargo.toml`            | The list above, and each other                                                                                                             | Default test                                                                                                                        |
| The script of a run keeps what each command of the built `ferr` says, and the copy that the commands leave                  | The commands above, and the formatted files of commands 3 and 5 against each other                                                         | Default test                                                                                                                        |
| The comparison finds a missing run, an extra run and a run that differs in one byte                                         | Made-up runs in a temporary folder                                                                                                         | Default test                                                                                                                        |
| The three checks of what a build needs refuse a newer glibc, an unknown library and a C runtime DLL                         | Output kept from real builds, and changed copies of it. For a Windows build, also a text written by hand                                   | Default test                                                                                                                        |
| The same input gives the same archive, and the package check refuses a missing or extra file                                | Made-up files                                                                                                                              | Default test. The archives are made and compared on Linux alone, where the Pack stage runs, because macOS's `tar` lacks the options |
| The whole job up to Verify                                                                                                  | A dry run on GitHub, started by the maintainer                                                                                             | Asked for                                                                                                                           |
| The file names the extension asks for are the names the release job gives its files                                         | Each other                                                                                                                                 | Default test                                                                                                                        |
| Each Ready check refuses what it should, the checks that only a real run makes included and the one for advisories left out | Made-up inputs: a manifest, a change log, a list of tags, an earlier run that signed the version, and answers written as GitHub gives them | Default test                                                                                                                        |
| An advisory against what ships stops the recipe                                                                             | The databases of RustSec and npm                                                                                                           | By hand, once so that it passes and once so that it must fail, when the recipe changes                                              |
| The loader the extension expects for each CPU is the one the tool expects of a glibc build                                  | Each other                                                                                                                                 | Default test                                                                                                                        |
| No crate that ships uses `std::net`, and no dependency is on the list of crates that open connections                       | The lint, and the check of dependencies                                                                                                    | Default check                                                                                                                       |
| The check of imports refuses a build that imports a function that opens a connection or looks up a name                     | Output kept from real builds, and changed copies of it. For a Windows build, also a text written by hand                                   | Default test                                                                                                                        |
| The check of a traced run refuses a run that made a network call                                                            | Output kept from real traced runs, and changed copies of it                                                                                | Default test                                                                                                                        |
| The check of the ARM64 macOS build refuses a build with no ad hoc signature                                                 | Output kept from a real build, and a changed copy of it                                                                                    | Default test                                                                                                                        |

No test of any stage uses the real key, and none publishes.

Still to be confirmed by running, each named where it is used above: GitHub's environments; `strace`
on GitHub's runners; the output of `readelf` and of `llvm-readobj`; what each registry's trusted
publishing accepts; and what macOS and Windows do with a marked build.

Rust 1.88.0, which most of what was run for this document used, is older than the toolchain the
workspace pins. Each thing seen with it is seen again with the pinned toolchain in the change that
relies on it.

## What was consulted

- [The product document](../product.md), [the architecture document](../architecture.md),
  [the roadmap](../roadmap.md), [AGENTS.md](../../AGENTS.md) and
  [the provenance rules](../agents/provenance.md).
- RFC 6979: section 3.2 for how the number of a signature is chosen, and appendix A.2.6 for the test
  vectors on P-384.
- RFC 5280, section 4.1.2.7, and RFC 5480, section 2, for the form of the public key. RFC 5958 for
  the form of the private key. RFC 3279, section 2.2.3, for the form of the signature.
- Semantic Versioning 2.0.0, for the form of a version.
- Node 26.12.1, run: it accepts a DER signature on P-384 with SHA-384 against a public key in PEM,
  and refuses it for another version in the signed line. Over 200 signatures the DER was 101 to 104
  bytes long. Node's own signing gave different bytes each time, so it is not a way to sign by
  RFC 6979.
- Rust 1.88.0 on macOS 27.2.1 for ARM64, run: the linker's ad hoc signature, read with `codesign`,
  and what a program imports with and without `std::net`, read with `nm`.
- The documents that come with Rust 1.88.0: the Cargo book's page on configuration, for the four
  sources of compiler flags and which one wins, and the Rust Reference's page on linkage, for the
  `crt-static` target feature.
- GitHub's documentation of the runners it hosts. Its two tables, for public and for private
  repositories, list the same labels: for Linux, `ubuntu-24.04` and others on x86-64 and
  `ubuntu-24.04-arm` and others on ARM64; for macOS, `macos-15-intel` and `macos-26-intel` on x86-64
  and `macos-15` and `macos-26` on ARM64; for Windows, `windows-2025` and others on x86-64 and
  `windows-11-arm` on ARM64. The page marks none of them as a preview or as deprecated.
- GitHub's documentation of rulesets, of immutable releases and of `GITHUB_TOKEN`, and what its API
  says of release 0.0.1 and of the repository's rulesets.
- The eight builds of 0.0.1, downloaded from the release and searched for paths.
- Namespace's documentation of its Macs, its runner labels, what its GitHub app may do, and its
  prices. It does not say what is installed on them, nor whether a program can open a window.
- The image of AlmaLinux 8.10 for both CPUs, run: its glibc is 2.28, it holds `ld` from binutils
  2.30, and neither a C compiler nor glibc's start files. `dnf` said what `gcc` brings on each CPU.
  On ARM64, `ferr` was built there with the pinned toolchain, and ran in the image as it is.
- The documentation of `gh release create` and of version 4.2.2 of GitHub's action `attest`, which
  takes a list of checksums and makes a statement of provenance when it is given no other. It says
  that attestations in a private repository need a plan of GitHub Enterprise Cloud.
- `gh` 2.105.0, for the options its help lists for `gh attestation verify`, and rustup 1.29.3, for
  the components it lists for Rust 1.88.0.
- The folder of the `llvm-tools` component as installed with Rust 1.100.1 on macOS for ARM64,
  listed: it holds `llvm-readobj`. The program was run on the glibc builds, in the form of GNU's
  `readelf`, and with `--coff-imports` on the two builds of 0.0.1 for Windows.
- `otool`, `nm` and `codesign` of macOS 27.2, run on builds of `ferr` with the pinned toolchain.
- What Rust 1.100.1's standard library for Windows on x86-64 imports, read with `llvm-nm`, and
  Microsoft's documentation of the C runtime's libraries, of what is redistributed with Visual C++
  and of `WaitOnAddress`, for the names of DLLs.
- The crates.io metadata and the documentation of `p384` 0.14.0 and of what it depends on, and for
  comparison the metadata and the signature pages of `ring` 0.17.14 and `aws-lc-rs` 1.20.0, which
  list signing with P-384 and SHA-384 and do not say whether it is by RFC 6979. No source was read
  and nothing was built.
- The VS Code documentation's page on publishing an extension, for Trusted Publishing, what its
  policy holds, the retirement of global tokens and the reuse of a version number. The wiki of the
  Open VSX Registry's project, for its trusted publishing, who owns a namespace and the reuse of a
  version number. What the public registry answers for its version.
- The code of `@vscode/vsce` 4.1.1, under the MIT license, and of `ovsx` 1.5.0, under the Eclipse
  Public License 2.0, read for what each does when it publishes. Nothing of either was copied.
- The VS Code Marketplace, which took version 0.0.0 of the extension as an upload by hand. Nothing
  was published there with Trusted Publishing.

## Open questions

| Question                                                                               | Decided in                                                                   | Recommendation                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| -------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| How is the next key's private half kept offline?                                       | Milestone 6, First release                                                   | None: this is the maintainer's to choose. The options are below                                                                                                                                                                                                                                                                                                                                                                                            |
| Is the rule that keeps every tag that starts with `v` to the release workflow dropped? | The maintainer, before the next release                                      | Yes. A ruleset of GitHub's can restrict who creates, moves and deletes such tags, and lets roles, teams and GitHub Apps past it, but no workflow by name. An app of Ferrocup's own would need a stored key, which the Publish job is not to hold. An immutable release, the signature and the attestation already show which release is real. A ruleset that only stops such tags from being moved or deleted could be added, and needs nobody let past it |
| Are the paths of the runner taken out of a build's bytes?                              | The maintainer, before the next release                                      | No. They name accounts that every runner has, and they help to read the report of a panic. Taking them out needs one more setting of the compiler for each system, and no promise depends on it                                                                                                                                                                                                                                                            |
| What does 1.0.0 promise, above all for the formatter's output?                         | No milestone decides it yet. The roadmap lists it under "Later, not ordered" | None yet. The maintainer leaves it open until such a release is near: nothing built before then depends on it                                                                                                                                                                                                                                                                                                                                              |

### Options for keeping the next key offline

The private half has to be readable again one day, because it becomes the release job's secret when
the key changes. So a device that never gives up its key cannot be the only copy.

| Option                                                                       | Costs                                                                                                                            |
| ---------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| An encrypted file on removable storage that is kept unplugged, in two places | The storage can fail unseen, so it has to be read back now and then. The passphrase has to be kept somewhere else                |
| The key printed on paper, kept locked away                                   | It must be typed or scanned back in without a mistake. Anyone who sees the paper has the key                                     |
| An offline password store, never synced                                      | Easy to use. It is offline only as long as the machine and its backups are; one sync to a service ends that                      |
| A hardware key that holds a copy, with one of the above as the backup        | Cost of the device. The device alone cannot feed the release job, so it adds safety for daily handling and not a second way back |

Losing the next key costs little while the key in use is safe: a new pair is made, and its public
half goes out in the next release. Losing it while the key in use is exposed is the case above where
no installed checker carries the key that signs the next release.

### Options for the library

The maintainer chose the first kind. The table is kept as the record of what was weighed.

| Option                                                                      | Costs and what is known                                                                                                                                                                                                                                                                 |
| --------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A crate in pure Rust that gives ECDSA on P-384, such as RustCrypto's `p384` | A new dependency and what it brings with it, in the `tools/` workspace only. `p384` is offered under the Apache License 2.0 or the MIT license, brings `subtle` under the BSD 3-Clause license, and has had no independent audit. That it signs by RFC 6979 is what the vectors confirm |
| A crate that binds a C library, such as one over OpenSSL                    | A C library on the runner, whose version then decides whether signing by RFC 6979 is possible at all. To be confirmed for each candidate                                                                                                                                                |
| ECDSA on P-384 written for Ferrocup                                         | No dependency. Cryptography written by hand, with no outside review, in the one program that holds the key. It should lose unless no library fits                                                                                                                                       |

The vectors of RFC 6979 are the test that it signs as the product document requires, and the check
of dependencies and their licenses has to cover the `tools/` workspace.

### Options for the image

The maintainer chose the first. The table is kept as the record of what was weighed.

| Option                                                        | Costs                                                                                                             |
| ------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| AlmaLinux 8 itself, with the pinned toolchain installed in it | One image for building and for the run. The run then shows less on its own, and the check of symbols carries more |
| An image made for building against glibc 2.28                 | A second image to pin and to trust. Its glibc and what else it holds are to be confirmed                          |
| A linker that targets a chosen glibc from a newer system      | A new tool, and a build that is no longer made where it runs                                                      |
