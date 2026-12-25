# Ferrocup for VS Code

Formats Java files with [Ferrocup](https://github.com/ferrocup/ferrocup), a toolchain for Java
written in Rust.

The extension is in development and is not published yet. So far it only finds `ferr` and says what
is wrong when it can't.

## Settings

- `ferrocup.path`: the absolute path of the `ferr` program to use. On Windows it includes `.exe`.
  Only your own settings can set it: a value in the settings of a workspace or a folder is ignored.
  `ferr` is never looked for anywhere else.
