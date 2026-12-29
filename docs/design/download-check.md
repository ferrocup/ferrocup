# Design: the check of a download

This document covers how the VS Code extension gets a build of `ferr` when a person has not named
one: the download, the check of its signature, where the copy is kept, and the check before each
start. It is part of the extension, not of any crate. Milestone 6, "First release", of
[the roadmap](../roadmap.md#6-first-release) builds it. Where it disagrees with
[the product document](../product.md) or [the architecture document](../architecture.md), they are
right and this one changes.

## What it is for

The extension runs a program on a person's machine. When the person named none by its path, the
extension fetches a build itself, so it has to be able to tell a real release of Ferrocup from
anything else, without a network service and without trusting the place the file came from.

The design document for the VS Code extension covers everything else the extension does: its
settings, how it starts `ferr lsp`, and what it shows. The design document for a release covers how
a build is signed and what a release's files are called.

## Already decided

| What                                 | Decision                                                                                                                                                                                                                                                                                                                                                                         | Recorded in                                                        |
| ------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| The need                             | Anything that downloads a build for a user must be able to tell a real release from anything else. The check needs no network and no other service                                                                                                                                                                                                                               | [The product document](../product.md#how-a-download-is-checked)    |
| The signature                        | A detached ECDSA signature on P-384 with SHA-384, in DER                                                                                                                                                                                                                                                                                                                         | [The product document](../product.md#how-a-download-is-checked)    |
| What is signed                       | The ASCII line `ferr <version> <target>`, then a line feed, then the bytes of the binary. A checker builds the line from what it asked for                                                                                                                                                                                                                                       | [The product document](../product.md#how-a-download-is-checked)    |
| The targets                          | Named as Rust names them; the product document lists the eight                                                                                                                                                                                                                                                                                                                   | [The product document](../product.md#how-a-download-is-checked)    |
| The cryptography                     | A checker uses its platform's own, with no library added for it                                                                                                                                                                                                                                                                                                                  | [The product document](../product.md#how-a-download-is-checked)    |
| The keys                             | A checker carries two public keys: the one in use and the next one                                                                                                                                                                                                                                                                                                               | [The product document](../product.md#how-a-download-is-checked)    |
| A download that fails                | It is deleted and never run                                                                                                                                                                                                                                                                                                                                                      | [The product document](../product.md#how-a-download-is-checked)    |
| An installed copy                    | It keeps its signature beside it and is checked again before it is started. A copy that fails is moved aside, not deleted                                                                                                                                                                                                                                                        | [The product document](../product.md#how-a-download-is-checked)    |
| A binary named by its path           | It is not downloaded, and its signature is not checked. The extension's setting for the path of `ferr` is for special cases. When it is set, nothing is downloaded and no signature is checked                                                                                                                                                                                   | [The product document](../product.md#how-a-download-is-checked)    |
| Which `ferr` an extension works with | An extension and `ferr` agree on a protocol version, which the language server reports when it starts. The extension holds no list of versions of `ferr`, and does not ask a binary for its version before it starts it                                                                                                                                                          | [The product document](../product.md#how-a-download-is-checked)    |
| A lowest version                     | The extension holds no lowest version of `ferr` that it will download and run. It runs the version the project names                                                                                                                                                                                                                                                             | Decided by the maintainer; recorded here                           |
| Where a build comes from             | The builds of `ferr` are published to GitHub releases                                                                                                                                                                                                                                                                                                                            | [The product document](../product.md#where-a-release-is-published) |
| The Linux builds                     | Two for each CPU: one for glibc 2.28 and later, which most systems use, and one for musl, which runs on any Linux                                                                                                                                                                                                                                                                | [The product document](../product.md#releases)                     |
| Asking                               | The extension asks before a download, by default. A setting lets a person have it download without asking, or never                                                                                                                                                                                                                                                              | Decided by the maintainer; recorded here                           |
| A workspace that is not trusted      | The extension does the same as in a trusted one: it offers, downloads, checks and starts. Nothing in a workspace chooses what is downloaded or what runs, but for the version, which the project's `ferrocup.toml` names. That can be any release whose download checks                                                                                                          | Decided by the maintainer; recorded here                           |
| The limits                           | 256 MiB for the binary, 256 bytes for the signature, 30 seconds with no data and 10 minutes for both files, until the size of a real build is known. They are then set from it                                                                                                                                                                                                   | Decided by the maintainer; recorded here                           |
| Older copies                         | An installed copy of an older version is not removed, at first: a window that still runs an older extension may be using it                                                                                                                                                                                                                                                      | Decided by the maintainer; recorded here                           |
| Where copies are kept                | In a cache directory on the person's machine that every client tool of Ferrocup shares, and not in a folder of the extension's own. It is `$XDG_CACHE_HOME/ferrocup` on Linux, or `~/.cache/ferrocup` when that variable is not set; `~/Library/Caches/ferrocup` on macOS; and `%LOCALAPPDATA%\ferrocup` on Windows. No setting or variable of Ferrocup's own moves it, at first | Decided by the maintainer; recorded here                           |

## Decisions

### The extension downloads the `ferr` that the project names

A project names the version of Ferrocup it uses in its `ferrocup.toml`. The maintainer decided that
the extension runs the version the project names, and downloads it when no installed copy of it is
there. This is the usual way the extension gets `ferr`: the setting for the path is for special
cases, and when it is set nothing is downloaded at all. The extension never looks at the search
path.

The extension holds no list of the versions it may run, as the maintainer decided. Whether it works
with a build is settled after the build starts, by the protocol version its server reports, as the
design document for the VS Code extension describes.

**What bounds it:** a repository chooses a version and nothing else. The version must have the form
of three numbers before it is used. The address is built from it and from Ferrocup's own repository,
so a repository cannot name another place. What comes back runs only when its signature checks for
that version and target, so opening a project can bring onto a machine only a build that Ferrocup's
release job signed.

**What it does not bound:** a repository can name any release, an old one included, and a release
that is newer than the extension. So an installed extension may ask for a file that was published
after it was. The design document for a release says what that means when a key is exposed. The
extension holds no lowest version that it will run, as the maintainer decided: which version a
project runs is the project's choice.

### It asks before the first download

A download starts only when the extension needs `ferr`, the setting for the path is not set, and no
installed copy of the version the project names checks. What happens then follows one setting,
`ferrocup.download`, with three values. The maintainer approved the names as placeholders, as those
of the extension's other settings:

| Value    | What the extension does                                                              |
| -------- | ------------------------------------------------------------------------------------ |
| `ask`    | Offers the download, naming the version, and waits. This is the default              |
| `always` | Downloads without asking                                                             |
| `never`  | Downloads nothing, and says that the setting for the path of `ferr` is the other way |

The offer has three answers: download, always download, and not now. "Always download" sets the
setting to `always`. "Not now" holds for the session. A download that fails is not tried again by
itself: the next need offers it again, whatever the setting. A person makes the next need with
Restart Server, which the message of the failure has as a button.

The rest of what the offer does:

- **An offer that is closed is one answered with "Not now".** No answer is no permission.
- **An answer is for one version.** The offer for another version is still made.
- **A build that was downloaded before in the session is offered, also with `always`.** So a copy
  that fails its check right after it was installed is not downloaded over and over.
- **A value that is none of the three counts as `ask`.**
- **A change of the setting counts at once.** An offer that waits is then answered by it, and each
  version that failed is tried again. A change to `always` also takes back an earlier "Not now". A
  download that runs already goes on.
- **After an answer everything is asked again:** the settings, and whether open files still wait for
  that build. So nothing is downloaded that the settings forbid by then, or that no file needs.
- **A version that no open file needs is neither offered nor downloaded,** whatever the setting. It
  is when the next file that needs it is opened. The maintainer approved this. A command that a
  person runs counts as such a file until it ends.
- **An offer that waits is shown again when its version is needed again,** such as by Restart
  Server, because VS Code hides a notification after a while. VS Code closes the older of two equal
  notifications, and that is not taken for an answer.
- **When a version is needed again whose offer was turned down,** a message says that it is not
  installed, and that the offer comes again once the window is reloaded.

**A known limit:** when another window installs the build in the moment before this one offers it,
the offer is still made. A download that a person then accepts is one too many, and is thrown away.

Only a person's own value of this setting, and of the setting for the path, is read. A value that a
workspace's files give is ignored. This document needs that from the design document for the VS Code
extension, which owns how settings are read.

**Why ask:** `ferr` never uses the network, and a person who installs the extension may expect the
same of it. On a machine that can't reach GitHub, the offer is also where a person learns of the
setting for the path.

An alternative is to put a build inside the extension's package, so that nothing is downloaded. The
product document describes the extension as something that downloads a build, so that is not open
here.

### Which build is downloaded

The target is worked out once in a session, from the system and the CPU that the extension's own
runtime reports. A machine with no target of the eight gets a message that names the setting for the
path, and nothing is downloaded.

On Linux the extension has to pick the glibc build or the musl build:

- It picks the glibc build only when the runtime reports that it is running on glibc 2.28 or later,
  and that it was started by the same system loader that Ferrocup's glibc build names.
- In every other case, one it cannot read included, it picks the musl build.
- If the glibc build then does not start, the extension uses the musl build for the rest of the
  session, and offers to download it if it is not installed. It finds out from the first start of
  the server: a build that the system cannot load ends at once, before the opening exchange. Once a
  glibc build of any version opened a session, also after another one did not start, the system can
  load them, and a later one that ends at once has another reason. No binary is run to ask for its
  version before the server starts, as the maintainer decided.
- A command of the extension can run a build before any server did. When a glibc build then ends
  with 1 or 127, which is also how one ends that the system can't load, and none is known to have
  run in the session, the extension runs `ferr --version` once, after the check that comes before
  each start. It looks only at the exit code of that, and uses the musl build when it is 1 or 127
  again. The maintainer approved this.

**Why both conditions:** an editor's runtime can run on a glibc of its own that is not the system's.
The version it reports is the one `ferr` would get only when both were started by the same loader.

**Why fall back:** the musl build runs on any Linux, so a wrong first guess costs one more download
and never leaves a person without `ferr`.

Node has a diagnostic report with a header and a list of the shared objects it loaded. Node 26 was
run in containers for both CPUs. On Debian the header names the version of glibc, and the list has
the loader by the path that a program names: `/lib64/ld-linux-x86-64.so.2` for x86-64 and
`/lib/ld-linux-aarch64.so.1` for ARM64. On Alpine there is no such version, and the loader is
musl's. That the report holds the same inside a real editor on Linux is confirmed by the tests
there. That the glibc build names that path is confirmed by the release job, which reads the loader
of each glibc build and refuses one that is not the path the extension carries, as the design
document for a release says.

### Where a download comes from

The extension asks for two files of the GitHub release tagged `v<version>` in Ferrocup's repository:
`ferr-<target>` (`ferr-<target>.exe` for a Windows target) and `ferr-<target>.sig`. The design
document for a release owns those names.

- **Only HTTPS is used,** for the first address and for each redirect. A redirect to anything else
  ends the download.
- **At most 5 redirects are followed.** The address a redirect leads to is not otherwise limited:
  the signature decides what runs, not the address.
- **Only an answer of 200 is a file.** A redirect's or an error's body is never read.
- **Each file has a size limit:** 256 MiB for the binary and 256 bytes for the signature. A longer
  answer ends the download. A DER signature on P-384 is at most 104 bytes.
- **Each request has a time limit:** 30 seconds with no data, and 10 minutes for both files
  together.
- **The request carries no credential** and nothing about the person or the project.
- **One download of a version runs at a time.** A second need waits for the first.

The limits are not final. They are set when the size of a real build is known, and are an open
question below.

That GitHub serves a release's file at the address the release job expects, and answers with a
redirect, is confirmed by hand with the first release. No stage of the release job downloads a build
as the extension would, as the design document for a release records. A request made with the
runtime's own modules follows the editor's proxy settings: in a run for the design document for the
VS Code extension, requests made with the `http` and `https` modules and with `fetch` all went to
the proxy that the setting named.

### The check

```ts
function checks(
  version: string,
  target: Target,
  binary: Uint8Array,
  signature: Uint8Array,
  keys: readonly string[],
): boolean;
```

- **The message** is the bytes of `ferr <version> <target>`, one line feed, and the binary. The line
  is built byte by byte from ASCII, never through a platform's default encoding or line separator.
- **The version and the target are the ones the extension asked for,** never ones read from the
  download. The version must be three numbers before it is used in an address, a folder or the
  message.
- **The check is the runtime's own `crypto` module,** asked for SHA-384 and a signature in DER. No
  package is added for it.
- **A key is used only if it is an elliptic curve key on P-384.** The check passes when the
  signature is good under either key.
- **It never throws.** A key that can't be read, and a signature that isn't DER, give `false`.

Node 26.12.1 does all of this: it accepts a good signature, refuses the same signature for another
version in the line, gives `false` for bytes that are not DER, and reports the curve of a key so
that one on another curve can be skipped. VS Code has a runtime of its own. The test in a real VS
Code shows that a good signature passes there and that one for another version does not. The other
cases are run in Node alone.

A signature has a second form that also checks. It does no harm, because a signature is never used
to name or to compare anything.

### The two public keys

The keys are two constants in one module of the extension, each an X.509 `SubjectPublicKeyInfo` in
PEM: the key in use and the next one. The maintainer supplies them, and a change to that module is
high-risk.

- **An extension with no keys downloads nothing,** runs no installed copy, and says why. The package
  that ships has both keys, so only a build for a test has none.
- **Tests never use them.** The check takes its keys as an argument, and a test makes its own pair.
- **The package that ships can't be told to use other keys or another address.** The tests inside a
  real editor use a separate build of the extension, in which the module of keys, the module that
  holds the address and the module that holds the place of the cache directory are replaced when it
  is bundled. So a test installs into a temporary folder and never touches a copy of the developer's
  own. Nothing is read from the environment or from a setting at run time, and the release job's
  check of the package looks for the two keys in it.

### Where a copy is kept

Installed copies live in one cache directory on the person's machine, which every client tool of
Ferrocup shares. The maintainer decided this. The extension is the first such tool:

```text
<the cache directory>/ferr/<version>/<target>/ferr        (ferr.exe for a Windows target)
<the cache directory>/ferr/<version>/<target>/ferr.sig
```

**Why a folder for each target:** the glibc and musl builds of one version can sit side by side, and
so can the builds of a machine and of a container that share a home folder. Each copy is checked
against the target its own folder names.

**Why a shared directory:** a second tool that needs `ferr`, such as an integration with a build
tool or a plugin for another editor, finds the copy that is already there and downloads nothing.
Every tool checks a copy before each start, as this document says, so a tool never trusts a copy
because another tool put it there. The cost is that the directory's place and its layout are a
public contract from the first release.

The directory is where each system keeps a person's caches:

| System  | The cache directory                                                              |
| ------- | -------------------------------------------------------------------------------- |
| Linux   | `$XDG_CACHE_HOME/ferrocup`, or `~/.cache/ferrocup` when that variable is not set |
| macOS   | `~/Library/Caches/ferrocup`                                                      |
| Windows | `%LOCALAPPDATA%\ferrocup`                                                        |

No setting or variable of Ferrocup's own moves it, at first. Each path is in the folder that the
system's own documentation gives for caches. On macOS that page also says that the system may empty
the folder to free space, and a copy that is gone is offered again.

There is one addition for Linux: a value of `XDG_CACHE_HOME` that is empty, or is not an absolute
path, is treated as not set, and `~/.cache/ferrocup` is used. The XDG Base Directory Specification
asks for both. A relative value would also make the directory depend on the folder the editor was
started in.

When the system gives no absolute path at all, such as Windows without `LOCALAPPDATA`, there is no
cache directory. Nothing is then downloaded, and the message names the setting for the path. A guess
at the folder would be a second public place.

Nothing installed is deleted by the extension, an older version included. The user guide says where
the directory is.

### How a download becomes an installed copy

1. Both files are read into memory, within their limits.
2. The check runs on those bytes. If it fails, the download is deleted: its bytes are dropped before
   anything is written, and the person is told that it was not a release of Ferrocup.
3. The two files are written into a new folder that the extension makes in the system's own folder
   for temporary files, and the binary is given permission to run. The folder has a name nobody can
   guess, is made only if nothing has that name, and only its owner can enter it. On Linux every
   person on a machine may share that folder. Node's `mkdtemp` makes one like this: on macOS it gave
   a folder that only its owner can use.
4. The version's folder is made in the cache if it is not there, with every folder above it that is
   missing, each for its owner alone, and the temporary folder is moved into it as `<target>`, by a
   rename. If the target's folder already exists, another window put it there first: the temporary
   folder is deleted and the existing copy is used, after its own check.

**Temporary files.** The maintainer decided how they are cleaned up. A temporary folder is gone once
its files are in the cache: the rename takes it away, and the extension deletes it when a copy was
there first. The extension has no rule that looks for older temporary folders and deletes them. One
that is left, by a step that failed or by an editor that was closed in the middle, is in the
system's folder for temporary files, and cleaning that folder is the system's work.

**When the two folders are on different file systems,** the system refuses the rename. That is
common on Linux, where the folder for temporary files is often kept in memory. The maintainer
approved what is done then. The extension copies the temporary folder into the version's folder
under a name that starts with a full stop and ends in random characters, so that two windows never
share one and a copy left behind blocks nothing. It renames that copy to `<target>`, and deletes the
temporary folder. If another window put `<target>` there in the meantime, the copy is deleted as
well as the temporary folder, and the existing one is used, after its own check. A copy that is cut
off in the middle leaves such a folder in the cache. Nothing removes it, and it is never taken for a
target, because a target never starts with a full stop.

**Why a rename:** another window never sees half a binary, because the last step is always a rename
inside one file system, which is one step for it. On Windows a scanner may hold a new file for a
moment, so the rename is tried again for a few seconds before it counts as failed. Windows may
report that and a target that exists with the same error, so before each try the extension looks
whether `<target>` is there.

### The check before each start

Every time the extension is about to start `ferr` from an installed copy, it reads the binary and
`ferr.sig` from the target's folder and runs the check again, for the version it is about to start
and that folder's target. Only then does it start the binary.

| What it finds                                              | What it does                                                            |
| ---------------------------------------------------------- | ----------------------------------------------------------------------- |
| The check passes                                           | Starts the binary                                                       |
| The target's folder is not there                           | Nothing is installed: the download is offered                           |
| The check fails, or the binary or the signature is missing | Moves the folder aside, tells the person, and offers the download again |
| A file is there and can't be read                          | Starts nothing and moves nothing, and tells the person why              |

- **Moved aside** means the target's folder is renamed to `.bad-<random>` beside the version
  folders. Nothing in it is deleted, so a person can look at what was there. The other targets of
  the version are left alone.
- **A folder that can't be moved aside stays,** as may happen on Windows while a `ferr` in it runs.
  Nothing is started from it. The person is told which folder it is and to close what uses it, and
  no download is offered, because a new copy could not take its place.
- **A copy that is gone when it is to be started, just after its check,** was moved by another
  window. The check is run once more, and its answer counts. A copy that is then gone again counts
  as not installed. On Linux the system gives the same error for a build whose loader is missing, so
  without this the session would turn to the other build.
- **A file that can't be read is not a failed check.** Something else may hold it for a moment, so
  the copy stays for the next try.
- **What was moved aside is checked too.** Between the check and the move, another window can move
  the bad copy aside itself and put a good one in its place. A good copy that was moved by such a
  chance goes back, unless there is a new one already, and the check starts again.
- **A bad copy that is gone before it is moved, with another copy in its place,** is another
  window's work too. The check starts again, at most 3 times, so that a good copy there is started.
  The maintainer approved this.
- **On Windows the move is tried again for a second,** because another window that reads the files
  holds it up. A `ferr` that runs holds it up for longer.
- **A file that no later try could read counts as missing.** That is a link that leads to itself, or
  a file of more bytes than a download may have. So no such file is ever read into memory.
- **The extension starts the server itself each time,** after a crash too, so that no start skips
  the check. This document needs that from the design document for the VS Code extension.

**Why before each start and not only once:** the folder is an ordinary one that any program of the
person's can write. A copy that was good when it was installed may not be the file that is there
now.

### What the check does not cover

- **The moment between the check and the start.** A program that can write the folder can still
  change the file in that moment. The check finds a damaged, swapped or replaced file. It is not a
  guard against a program already running as the same person.
- **A cache that other people can write.** The folders that the extension makes are for their owner
  alone. It does not change the permissions of a cache directory that was there before.
- **A changed extension.** Someone who can change the extension's own files can change its keys.
- **A binary named by its path.** That is decided: no signature is checked for it.

### A binary named by its path

When the setting for the path of `ferr` is set, none of this document runs. Nothing is downloaded,
no signature is read, no installed copy is looked for, and the setting for downloads has no effect.
The extension starts the binary at the path and checks the protocol version its server reports, as
it does for any server, and the design document for the VS Code extension says how. If the path
can't be started, or names something that does not answer as `ferr lsp` does, the extension says so
and does not fall back to a download.

**Why no fall back:** a person who names a path has said which program to run. Running another one
silently would be a surprise, and on a machine that must not download it would be worse.

### What a person is told

Every outcome above that stops `ferr` from starting is shown once, with the reason and the next
step, and written to the extension's log with the version, the target and the folder. A message
never holds a key, a signature's bytes or an address's query. How messages and the log are shown is
the design document for the VS Code extension's.

### The code is kept apart from the editor

The check, the download and the handling of folders live in modules that don't use the editor's own
interface. They take the machine's facts as arguments: the system, the CPU, the folder, the keys,
the address and the rule for which addresses are allowed. The rule that ships allows HTTPS only; a
test passes one that also allows its own server.

**Why:** the unit tests then run them as they are, on any platform, for every platform's rules.

## How it is checked

A change to the check, the keys or what is downloaded is high-risk: it decides which program runs on
a person's machine. It gets the second review that [AGENTS.md](../../AGENTS.md) describes.

The check carries none of the numbered properties of
[the architecture document](../architecture.md#how-correctness-is-shown).

| Check                                                                                                                                                                               | Against                                                                 | Kind         |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- | ------------ |
| A good signature passes; a changed byte, version or target fails; a key on another curve, a key that can't be read and bytes that aren't DER fail without an error                  | A pair of keys the test makes                                           | Default test |
| Every signature the signing tool makes passes, whether its key is the first or the second of the two                                                                                | Vectors the signing tool writes from the example key RFC 6979 publishes | Default test |
| The extension's list of targets is the signing tool's                                                                                                                               | Each other                                                              | Default test |
| The file names the extension asks for are the names the release job gives its files                                                                                                 | Each other                                                              | Default test |
| The loader's path that the extension carries for each glibc target is the path the release job holds a build of that target to                                                      | Each other                                                              | Default test |
| A good download is installed; one with a wrong signature, one cut short, one over a limit, one that redirects away from HTTPS and one that never answers leave nothing in the cache | A server the test starts on the machine's own loopback address          | Default test |
| Two downloads of one version at once leave one good copy, and nothing else in the cache or the folder for temporary files, on one file system and on two                            | The same server                                                         | Default test |
| A download is installed the same way when the folder for temporary files is on another file system than the cache, and the temporary folder is gone afterwards                      | A stand-in for the rename that refuses it as the system would           | Default test |
| An installed copy whose binary was changed, whose signature is missing, or that sits under another target's folder is moved aside and not started                                   | Folders the test makes                                                  | Default test |
| The staging folder, and each folder made in the cache, can be used by its owner alone                                                                                               | Folders the test makes, on Linux and macOS                              | Default test |
| A copy that fails its check and cannot be moved aside is not started, and no download is offered                                                                                    | A stand-in for the rename that refuses it                               | Default test |
| The choice of the Linux build, for each kind of report                                                                                                                              | Made-up reports                                                         | Default test |
| With the setting for the path set, no request is made and no folder is read                                                                                                         | A real VS Code, with a locally built `ferr`                             | Asked for    |
| The offer, each of its answers and each value of the setting; a download through the editor's proxy settings                                                                        | A real VS Code, with the test build and a local server                  | Asked for    |
| On Linux, the runtime's report holds what the choice of build reads                                                                                                                 | A real VS Code on Linux                                                 | Asked for    |

The default tests run with the extension's other tests, in the one command that runs every default
check. They use no network: the server is on the machine itself.

Still to be confirmed by running, each named where it is used above: that the runtime's report holds
the same inside an editor on Linux, which the test in a real VS Code checks when it runs there; the
loader the glibc build names; and whether Windows marks a file that the extension writes, which the
design document for a release also asks.

## What was consulted

- [The product document](../product.md), [the architecture document](../architecture.md),
  [the roadmap](../roadmap.md) and [AGENTS.md](../../AGENTS.md).
- RFC 5280, section 4.1.2.7, and RFC 5480, section 2, for the form of the public keys. RFC 3279,
  section 2.2.3, for the form of the signature, from which its greatest length follows.
- Node 26.12.1, run: the check of a P-384 signature with SHA-384 in DER against a public key in PEM;
  its answer for another version in the signed line and for bytes that are not DER; the curve it
  reports for a P-384 key and for a P-256 key; DER signatures of 101 to 104 bytes over 200 made;
  and, on macOS, that its diagnostic report has a header and a list of shared objects.
- Node 26, run in the containers `node:26` and `node:26-alpine` for x86-64 and ARM64: what its
  report holds on Linux.
- VS Code 1.150.0, run on macOS with the test in a real VS Code: a download goes through the proxy
  that the editor's settings name, and what becomes of two equal notifications. It also did not show
  a notification that came right after some others.
- The XDG Base Directory Specification, for when `XDG_CACHE_HOME` counts as not set. No copy was
  open while this document was written, and the rule was checked against it when the code was. It
  also asks that a missing folder is made for its owner alone.
- Microsoft's page on `KNOWNFOLDERID`, for `%LOCALAPPDATA%`, and Apple's File System Programming
  Guide, for `~/Library/Caches`.

## Open questions

| Question                                                                                                                                                                                         | Decided in                                                                                                                  | Recommendation                                                                                                                                                                                                                   |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Does an updated extension go on running the older `ferr` versions after a key change? As this document stands it refuses them, because it carries only the key in use and the next one           | Not decided: the maintainer has put it off. It is answered before a key is first changed                                    | Yes, when the old key was never exposed: keep it, for the versions it signed. When it was exposed, refuse them, with a message that says why                                                                                     |
| What happens to a cached copy whose signature no key that the tool carries made? As this document stands it is moved aside, so two tools with different keys can each move the other's good copy | Not decided: the maintainer has put it off. It is answered before a key is first changed, or a second tool shares the cache | Leave it in place, do not run it, and tell the person                                                                                                                                                                            |
| Is a file that the extension writes marked by Windows as downloaded?                                                                                                                             | Milestone 6: First release                                                                                                  | Find out in a real editor on Windows. If it is, the extension says what to do and the user guide repeats it. On macOS it is not: a file written from an extension in VS Code Insiders 1.152.0 had no mark of a download, and ran |
| What are the limits on the binary's size, the signature's size and the time of a download?                                                                                                       | Milestone 6: First release                                                                                                  | Keep 256 MiB, 256 bytes, 30 seconds with no data and 10 minutes for both files until the first real builds are made. Then set the binary's limit from their size, with room to grow                                              |
