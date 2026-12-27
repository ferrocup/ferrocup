# Ferrocup for VS Code

Formats Java files with [Ferrocup](https://github.com/ferrocup/ferrocup), a toolchain for Java
written in Rust.

The extension is in development and is not published yet. It needs a `ferr` on your machine, which
the setting below names. Format Document then formats a Java file with it, and gives the file the
line ending that `ferrocup.toml` sets. Format Selection formats the statements and declarations that
the selection touches, and the file keeps its line ending. The problems of an open `ferrocup.toml`
show as you type.

## Settings

- `ferrocup.path`: the absolute path of the `ferr` program to use. On Windows it includes `.exe`.
  Only your own settings can set it: a value in the settings of a workspace or a folder is ignored.
  `ferr` is never looked for anywhere else.
- `ferrocup.workers`: the number of workers that `ferr` starts, a whole number. With `0`, or when it
  is not set, it is as many as the system can run at once. Only your own settings can set it.

## Commands

- **Ferrocup: Restart Server** starts `ferr` afresh, such as after you built a new one at the same
  path. A server that stops by itself is started again without it, unless it keeps stopping.
- **Ferrocup: Show Log** opens the log. It says which `ferr` runs, and why a file was left as it is.
