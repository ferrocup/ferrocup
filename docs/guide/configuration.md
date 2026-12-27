# Configuration

A project's settings are in one file, `ferrocup.toml`, in [TOML](https://toml.io). The command line
and the editor read the same file, so they give the same result.

## Which file applies

The `ferrocup.toml` that is closest to a Java file applies: the one in its folder, or else in the
nearest folder above it. Files further up are not read, and nothing is merged. So a folder with its
own `ferrocup.toml` starts from the defaults again.

`ferr config <PATH>` shows which file applies to a path, and every setting it gives:

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21
```

`legacy/ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 8
```

```console
$ ferr config legacy/Old.java
# path = "legacy/Old.java"
# settings-from = "legacy/ferrocup.toml"
# left-out = false

java-version = 8
...
```

Ferrocup works out a path from its text. A `..` removes the name before it, even when that name is a
link to a folder somewhere else.

A mistake in `ferrocup.toml` is an error, and no file under it is formatted until it is fixed:

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
line-widht = 120
```

`A.java`:

```java
class A {}
```

<!-- example: exits 3 -->

```console
$ ferr fmt
ferrocup.toml:5:1: error: unknown key `line-widht` in the table `formatter`
  |
5 | line-widht = 120
  | ^^^^^^^^^^
  = help: the closest known key is `line-width`

0 files written, 0 already formatted, 1 reported
```

## Which files are formatted

`ferr fmt` formats a file when all of these hold:

1. No `.gitignore` file ignores it. The option `--no-gitignore` turns this off.
2. [`include`](#include) matches it. By default that is every file whose name ends in `.java`.
3. [`exclude`](#exclude) does not match it.

They hold for a file that you name, or that is open in an editor, as well.

Ferrocup reads the `.gitignore` files of the project, and not your global one or
`.git/info/exclude`. It does not follow symbolic links when it looks through folders. A file that
Git tracks is still skipped if a `.gitignore` file matches it.

## Required keys

### ferrocup-version

The version of Ferrocup that the project uses, as `ferr --version` prints it.

- **Value:** a string with one exact version, such as `"0.0.1"`. A range is not allowed.
- **Default:** none. The key is required.

The VS Code extension downloads and runs this version. A `ferr` of another version refuses to
format, so nobody reformats the project with the wrong one:

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.0"
java-version = 21
```

`A.java`:

```java
class A {}
```

<!-- example: exits 3 -->

```console
$ ferr fmt
ferrocup.toml:1:20: error: this file is for Ferrocup `0.0.0`, and this is Ferrocup 0.0.1
  |
1 | ferrocup-version = "0.0.0"
  |                    ^^^^^^^
  = help: run Ferrocup `0.0.0`, or change the line to `ferrocup-version = "0.0.1"`

0 files written, 0 already formatted, 1 reported
```

Write the key on a line of its own, above the first table, in the form shown here. Editors look for
exactly this form.

To update Ferrocup, change this line and run `ferr fmt` with the new version. The release notes say
when a version formats code differently.

### java-version

The version of Java that the code is written in.

- **Value:** a whole number from 8 to 27.
- **Default:** none. The key is required.

Code that needs a newer version is an error:

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 11
```

`Point.java`:

```java
record Point(int x, int y) {}
```

<!-- example: exits 3 -->

```console
$ ferr fmt
Point.java:1:1: error: a record needs Java 16
  |
1 | record Point(int x, int y) {}
  | ^^^^^^

0 files written, 0 already formatted, 1 reported
```

## Files to include and exclude

Both keys take a list of patterns. Each pattern is written like a line of a `.gitignore` file, and
is relative to the folder of the `ferrocup.toml`. A later pattern wins over an earlier one, and `!`
at the start of a pattern takes files back out. Put both keys above the first table.

### include

The files that Ferrocup formats.

- **Value:** a list of patterns.
- **Default:** `["*.java"]`, which is every file whose name ends in `.java`, in any folder.

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21
include = ["src/**/*.java"]
```

`src/app/A.java`:

```java
class A{}
```

`scripts/B.java`:

```java
class B{}
```

<!-- example: exits 2 -->

```console
$ ferr fmt --check
src/app/A.java
1 file would change, 0 already formatted, 0 reported
```

### exclude

Files that `include` matches and that Ferrocup leaves alone, such as generated code.

- **Value:** a list of patterns.
- **Default:** `[]`, which excludes nothing.

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21
exclude = ["generated/"]
```

`A.java`:

```java
class A{}
```

`generated/B.java`:

```java
class B{}
```

<!-- example: exits 2 -->

```console
$ ferr fmt --check
A.java
1 file would change, 0 already formatted, 0 reported
```

## The formatter table

These keys go under `[formatter]`. All of them are optional. The defaults follow the Google Java
Style Guide.

### indent-width

The number of spaces in one indent. A line that continues the one before is indented twice as far.

- **Value:** a whole number from 1 to 16.
- **Default:** `2`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
indent-width = 4
```

`A.java`:

```java
class A {
  void run() {
    stop();
  }
}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`A.java` afterwards:

```java
class A {
    void run() {
        stop();
    }
}
```

### line-width

The longest line. Code and documentation comments that would be longer are broken into several
lines. A few things may still be longer, such as an import, a `//` comment, the content of a text
block or one long word.

- **Value:** a whole number from 1 to 1000. It counts characters, as Unicode code points.
- **Default:** `100`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
line-width = 40
```

`A.java`:

```java
class A {
  int total = firstNumber + secondNumber + thirdNumber;
}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`A.java` afterwards:

```java
class A {
  int total =
      firstNumber
          + secondNumber
          + thirdNumber;
}
```

### line-ending

The line ending that the formatter writes, for every line of a file.

- **Value:** `"lf"`, `"crlf"` or `"cr"`.
- **Default:** `"lf"`, on every system.

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
line-ending = "crlf"
```

If Git changes line endings when it checks files out, as it often does on Windows,
`ferr fmt --check` reports those files. Either turn that off for Java files with a line
`*.java text eol=lf` in `.gitattributes`, or set this key to what Git writes.

### sort-imports

Whether imports are sorted. Static imports come first, then a blank line, then the others.

- **Value:** `true` or `false`.
- **Default:** `true`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
sort-imports = true
```

`A.java`:

```java
import java.util.Map;
import static java.util.Map.entry;
import java.util.List;

class A {
  Map<String, List<String>> all = Map.ofEntries(entry("a", List.of()));
}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`A.java` afterwards:

```java
import static java.util.Map.entry;

import java.util.List;
import java.util.Map;

class A {
  Map<String, List<String>> all = Map.ofEntries(entry("a", List.of()));
}
```

### remove-unused-imports

Whether imports that the file does not use are removed. An import that only a documentation comment
uses, as in `{@link List}`, is kept.

- **Value:** `true` or `false`.
- **Default:** `true`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
remove-unused-imports = true
```

`A.java`:

```java
import java.util.List;
import java.util.Map;

class A {
  List<String> names;
}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`A.java` afterwards:

```java
import java.util.List;

class A {
  List<String> names;
}
```

### reorder-modifiers

Whether modifiers are put in the usual order, such as `public static final`.

- **Value:** `true` or `false`.
- **Default:** `true`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
reorder-modifiers = true
```

`A.java`:

```java
class A {
  final static public int ONE = 1;
}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`A.java` afterwards:

```java
class A {
  public static final int ONE = 1;
}
```

### reflow-long-strings

Whether a string that is too long for its line is split into several, joined with `+`. A string is
split at a space or after a `\n`. When strings are already joined with `+` and one of them is too
long for its line, all of them are filled again. Text blocks are not affected.

- **Value:** `true` or `false`.
- **Default:** `true`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
reflow-long-strings = true
```

`A.java`:

```java
class A {
  String s = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen";
}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`A.java` afterwards:

```java
class A {
  String s =
      "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen"
          + " sixteen seventeen";
}
```

### format-doc-comments

Whether documentation comments are formatted: their text is filled to the line width, and their tags
and lists are laid out. When it is `false`, they are only indented.

- **Value:** `true` or `false`.
- **Default:** `true`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
format-doc-comments = true
```

`A.java`:

```java
/**
 * Counts   things.
 * It starts at zero.
 * @see B
 */
class A {}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`A.java` afterwards:

```java
/**
 * Counts things. It starts at zero.
 *
 * @see B
 */
class A {}
```

### remove-redundant-semicolons

Whether semicolons that do nothing are removed.

- **Value:** `true` or `false`.
- **Default:** `true`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
remove-redundant-semicolons = true
```

`A.java`:

```java
class A {
  int x;
  ;

  void run() {}
  ;
}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`A.java` afterwards:

```java
class A {
  int x;

  void run() {}
}
```

### remove-empty-annotation-parentheses

Whether the empty parentheses of an annotation are removed.

- **Value:** `true` or `false`.
- **Default:** `true`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
remove-empty-annotation-parentheses = true
```

`A.java`:

```java
class A {
  @Override()
  public String toString() {
    return "A";
  }
}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`A.java` afterwards:

```java
class A {
  @Override
  public String toString() {
    return "A";
  }
}
```

### remove-lambda-parameter-parentheses

Whether the parentheses around the only parameter of a lambda are removed, when it has no type.

- **Value:** `true` or `false`.
- **Default:** `true`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
remove-lambda-parameter-parentheses = true
```

`A.java`:

```java
class A {
  Function<String, Integer> size = (text) -> text.length();
}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`A.java` afterwards:

```java
class A {
  Function<String, Integer> size = text -> text.length();
}
```

### sort-module-directives

Whether the directives of a module are sorted by their kind, in `module-info.java`: `requires`,
`exports`, `opens`, `uses`, then `provides`. Those of one kind keep the order you wrote them in.

- **Value:** `true` or `false`.
- **Default:** `true`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
sort-module-directives = true
```

`module-info.java`:

```java
module app {
  exports app.api;
  requires java.sql;
  requires java.net.http;
}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`module-info.java` afterwards:

```java
module app {
  requires java.sql;
  requires java.net.http;

  exports app.api;
}
```

### add-braces

Whether the body of every `if`, `else`, `for`, `while` and `do` gets braces.

- **Value:** `true` or `false`.
- **Default:** `true`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
add-braces = true
```

`A.java`:

```java
class A {
  void run(boolean ready) {
    if (ready) start();
  }
}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`A.java` afterwards:

```java
class A {
  void run(boolean ready) {
    if (ready) {
      start();
    }
  }
}
```

### uppercase-long-suffix

Whether the suffix of a `long` number is written `L`. A small `l` is easily read as a 1.

- **Value:** `true` or `false`.
- **Default:** `true`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
uppercase-long-suffix = true
```

`A.java`:

```java
class A {
  long big = 3000000000l;
}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`A.java` afterwards:

```java
class A {
  long big = 3000000000L;
}
```

### sort-doc-tags

Whether the tags `@param`, `@return`, `@throws` and `@deprecated` of a documentation comment are put
in this order, where the first of them stood. Other tags keep their order: those before the first of
the four stay there, and the rest follow the last. This key does nothing while
[`format-doc-comments`](#format-doc-comments) is `false`.

- **Value:** `true` or `false`.
- **Default:** `true`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
sort-doc-tags = true
```

`A.java`:

```java
class A {
  /**
   * Halves a number.
   *
   * @return the half
   * @param number an even number
   */
  int half(int number) {
    return number / 2;
  }
}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`A.java` afterwards:

```java
class A {
  /**
   * Halves a number.
   *
   * @param number an even number
   * @return the half
   */
  int half(int number) {
    return number / 2;
  }
}
```

### off-marker

The comment that turns formatting off. The code after it stays as you wrote it, up to the comment
that [`on-marker`](#on-marker) sets, or to the end of the file when there is none. Only its line
endings change, to the configured one.

- **Value:** a string. It can't be empty, start or end with a space, or hold a line break or `*/`.
- **Default:** `"@formatter:off"`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21
```

`A.java`:

```java
class A{
  // @formatter:off
  int[] grid = {1,0,
                0,1};
  // @formatter:on
  int  size=2;
}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`A.java` afterwards:

```java
class A {
  // @formatter:off
  int[] grid = {1,0,
                0,1};
  // @formatter:on
  int size = 2;
}
```

The comment must hold the marker and nothing else. Both `//` and `/* */` comments work.

### on-marker

The comment that turns formatting on again. It must differ from [`off-marker`](#off-marker), and the
same rules hold for its value.

- **Value:** a string.
- **Default:** `"@formatter:on"`

`ferrocup.toml`:

```toml
ferrocup-version = "0.0.1"
java-version = 21

[formatter]
off-marker = "format: off"
on-marker = "format: on"
```

`A.java`:

```java
class A{
  // format: off
  int   a;
  // format: on
  int   b;
}
```

```console
$ ferr fmt
1 file written, 0 already formatted, 0 reported
```

`A.java` afterwards:

```java
class A {
  // format: off
  int   a;
  // format: on
  int b;
}
```
