# Changelog

Each version of Ferrocup, newest first. A version covers both `ferr` and the VS Code extension.

Before 0.1.0, any version may change anything, also when only its third number is new. From 0.1.0,
while the first number is 0, a new second number may change anything, and a new third number changes
the formatter's output only where it was wrong. The notes of a version name each change to the
formatter's output, and each key, option or exit code that changed or went.

## 0.0.1

The first release. Ferrocup formats Java code, from the command line and in VS Code.
[The user guide](https://github.com/ferrocup/ferrocup/blob/v0.0.1/docs/guide/README.md) shows how to
install it.

- **`ferr fmt`** formats Java 8 to 27 in the style of the Google Java Style Guide. `--check` lists
  the files that are not formatted, for CI.
- **`ferr config`** shows the settings that apply to a file, and what leaves it out.
- **`ferrocup.toml`** sets the line width, the indent and the line ending, and turns each optional
  rewrite on or off.
- **The VS Code extension** formats Java files, and downloads the version of `ferr` that each
  project names after it asks.
- **Builds** for Linux, macOS and Windows, on x86-64 and ARM64.

Ferrocup does not lint yet.
