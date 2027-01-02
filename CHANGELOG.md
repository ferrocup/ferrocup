# Changelog

Each version of Ferrocup, newest first. A version covers both `ferr` and the VS Code extension.

Before 0.1.0, any version may change anything, also when only its third number is new. From 0.1.0,
while the first number is 0, a new second number may change anything, and a new third number changes
the formatter's output only where it was wrong. The notes of a version name each change to the
formatter's output, and each key, option or exit code that changed or went.

## 0.0.2

An early alpha. The formatter follows google-java-format in more places, so it may change files that
0.0.1 left as they were.
[The user guide](https://github.com/ferrocup/ferrocup/blob/v0.0.2/docs/guide/README.md) shows how to
install it.

### Changes to the formatter's output

- **Long `//` comments** on a line of their own are cut into several lines.
- **Long lines** now break after a type's annotation, between a type's annotations and the type,
  before the name in a type's declaration, and before a `.` in a long annotation name.
- **Strings** that are reflowed are cut where two literals meet in more cases.
- **Fewer breaks** for a `//` comment before `]`, after a `.` that only names are before, or before
  the `when` of a guard.
- **Lambdas** that are the only argument of a call in a condition no longer hang beside the `(`.
- **Lists** with a short block comment are filled. The types that an enum implements go one to a
  line where a block comment is among them and they do not fit.
- **Records, default values of annotations, enum constants and `for` headers** are laid out
  otherwise around comments, commas and brackets.
- **Argument comments** are written `/* name= */`.
- **`///` comments** that document nothing, and all of them before Java 23, are laid out as `//`
  comments.
- **Imports:** the comment of an import that is removed stays after the import before it.
- **Empty lines:** none stays after a `/** */` before `else`, `catch`, `finally` or the `while` of a
  `do`.
- **Documentation comments:** one with a reference that is cut short is filled, and so is one with
  an `@` in the label of an inline tag before Java 21.

### Fixes

- Formatting no longer changes what `javadoc` shows in a number of Markdown and documentation
  comments, or which declaration a comment documents when an import or a `;` is removed.
- Files that took a second run to settle are now laid out in one.
- A `ferrocup.toml` with very deeply nested tables no longer ends `ferr` with a crash, and at most
  100 of its problems are shown.
- A diagnostic on a very long line is cut short.
- On Windows, a file such as `D:x` in the current folder is shown as `./D:x`.
- The third-party notices hold license texts that were missing.

### The VS Code extension

- **New commands:** "Ferrocup: Format Project", "Ferrocup: Show Settings for This File" and
  "Ferrocup: Create ferrocup.toml".
- A copy of `ferr` that is missing, too large or unable to load is handled better, and the messages
  name `ferrocup.path` or what is wrong with `ferrocup.toml`.
- A first download no longer logs an error.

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
