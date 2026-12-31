# Design: the workspace

This document covers `ferrocup_workspace`, the crate that finds Java files, reads them, writes them,
finds the `ferrocup.toml` and the `.gitignore` files that apply to each, and runs work on many files
at once. [Milestone 3 of the roadmap](../roadmap.md#3-configuration-and-files) builds it. Where it
disagrees with [the product document](../product.md) or
[the architecture document](../architecture.md), they are right and this one changes.

## What it is for

It is the only crate that touches the file system. Every other crate takes text and returns values,
so this one carries everything that can differ between two machines: how a path is written, what a
folder holds, what a link leads to, and what happens when a disk fills up. It answers five
questions:

- **Which files?** From the paths a person names to the Java files under them.
- **What is known about this path?** The `ferrocup.toml` that applies, and whether a `.gitignore`
  file or the configuration leaves the path out. The answer is the same for a file that a walk
  finds, a file that is named, and a path where nothing is yet.
- **What does this file hold?** Its bytes, as checked text or as a refusal.
- **Can this text be put in the file?** The write, and what is left when it fails.
- **How is the work shared out?** Threads, with each file's result passed on as soon as it is ready.

It decides nothing about a file's result. Whether a file is formatted, skipped or reported belongs
to the design document for the engine.

## Already decided

| Decision                                                                                                                                                                                                                                                                                                                                                                 | Recorded in                                                                        |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------- |
| `ferrocup_workspace` is the only crate that touches the file system                                                                                                                                                                                                                                                                                                      | [The architecture document](../architecture.md#the-crates)                         |
| A Java file is UTF-8. A byte-order mark is refused, and so is a file of more bytes than a `u32` can count. A refused file is reported and left as it is. A file may use any line ending, and may hold more than one                                                                                                                                                      | [The product document](../product.md#files)                                        |
| A file that a `.gitignore` file ignores is skipped. The `.gitignore` files from a file's folder up to its root apply                                                                                                                                                                                                                                                     | The product document                                                               |
| A file's root is the closest folder, its own or one above it, that holds an entry named `.git`, a file or a folder. Where there is none, it is the folder of the `ferrocup.toml` that applies. Nothing else of Git's is read: not a global ignore file, and nothing inside a `.git` folder                                                                               | The product document                                                               |
| Which files are skipped depends only on the files, and is the same from the command line and from an editor, wherever `ferr` is run. A command-line argument turns the skipping off                                                                                                                                                                                      | The product document                                                               |
| A walk differs in three ways from a file that is named, or open in an editor. It passes over symbolic links, it does not enter a folder named `.git`, and it does not look inside a folder that is left out, so it never reaches a repository or a `ferrocup.toml` nested there, while a file inside it that is named, or open in an editor, is judged from its own root | The product document                                                               |
| The closest `ferrocup.toml` applies, and files further up are not read or merged                                                                                                                                                                                                                                                                                         | [The product document](../product.md#configuration)                                |
| Files are processed in parallel, on threads, with no async runtime. Each file's result is the same at any number of threads. No result is held back to wait for another file, and what is reported for one file stays together                                                                                                                                           | [The architecture document](../architecture.md#rules-that-hold-everywhere)         |
| A library crate never panics, prints or exits. There is no `unsafe` code                                                                                                                                                                                                                                                                                                 | The architecture document                                                          |
| Code that recurses over nested Java runs on a thread with a large stack. The size of that stack is one constant, and every thread that such code runs on is started with it                                                                                                                                                                                              | The architecture document                                                          |
| A walk of a folder never follows a symbolic link. One that a person names is used: the file it leads to is read, and it is written through the link, which stays a link. A path is handled as text and is never resolved                                                                                                                                                 | Decided by the maintainer; recorded here                                           |
| A named file that is ignored is skipped, like an ignored file that a walk finds                                                                                                                                                                                                                                                                                          | Decided by the maintainer; recorded here                                           |
| A Java file with no `ferrocup.toml` is an error that says so                                                                                                                                                                                                                                                                                                             | Decided by the maintainer; recorded in the design document for the configuration   |
| A file is written in place, and no new file is renamed over it. A rename would replace a symbolic link with a file, break hard links, and can lose the file's owner and permissions                                                                                                                                                                                      | Decided by the maintainer; recorded here                                           |
| Work runs on the standard library's threads and a queue they share, with no dependency                                                                                                                                                                                                                                                                                   | Decided by the maintainer; recorded here                                           |
| A path that a person names is used as it is typed. When the system finds it, it is handled, and otherwise it is a failure. The case that the disk has is not checked, and neither is it for `ferrocup.toml`, `.git` and `.gitignore`                                                                                                                                     | Decided by the maintainer; recorded here                                           |
| A command that writes files catches an interrupt. The write in hand is finished and no other is started                                                                                                                                                                                                                                                                  | [The product document](../product.md#the-formatter)                                |
| A file is not synced to the disk after it is written, unless a measurement with `ferr fmt` shows that a sync costs little                                                                                                                                                                                                                                                | Decided by the maintainer; recorded here                                           |
| Nothing stands in for a file. Settings are read from the disk alone, for the command line and for the language server: an unsaved `ferrocup.toml` in an editor is never consulted                                                                                                                                                                                        | Decided by the maintainer; recorded in the design document for the language server |
| A `..` that follows a link to a folder is accepted. The text of the path decides, though the system would go to the folder above what the link leads to. The user guide says so                                                                                                                                                                                          | Decided by the maintainer; recorded here                                           |

## Decisions

### One value holds what a run has learned

```rust
pub struct Workspace { /* what was learned of each folder */ }

impl Workspace {
    /// What is known about one path, whether or not anything is there.
    pub fn facts(&self, path: &FilePath, kind: Kind) -> Result<PathFacts<'_>, FactsError>;
    /// The files under the named paths that are not left out, each with its facts.
    pub fn walk(&self, named: &[FilePath]) -> Walk<'_>;
    /// Why a walk does not reach a file that is not left out.
    pub fn not_reached(&self, path: &FilePath) -> Option<NotReached<'_>>;
    pub fn read(&self, path: &FilePath) -> Result<SourceText, ReadError>;
    pub fn write(&self, path: &FilePath, before: &SourceText, after: &str)
        -> Result<Written, WriteError>;
}
```

A `Workspace` is made with the current folder, or with none, and with the skipping of ignored files
on or off. A command that writes files also gives it the stop flag that the section on writing
describes. It remembers, for each folder it has looked at, which of three names the folder holds,
and each `ferrocup.toml` and `.gitignore` file it has read. Each is read once for one `Workspace`.
Nothing is kept beyond that value. The command line makes one for a run. The language server makes
one for each piece of work, as its design document says, because the files may have changed in
between.

`PathFacts` is a type of `ferrocup_config`, and the design document for the configuration defines
it: the settings for the path, or why it has none, the folder of the `ferrocup.toml` that applies,
and what leaves it out. This crate fills it in and defines no such type of its own. The facts name a
folder in its matched form, and this crate gives the shown form of a folder at or above the path
from that.

`facts` gives the facts, or a `FactsError`: a `ferrocup.toml`, a `.gitignore` file or a folder that
the answer needs could not be read. `FactsError` is a type of `ferrocup_config` too. It holds the
path that failed and the kind of failure, and that crate words it, as it words why a path has no
settings, so the command line and the language server show the same words. A walk gives a file whose
facts cannot be given together with that error, and goes on. A `Workspace` also keeps the warnings
it met, each a typed value of `ferrocup_config`, and a caller takes them once. At first there is one
kind: a `.gitignore` that is a link and was not read. Every read of a file goes through one private
function, and it reads the disk. Nothing else is ever put in a file's place: the maintainer decided
that only saved files are consulted for settings, also in an editor.

The crate depends on `ferrocup_text` and `ferrocup_config`, and on nothing outside the standard
library. Its tests use `proptest`.

**Every error of this crate is a typed error, and this crate words none of them.** A `ReadError` is
the refusal of `ferrocup_text`, passed on as it is, or a failure to read, with its kind. A
`WriteError` is a failure to write, with its kind. The engine turns a refusal into the diagnostic a
person sees, so a file, standard input and an open document get one wording. A failure to read or to
write is worded by whoever called, in its one output layer: the command line's, or the language
server's.

**Why:** text from standard input is refused without ever passing through this crate, so words
chosen here could not be the words for it.

### A path is text, in one form on every platform

A path that a person gives is made absolute by its text:

- A relative path is joined to the current folder, which the caller gives when it makes the
  `Workspace`. The command line asks this crate for it once, and the crate takes it as the system
  gives it. A test gives its own. The language server gives none: every path it works with is
  absolute, and each is shown in full.
- A `.` is dropped. A `..` drops the name before it, and at the top of the file system it is dropped
  alone. Doubled separators become one, and one at the end is dropped, so `A.java/` names the file
  `A.java` where the system would refuse it. Here too the text decides. After a link to a folder,
  the system would take a `..` to the folder above what the link leads to, so the text can name
  another file than the system would. The maintainer decided that this is accepted: the text
  decides, and a `..` after a link is not refused. The user guide says so.
- Nothing is asked of the file system. A link in the path is never replaced by where it leads, so a
  link's own place decides which `ferrocup.toml` and which root it has.
- An empty text is an error, and not the current folder. A script that passes an empty variable
  would otherwise format everything below the folder it runs in.

From the absolute path come two texts:

- **The path as it is shown:** relative to the current folder when it is inside it, and in full
  otherwise, with `/` between names on every platform. The current folder itself is shown as `.`. On
  Windows a relative path whose first name looks like a drive, such as `D:x`, is shown as `./D:x`,
  because without the `./` it would name a path on that drive. This is the text a diagnostic and
  `ferr config` print, so their output is the same bytes on every platform, but for such a name.
- **The path as it is matched:** names joined by `/`, relative to a base folder, which is the form
  `ferrocup_config` takes. The base folder is the top of the file system, and on Windows the top of
  the path's drive, so every path has one matched form.

**Why text:** the decision is that a path is never resolved. It also keeps the answer for a path
that does not exist the same as for one that does, which an editor's unsaved document and
`ferr config` both need.

### No name is checked against the case that the disk has

Ferrocup asks the system for what it needs by name, and uses what the system gives. It never lists a
folder to find out how a name in it is written. This holds for two kinds of names:

- **A path that a person names** is used as it is typed. When the system finds it, it is handled.
  When the system does not, it is the error for a path where nothing is. The same holds for the path
  that `--stdin-filepath` names, and for the path of a document open in an editor.
- **The three names that Ferrocup looks for:** `ferrocup.toml`, `.git` and `.gitignore`.

What follows depends on the file system:

| What is on the disk or typed                 | Where the file system ignores case                         | Where it respects case        |
| -------------------------------------------- | ---------------------------------------------------------- | ----------------------------- |
| `src/A.java` on the disk, `SRC/A.java` typed | The file is handled, under the path as it is typed         | Nothing is there              |
| A file named `Ferrocup.toml` or `.GITIGNORE` | It is used                                                 | It is a file like any other   |
| An entry named `.GIT`                        | It makes the folder it is in a root, and no walk enters it | It is an entry like any other |

The patterns of `include`, `exclude`, the `paths` of an override and the `.gitignore` files are
matched against the path as it is typed, by case. A name whose accents are composed in another way
is the same as one in another case here. Where the file system ignores the difference, that has two
consequences:

- **A pattern can miss a path that is typed in another case.** `SRC/gen/A.java` opens the file
  `src/gen/A.java`, and the pattern `src/gen/` does not match it. So the file is formatted when it
  is typed that way, and left out when it is typed as the disk has it. The `paths` of an override
  miss a path in the same way, and the file then gets other settings.
- **A file that is named in two cases is two paths,** and is given twice.

A walk reads names from the disk, and must agree with a path that is named. So when it meets a
folder such as `.GIT`, it asks the system whether that is the folder that `.git` finds. The number
of the entry says so on Linux and macOS, and its resolved path on Windows. The same question is
asked of a folder with such a name in a named path. A listing that holds one of the three names in
another case does not answer whether the folder has it, and the system is asked. A few file systems
also ignore characters that show nothing, and a name with one is not looked for in a listing.

**Why:** the maintainer decided it. Ferrocup accesses what it is given, and either that works or it
is a failure. Which case the disk has is not for Ferrocup to verify.

### Finding Java files

Each named path is one of three things:

- **A file.** It is judged like any other file: its facts are worked out, and it is used unless it
  is left out. `include` of its `ferrocup.toml` decides whether its name makes it a Java file, as
  the design document for the configuration describes. No separate rule about its name exists.
- **A folder.** It is walked.
- **Nothing, or something that is neither.** A path where nothing is, and a path to a pipe or a
  device, is an error for that path. It is told apart before anything is opened, because opening a
  pipe can wait for ever.

A walk lists one folder at a time, without recursion, and looks at the kind of each entry without
following a link:

- A symbolic link is passed over, whether it leads to a file or a folder.
- A file is taken when it is not left out. Its facts go with it.
- A folder is entered unless it is named `.git`, or is left out as the next sections describe.
- Anything else is passed over.

A walk yields files in the order it meets them. The order is not sorted and nothing may depend on
it. A file that two named paths reach by the same absolute text is yielded once. A folder that
cannot be listed is an error for that folder, and the walk goes on.

Where a `ferrocup.toml`, a `.gitignore` file or a folder above cannot be read, nothing can be said
about the entries of a folder. The walk then gives that one error for each file and each folder in
it, as `facts` does for a named one, also where the name is not a Java file's. It does not enter
those folders, because the file that could not be read may leave them out. A named folder whose own
facts cannot be given is one error and is not walked. A caller can show equal errors once.

A path that no `ferrocup.toml` applies to cannot be judged by its `include`, and neither can a path
under a `ferrocup.toml` with an error. The default of `include` is used then, for a walk and for a
named file alike, so that each Java file there is given with the fact that it has no settings, and
is reported. A file that the default does not take, such as a named `notes.txt`, is left out there
as it is anywhere else, and nothing is said about it.

So a file is judged in one order, which is the order the design document for the engine gives. A
file that a `.gitignore` file ignores is left out. Then a file that `include` does not take is left
out: the `include` of its settings, or the default. Then a file with no settings is given with that
fact, and is reported. Then a file that `exclude` matches is left out.

### Symbolic links

| Where the link is                          | What is done                                                                                                                                                            |
| ------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Found by a walk                            | Passed over, so a walk cannot loop or leave the folder it was given                                                                                                     |
| Named, and leads to a file                 | The file is read through the link and written through it. The link stays a link                                                                                         |
| Named, and leads to a folder               | The walk starts in that folder. Every path under it keeps the link's own text                                                                                           |
| In a folder above a named path             | Used as the system uses it. The text of the path still decides its settings and its root                                                                                |
| In a named path, before a `..`             | The `..` drops the link's name from the text. The system would go to the folder above what the link leads to, so the two can name different files, and the text decides |
| A `ferrocup.toml` that is a link to a file | Read through the link                                                                                                                                                   |
| A `.gitignore` that is a link              | Not read, with one warning that names it. Git 2.54.0 does not read one either, and warns                                                                                |

### Reading a file

1. The path is asked what it is, following a link. Anything but a file is an error, and is not
   opened.
2. A file whose size is more than a `u32` can count is refused from its size, before any of it is
   read into memory.
3. The bytes are read whole and handed to the one check of `ferrocup_text`, which gives source text
   or a refusal: too large, a byte-order mark, or not UTF-8.

A file that a walk found and that is gone when it is read is an error for that file. A file that is
there and cannot be read is an error too. Only "not found" ever means that something is absent, and
only for the three names Ferrocup looks for.

An error holds a kind of Ferrocup's own, chosen from the kind of error the system gives, and the
caller's words are chosen from that kind. The kinds are those that `ferrocup_config` has for a
failure to read. The system's own message is never kept or shown, because it differs by platform and
by language, and the output must be the same bytes everywhere. `ferrocup.toml` is read the same way.
A `.gitignore` file is read as bytes, up to the same size, and handed to `ferrocup_config`
unchecked, since Git reads it as bytes.

### A path's root, and the `.gitignore` files that are read

- **The root of a path** is the closest folder at or above it that holds an entry named `.git`,
  whatever the entry is. For a file that starts at its own folder. For a folder it starts at the
  folder itself. Where no folder holds one, the root is the folder of the `ferrocup.toml` that
  applies. Where there is none of those either, the path has no root and nothing ignores it.
- **The `.gitignore` files that apply** are those in the folders from the path's own folder up to
  its root, the root included. A `.gitignore` file inside a folder is not asked about that folder
  itself.
- **Nothing else is read.** No walk lists or enters a folder named `.git`, and no file of a person's
  home folder is looked for. For a path that is named inside a `.git` folder, the `.gitignore` files
  in there are not read either. The closest `ferrocup.toml` is still looked for from the path's own
  folder up.
- **The search goes up to the top of the file system.** A test gives the `Workspace` a folder to
  stop at, so that a `.git` above its temporary folder cannot change its answer. The binary never
  sets one.
- **A `.gitignore` or a `ferrocup.toml` that is there and cannot be read is an error** for every
  path it applies to. It is never treated as absent, because the answer without it could be to
  format a file that should be left alone. The error is the `FactsError` above.
- **The switch turns all of this off.** A `Workspace` made with the skipping off reads no
  `.gitignore` file and looks for no root. What the configuration leaves out is still left out. The
  option that sets it belongs to each command that formats or lints. `ferr config` has none, as its
  design document says.

### What a walk enters

Whether a path is left out is a fact about that one path: its own root, the `.gitignore` files up to
that root, and the `ferrocup.toml` that applies to it. `facts` gives it, and a walk gives every file
it yields the same facts that `facts` would.

A walk does not enter a folder that is left out. The folder is judged as an entry of the folder
being walked, with that folder's root and that folder's `ferrocup.toml`: it is not entered when a
`.gitignore` file ignores it or `exclude` matches it. The folder a walk starts in is never judged.
It is where a person pointed, and the files in it are judged one by one.

**Why this loses nothing inside one root and one configuration:** a file inside a folder that a list
matches is matched too, whatever a later line says. So every file below a left-out folder is left
out, and not entering the folder gives the same files as judging each of them.

### A repository nested in an ignored folder

One case is left, and it is the case of a folder that an outer repository ignores and that holds a
repository of its own: a clone under a build folder, or a second working tree kept under an ignored
folder.

- **A walk from outside does not reach it.** The ignored folder is not entered, so the walk never
  learns that a `.git` lies inside.
- **A path named inside it is not hidden.** Its root is the nested repository, and the outer
  `.gitignore` file is above that root and is not read. A walk started inside it, and a document
  open in an editor, get the same answer.

The same shape exists without Git: a folder that an outer `ferrocup.toml` leaves out with `exclude`
and that holds a `ferrocup.toml` of its own.

So the aim that a named file and a walk never differ holds with three exceptions, which the product
document records. A walk does not look inside a folder that is left out, for a new root or a new
`ferrocup.toml`. It passes over symbolic links. And it does not enter a folder named `.git`. On the
first, Git 2.54.0 behaves the same way: from the outer repository the folder is ignored, and inside
the nested one its own files are not.

**Why, and what was set aside:**

- **Looking inside every left-out folder for a `.git`** would remove the exception. It loses twice.
  A walk would list every build folder and every dependency folder to their full depth. And a walk
  from the outer root would then rewrite files in a second working tree, or in a stale clone under a
  build folder, which a person who ignored that folder does not expect.
- **Hiding the nested repository from a named path too** needs the `.gitignore` files above a file's
  root, which the product document says are not read. It would also stop Ferrocup from working at
  all inside a working tree that the main one ignores.

### Why a walk does not reach a file

`not_reached` says whether a file that is not left out is one of the three exceptions, and which:
the folder that the walk starts in, the entry at which it stops, and why it passes that entry over.
The command `ferr config` tells a person. The maintainer decided that it does.

- **It takes the walk's own steps along the path.** From the folder where the walk starts, it lists
  each folder, looks for the next name of the path, and asks the one function that decides for the
  walk too what is done with an entry. So the two cannot drift apart.
- **The walk starts in the current folder,** or where the file is not below that, in the folder of
  the `ferrocup.toml` that applies to the file.
- **Where the answer is not certain, there is none.** That is so when a folder on the way can't be
  listed, when a file that may leave it out can't be read, and when the listing does not have the
  name as the path has it. On a disk that ignores case, a walk meets such a folder under the name
  that the disk has, and patterns may judge that one otherwise. This is the one place where the
  folders of a path that is typed are listed, and it is no check of the path, which is still used as
  it is typed.

### Finding the settings for a path

From the path's own folder upward, each folder is asked whether it holds `ferrocup.toml`. The first
that does is the one that applies, and the search stops there. Its text is read once and handed to
`ferrocup_config`, which gives the settings and, with the `.gitignore` files, what leaves the path
out. This crate matches no pattern itself.

A path with no `ferrocup.toml` at or above it has no settings, and the fact says so. A
`ferrocup.toml` with an error gives no settings to any path it applies to, and its problems are kept
with it, to be reported once. A file further up is never tried in its place. For a path with no
settings, `ferrocup_config` still works out what leaves it out, from the `.gitignore` files and the
default of `include`.

### Writing a file in place

`write` is given the text that was read and the new text. The new text is whole in memory before the
write starts, so the write is the only step that can stop part way.

1. When the two texts are equal, the file is not opened.
2. The file is opened once, for reading and writing, through a link if the path is one. Opening
   never makes a file and never empties one.
3. Through that one handle, the file must be a file and must still hold exactly the bytes that were
   read. A file that already holds the new bytes is left alone. A file that holds anything else was
   changed since, and is an error that says to run Ferrocup again. Nothing is written.
4. The new bytes are written, and the file is cut off after them when they are fewer.

The file is not synced to the disk. Permissions are never changed: a file that cannot be opened for
writing is an error for that file.

A failure to write has one of six kinds: the file is no longer there, permission is denied, it is
something else than a file, another program holds it, which only Windows reports, there is no room
for it on the disk, or anything else. A file on a disk that can only be read is one that permission
is denied for. As for a read, a path that leads to a pipe or a device is told apart before it is
opened.

**Why check what the file holds:** a person may save the file in an editor between the read and the
write. Writing over that save would lose their work, which is worse than asking them to run the
command again.

Two things are not seen. A save that comes between the check and the end of the write is lost, or
mixed with the new text. The time between them is that of one write, and no system offers a lock
that every editor obeys. And since the file is not synced, a disk that takes the bytes and later
fails to store them, as a network disk may when it is full, tells nobody.

### When a write stops part way

A write in place has no moment at which the old file is swapped for the new one. So the order of the
steps is chosen to leave the old bytes whole for as long as possible, and a failure is undone.

- **The part that makes the file longer is written first.** When the new text is longer than the
  old, the bytes past the old length are written before any old byte is touched. A full disk is the
  likeliest reason for a write to stop, and it nearly always stops this step. The length is then set
  back, and the file is as it was.
- **Then the old bytes are written over,** from the start, and the length is set when the new text
  is shorter.
- **A failure from then on puts the old text back** through the same handle: the old length, and
  then the old bytes from the start. The length goes first, because cutting off what was added can
  free the room for the bytes on a disk that never writes over a byte in its place. Each is tried
  even when the other fails. The result is an error for that file whose kind says that it could not
  be written and is as it was.
- **When putting it back fails too,** the file is read once more through the same handle. A step of
  putting it back can fail where it had nothing to do, and a file that holds exactly the old text is
  reported as the one above is: it could not be written and is as it was. For any other file, and
  for one that cannot be read, the error has a kind of its own: the file may now hold part of the
  old text and part of the new. The message made from it names the file and says to restore it from
  version control. This is the one error that reports damage, and its wording is the strongest
  Ferrocup has.

What cannot be undone: a process that is killed, or a machine that loses power, between the first
changed byte and the last. The file can then hold a mix. That is the cost of writing in place, which
the decision accepts for what a rename would lose.

A first interrupt is not such a case. A command that writes files catches it, as the design document
for the command line says, and its handler sets a stop flag. The command makes the flag and gives it
to the `Workspace` and to the handler. A write that has begun is finished. A write that has not
begun when the flag is set is refused, with a kind of its own, and its file is left as it is. The
flag is asked once the write has its turn, so that a write that waited for another is refused too. A
write whose two texts are equal changes nothing and is never refused. Writes happen one at a time,
as the next paragraph says, so one write at most is in hand. That is how no other write is started,
at any number of threads. A second interrupt ends the process at once, as the design document for
the command line records, and is a case of the kind above: the write in hand may be cut short.

**Writes happen one at a time.** One lock in the `Workspace` is held from the check in step 3 of the
write to its end. Two paths can name one file, through a link, or in two cases where the file system
ignores case, and paths are never resolved to find that out. Two threads could then pass the check
together and write different texts into the same file at once. With the lock the second thread finds
a file that already holds its new text, and leaves it alone. When the two texts differ, it finds a
file that holds neither its old text nor its new one, and reports it. A write is short next to
parsing and formatting, so the lock costs little.

**A read waits for a write that is going on,** and a write for the reads that are. Otherwise a read
through a second path to the file could give a part of the new text and a part of the old one, and
the file would be reported for a mistake that it does not have. Reads do not wait for each other.
The cost is that one slow read, such as of a file on a network disk that has stalled, holds up the
writes of all other files until it ends.

### Running work in parallel

```rust
pub fn run<T, R: Send>(
    items: impl Iterator<Item = T> + Send,
    threads: NonZeroUsize,
    stack_size: usize,
    work: impl Fn(T) -> R + Sync,
    caught: impl Fn() + Sync,
    each: impl FnMut(Outcome<R>) -> ControlFlow<()>,
) -> Result<(), SpawnError>;
```

- **The queue is the iterator.** It sits behind a lock, and each thread takes the next item when it
  is free. A walk can be that iterator, so the first files are worked on while the rest are still
  being found.
- **Each result goes at once to the calling thread,** over a channel of the standard library with a
  fixed length, and `each` is called there. One thread handles one result at a time, so what is
  reported for one file stays together. Nothing is sorted and nothing waits for an earlier item.
- **The work never runs on the calling thread.** The threads are scoped, named, and made with the
  stack size the caller gives. A caller whose work parses or formats gives the one constant that the
  architecture document asks for. That constant lives in `ferrocup_java_syntax`, which this crate
  does not depend on, so the size comes in as a value. With one thread, one such thread is still
  started.
- **The results are the same at any number of threads** because the work for one item reads nothing
  that another item's work writes. The `Workspace` it shares only fills in what the disk holds.
- **A panic in the work is caught for its item.** An `Outcome` is the result of the work, or the
  fact that the work for that item panicked, which is a failure of Ferrocup's own. The other items
  are finished. What is shown and which exit code follows belong to the design document for the
  command line. That document asks that whoever catches a panic says so on the thread that panicked,
  before that thread does other work. So the caller gives `caught`, which `run` calls there and
  then.
- **A panic while the next item is looked for is caught too.** It gives one outcome that says so,
  and no other item is taken, because an iterator that panicked can't be trusted to go on.
- **`each` can stop the run.** No new item is then taken. The items already started are finished,
  and their results still go to `each`, so a failure among them is still reported. A command that
  was interrupted stops the run in this way when it finds the stop flag set. A walk looks at the
  same flag before it looks at each named path and lists each folder, and ends when it is set. So an
  interrupt also ends a walk that is finding no Java file, where `each` is never called.
- **Fewer threads than asked for is not an error.** When the system starts some threads and refuses
  the rest, those started do all the work. Only a run that can start none is an error. The number is
  the caller's to give, and the crate offers the number the system says can run at once.

### What differs between platforms

| What                         | What Ferrocup does                                                                                                                                                                              |
| ---------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| The separator                | On Windows both `\` and `/` separate names. Elsewhere `\` is a character of a name. Shown and matched paths use `/` everywhere                                                                  |
| Windows drives               | A drive letter is written in upper case, so two spellings of one drive are one path. A path that names a drive and no root, such as `C:src`, is an error that asks for a full path              |
| A name that is not Unicode   | Matched and shown with U+FFFD in place of each part that is not, and opened by its real name. A pattern matches that text, so it cannot tell two such names apart where only those parts differ |
| How a name is composed       | A walk compares a name as the disk gives it, and a named path is compared as it is typed. Ferrocup does not normalize Unicode. A pattern must be written as the name is stored                  |
| Links                        | Symbolic links on every platform, and junctions on Windows, are links                                                                                                                           |
| Long paths on Windows        | A path past 260 characters must work without a setting on the machine                                                                                                                           |
| A file another program holds | On Windows a read or a write can be refused for that reason. It is an error for that file, with a kind of its own                                                                               |
| Line endings                 | Bytes are read and written as they are. A file with all three line endings comes back unchanged from a read and a write of the same text                                                        |
| Names Windows keeps          | A name such as `NUL` is not a file, and is refused as a pipe is                                                                                                                                 |

Each row is a test that runs on Linux, macOS and Windows. Three rows rest on what the standard
library does and are to be confirmed by those tests: that a junction is reported as a link, that a
long path needs nothing more from Ferrocup, and what a kept name answers when it is asked what it
is. A test is never turned off on one platform to make it pass. If the hosted Windows machines
cannot make a symbolic link, the maintainer is asked what to do.

## How it is checked

The crate carries the thread half and the platform half of property 6 of
[the architecture document](../architecture.md#how-correctness-is-shown), and property 2 for what
the disk can hold: no folder, link or file makes it crash or hang.

| Check                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | Kind          |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------- |
| Paths as text: joining, `.` and `..`, separators and drives, the shown form and the matched form. These touch no disk                                                                                                                                                                                                                                                                                                                                                            | Default test  |
| In a temporary folder: roots with `.git` as a folder and as a file, a root from a `ferrocup.toml` alone, a `.gitignore` in each place from the file's folder up to the root and one above the root                                                                                                                                                                                                                                                                               | Default test  |
| A walk and `facts` compared: over trees made at random, the files a walk yields are exactly the files `facts` does not leave out, apart from the three stated exceptions, which have tests of their own                                                                                                                                                                                                                                                                          | Default test  |
| A walk and `not_reached` compared: over trees made at random, with links, and from each folder in them, the files that are said not to be reached are exactly those that are not left out and that a walk does not yield                                                                                                                                                                                                                                                         | Default test  |
| A named file and a named folder in another case than the disk has: both are handled as typed where the file system ignores case, and are not found where it does not. A pattern does not match a path typed in another case. A `ferrocup.toml`, a `.gitignore` and a `.git` in another case are each used where the file system ignores case, and not where it does not, by a walk and for a named file alike. A name that the system does not allow has the facts of its folder | Default test  |
| Each kind of file that is refused or cannot be read, and each row of the table of links                                                                                                                                                                                                                                                                                                                                                                                          | Default test  |
| A write that changes nothing, one that makes the file longer, one that makes it shorter, one through a link, one to a file with two hard links, and one to a file changed since it was read                                                                                                                                                                                                                                                                                      | Default test  |
| A write made to fail after each possible number of bytes, through a private seam over the open file that nothing outside the crate can set: the file holds the old text after every failure but the one where putting it back fails                                                                                                                                                                                                                                              | Default test  |
| The same items run on one thread and on many give the same set of results, a panic in one item leaves the others whole, and a stop is obeyed                                                                                                                                                                                                                                                                                                                                     | Default test  |
| The stop flag, set by the test: a write asked for after the flag is set is refused with its own kind and leaves the file as it is, and a write that had begun when the flag was set, held open through the private seam, is finished. A walk begun after the flag is set lists no folder                                                                                                                                                                                         | Default test  |
| A rule in the lint settings forbids `std::fs` and `std::env::current_dir` in every crate that ships but this one, as the design document for the command line forbids the standard streams. Test code is exempt. So no other crate can touch the file system                                                                                                                                                                                                                     | Default check |
| Every row of the table of platform differences                                                                                                                                                                                                                                                                                                                                                                                                                                   | Default test  |

Every test that makes files uses a temporary folder, made with the standard library alone, and gives
the `Workspace` that folder to stop at. The default tests need no network, no JVM and no Git: a
`.git` in a test is an empty folder or an empty file. CI runs them on all three platforms.

## What was consulted

- The product document, the architecture document and the roadmap of Ferrocup.
- Git 2.54.0 (Apple Git-157), run on small cases: a `.gitignore` that is a symbolic link, a
  repository inside a folder that an outer repository ignores, and a repository inside a folder that
  it does not ignore.
- The Windows documentation of the system's error codes, for the numbers of the errors that are told
  apart by their number.
- The documentation of the paths in Rust's standard library, and their source for Windows (MIT or
  Apache-2.0), for how a name is added to a path there. None of it is copied.

No other documentation of the standard library was read for this document. What this document needs
of it is marked above as to be confirmed by a test.

## Open questions

None.
