# The Ferrocup user guide

Ferrocup formats Java code. It is one program, `ferr`, that needs no Java installation, and an
extension that runs it in VS Code.

| Page                                  | What it covers                                              |
| ------------------------------------- | ----------------------------------------------------------- |
| [Getting started](getting-started.md) | Installing `ferr`, and formatting a first project           |
| [The command line](command-line.md)   | Each command, its options, its output and its exit codes    |
| [Configuration](configuration.md)     | Every key of `ferrocup.toml`, and which files are formatted |
| [The editor](editor.md)               | The VS Code extension, its settings, and how it gets `ferr` |

This guide describes the version of Ferrocup that it is stored with. For the version you installed,
read the guide at that version's tag.

## What formatting does

Ferrocup follows the [Google Java Style Guide](https://google.github.io/styleguide/javaguide.html).
It changes the layout of code, and makes a few small rewrites, such as sorting imports. None of them
changes what your program does. Most have a key that turns them off, which
[Configuration](configuration.md#the-formatter-table) describes.

It reads Java 8 to 27.

## What Ferrocup does not do

- It does not lint. The help of `ferr` says that Ferrocup formats and lints, but there is no command
  that lints yet.
- It does not format a file that has a syntax error. It reports the error and leaves the file as it
  is.
- It does not read preview features of Java.
- It does not read the configuration of another tool, such as google-java-format or Checkstyle.
- It does not format files that are not UTF-8, or that start with a byte-order mark. It reports them
  and leaves them as they are.
- `ferr` never uses the network. Only the VS Code extension does, to download `ferr`, and it asks
  first.
