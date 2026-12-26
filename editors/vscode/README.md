# Ferrocup for VS Code

Formats Java files with [Ferrocup](https://github.com/ferrocup/ferrocup), a toolchain for Java
written in Rust.

The extension is in development and is not published yet. Format Document formats a Java file with
`ferr`, and gives the file the line ending that `ferrocup.toml` sets. Format Selection formats the
statements and declarations that the selection touches, and the file keeps its line ending. The
problems of an open `ferrocup.toml` show as you type.

Each project names the version of Ferrocup that it uses, in its `ferrocup.toml`. The extension runs
the installed copy of that version, once it has checked that the copy is a release of Ferrocup. Two
projects of different versions can be open in one window. The key for that check is not in the
extension yet, so for now it needs a `ferr` of your own, which the first setting below names.

## Settings

- `ferrocup.path`: the absolute path of a `ferr` program of your own, which then serves every
  project, in the place of the version that each names. On Windows it includes `.exe`. Only your own
  settings can set it: a value in the settings of a workspace or a folder is ignored. `ferr` is
  never looked for anywhere else.
- `ferrocup.workers`: the number of workers that `ferr` starts, a whole number. With `0`, or when it
  is not set, it is as many as the system can run at once. Only your own settings can set it.

## Commands

- **Ferrocup: Restart Server** starts `ferr` afresh, such as after you built a new one at the same
  path. A server that stops by itself is started again without it, unless it keeps stopping.
- **Ferrocup: Show Log** opens the log. It says which `ferr` runs, and why a file was left as it is.
