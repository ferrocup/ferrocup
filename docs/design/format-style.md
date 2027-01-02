# Design: the formatter's style

This document is the style of Ferrocup's formatter: what its output looks like, the options that
change it, and every change it makes that is more than layout. The crate `ferrocup_java_format`
applies the style, and milestone 4 of [the roadmap](../roadmap.md#4-formatter) builds it. How the
crate works, with its document model, its printer, its edits and its checks, is in the design
document for the formatter. Where this document disagrees with [the product document](../product.md)
or [the architecture document](../architecture.md), they are right and this one changes.

## What it is for

- **It is the one place that says what the output is.** A layout rule is in the code only if it is
  in this document, with the source it came from.
- **It lists every rewrite beyond layout,** with the reason the rewrite cannot change what the
  program does. A rewrite that is not listed here is not made.
- **It lists every departure from google-java-format,** with its reason.
- **It names the options.** The keys of the `formatter` table are a contract with users, so they are
  decided before the code that reads them. The product document lists them, and this document says
  what each one does.

## Already decided

| What                                                    | Decision                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | Recorded in                                                                                |
| ------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| The promise                                             | An edit of the formatter never changes what the program does. It changes layout: where lines break, how they are indented, and the space between tokens. Beyond layout it applies only safe rewrites, each listed here                                                                                                                                                                                                                                                                                                                                    | [The product document](../product.md#the-formatter)                                        |
| The style                                               | That of the Google Java Style Guide, at commit `c0dac57f2c52b7ddd228d5ffdf4040436f4d8880` of its repository, as google-java-format applies it. The guide comes first, and the tool is run when the guide is not enough                                                                                                                                                                                                                                                                                                                                    | The product document                                                                       |
| The reference tool                                      | google-java-format 2.0.0. It is run to test the output. Its source is never read                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | The product document                                                                       |
| A disagreement                                          | Where the guide and the tool disagree, neither is followed by default. The maintainer is asked, and the answer is written into the style                                                                                                                                                                                                                                                                                                                                                                                                                  | The product document                                                                       |
| The options                                             | The width of an indent, the longest line, the line ending, and whether the formatter sorts imports, removes unused imports, reorders modifiers, reflows long strings and formats documentation comments, whether it removes each of three kinds of token that add nothing, whether it makes each of four rewrites that the guide asks for, with the keys of two more left open, and the text of the two markers                                                                                                                                           | The product document                                                                       |
| Where options live                                      | They are the keys of the `formatter` table of `ferrocup.toml`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | The product document                                                                       |
| The options' keys                                       | `indent-width`, an integer from 1 to 16, default 2. `line-width`, an integer from 1 to 1000, default 100, counted in Unicode code points. `line-ending`, `"lf"`, `"crlf"` or `"cr"`, default `"lf"`. `sort-imports`, `remove-unused-imports`, `reorder-modifiers`, `reflow-long-strings` and `format-doc-comments`, each `true` or `false`, default `true`. `sort-module-directives`, `add-braces`, `uppercase-long-suffix` and `sort-doc-tags`, the same. `off-marker` and `on-marker`, each a string, defaults `"@formatter:off"` and `"@formatter:on"` | [The product document](../product.md#the-formatter)                                        |
| Turning formatting off                                  | A comment whose content is exactly `@formatter:off` starts a region that is left as written, apart from its line endings, which become the configured one. A comment whose content is exactly `@formatter:on` ends it. Ferrocup has no marker of its own. A project can set another text for each marker, with `off-marker` and `on-marker`                                                                                                                                                                                                               | The product document                                                                       |
| Tokens that add nothing                                 | A redundant semicolon, the empty parentheses of an annotation, and the parentheses around a lambda's single parameter are removed, each under an option of its own: `remove-redundant-semicolons`, `remove-empty-annotation-parentheses` and `remove-lambda-parameter-parentheses`. Each defaults to `true`, because google-java-format 2.0.0 makes each of the three removals                                                                                                                                                                            | [The product document](../product.md#the-formatter)                                        |
| The unit of a line                                      | A line's length is counted in Unicode code points, as section 4.4 of the guide says. The tool counts UTF-16 code units, which is a listed departure                                                                                                                                                                                                                                                                                                                                                                                                       | Decided by the maintainer; recorded here                                                   |
| A text block's content                                  | It is moved to the indentation of the code around it as the tool does, with no option, when every line of it starts with the same run of whitespace. Any other block is left as written                                                                                                                                                                                                                                                                                                                                                                   | Decided by the maintainer; recorded here                                                   |
| A long `//` comment                                     | It is never wrapped. The tool wraps one, which is a listed departure                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | Decided by the maintainer; recorded here                                                   |
| What is the formatter's and what is the linter's        | A rule of the guide belongs to the formatter when applying it cannot change what the program does and it can be decided from the syntax tree of one file. A rule that may change the program, or that needs more than one file's tree, belongs to the linter, as a rule with a fix                                                                                                                                                                                                                                                                        | Decided by the maintainer; recorded in [the product document](../product.md#the-formatter) |
| Rewrites the guide asks for                             | Six rules of the guide that the tool applies to no file are rewrites of the formatter, each with an option of its own: special escapes in literals, the order of a module's directives, braces, one variable in a declaration with no C-style arrays, the uppercase `L`, and the order of block tags. Each is a listed departure                                                                                                                                                                                                                          | Decided by the maintainer; recorded here                                                   |
| The modifiers of a `requires` directive                 | They are put in the guide's order, `transitive static`. The tool leaves them as written, which is a listed departure                                                                                                                                                                                                                                                                                                                                                                                                                                      | Decided by the maintainer; recorded here                                                   |
| A comment among the imports                             | No file is refused for one, and a comment on a line of its own moves with the import below it. The tool refuses some such files and moves that comment with the import above it, and both are listed departures                                                                                                                                                                                                                                                                                                                                           | Decided by the maintainer; recorded here                                                   |
| Changes to other comments                               | The changes of whitespace inside a comment that is not a documentation comment have no option                                                                                                                                                                                                                                                                                                                                                                                                                                                             | Decided by the maintainer; recorded here                                                   |
| An import of the file's own package                     | It is removed, as the tool removes it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | Decided by the maintainer; recorded here                                                   |
| An import that changes nothing                          | An import is removed only where removing it cannot change what the program does. `import java.lang.*;` and a wildcard import of the file's own package are removed, as the tool removes them. A single-type import of a class of `java.lang` whose name the file uses is kept, because removing it can change which class the name means. The tool removes it, which is a listed departure                                                                                                                                                                | Decided by the maintainer; recorded here                                                   |
| A wildcard import written out                           | A wildcard import may be rewritten to single-type imports where that cannot change what the program does. What a wildcard import brings in is written in other files, so by the test for what is the formatter's this is a rule of the linter with a fix, and the formatter never does it                                                                                                                                                                                                                                                                 | Decided by the maintainer; recorded here                                                   |
| A long switch label                                     | Its later lines and its guard are at a continuation indent, as section 4.5.2 of the guide asks. The tool puts them at the label's own indentation, which is a listed departure                                                                                                                                                                                                                                                                                                                                                                            | Decided by the maintainer; recorded here                                                   |
| A marker's value                                        | `off-marker` or `on-marker` is refused, as an error of the configuration, when it is empty, starts or ends with whitespace, holds a line terminator or `*/`, or is the same as the other marker's                                                                                                                                                                                                                                                                                                                                                         | Decided by the maintainer; recorded here                                                   |
| The line ending                                         | The formatter writes the one the configuration names: a line feed, a carriage return followed by a line feed, or a carriage return. It never works out which one a file uses                                                                                                                                                                                                                                                                                                                                                                              | The product document                                                                       |
| An escaped line end                                     | A line terminator written as a Unicode escape stays an escape in the file. One that is half escape and half bytes is replaced whole by the configured line ending                                                                                                                                                                                                                                                                                                                                                                                         | The product document, and the architecture document                                        |
| Syntax errors                                           | A file with a syntax error is reported and left as it is, so the style describes only files that parse                                                                                                                                                                                                                                                                                                                                                                                                                                                    | The product document                                                                       |
| What the result uses                                    | Only the file, the Java version and the configuration. No other file is read, so no rule can depend on what a name refers to                                                                                                                                                                                                                                                                                                                                                                                                                              | The product document                                                                       |
| Java versions                                           | Java 8 through the newest release that is generally available. A file is read as one version. Preview features are not supported                                                                                                                                                                                                                                                                                                                                                                                                                          | [The product document](../product.md#java)                                                 |
| The checks                                              | Properties 4, 5 and 6: formatting a formatted file changes nothing; formatting keeps the program and its comments, apart from the rewrites this document lists; the result is the same everywhere                                                                                                                                                                                                                                                                                                                                                         | [The architecture document](../architecture.md#how-correctness-is-shown)                   |
| Outside tools                                           | Run and never read. Pinned to a version, fetched when a check needs them, never committed. The tests of a tool Ferrocup competes with are never fetched                                                                                                                                                                                                                                                                                                                                                                                                   | The architecture document, and [the provenance rules](../agents/provenance.md)             |
| Expected output                                         | Output made by running an upstream tool on an input written for Ferrocup may be committed                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | The provenance rules                                                                       |
| What is decided here                                    | Every departure, and each rewrite beyond layout and why it is safe. The options, the unit a line's length is counted in and the comments that turn formatting off are in the product document                                                                                                                                                                                                                                                                                                                                                             | [The roadmap](../roadmap.md#4-formatter)                                                   |
| Running the tool                                        | It is fetched when the comparison is asked for, and run on a JDK that it supports, which need not be one that the comparison with javac pins. The tool runs only on the JDKs it supports, so the rule that a check runs each version's own JDK cannot hold for it                                                                                                                                                                                                                                                                                         | Decided by the maintainer; recorded here                                                   |
| Comments among the imports                              | A comment after an import on its line moves with that import. A comment on a line of its own moves with the import below it, also across a blank line, which is removed. A comment before the first import that a blank line separates from it stays. A comment inside an import's name stays between the same two tokens. A comment on a line of its own after the last import stays with the declaration below it. No comment stops the sort, but for a documentation comment that would then document something else                                   | Decided by the maintainer; recorded here                                                   |
| A rewrite that makes the text longer or the tree deeper | It is made all the same, also where the result is nested deeper than Ferrocup reads. Only a result of more bytes than a `u32` can count is refused, as the product document says                                                                                                                                                                                                                                                                                                                                                                          | Decided by the maintainer; recorded here                                                   |
| An empty statement alone in a `switch` group            | It is kept. The tool removes it, which is a listed departure                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | Decided by the maintainer; recorded here                                                   |
| Imports at Java 8                                       | They are not sorted when a static import names a type that the file declares, or a member of one                                                                                                                                                                                                                                                                                                                                                                                                                                                          | Decided by the maintainer; recorded here                                                   |
| What a documentation comment documents                  | No rewrite changes it. A rewrite that would is left out                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | Decided by the maintainer; recorded here                                                   |
| An inline tag the JDK does not know                     | The text of an inline tag that the JDK of the file's version does not know is copied as written, at every version                                                                                                                                                                                                                                                                                                                                                                                                                                         | Decided by the maintainer; recorded here                                                   |

## Decisions

### The references, and the order they are used in

| Reference                                                    | What it settles                                | How it is used                                                                                                                                                   |
| ------------------------------------------------------------ | ---------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| The Google Java Style Guide, file `javaguide.md`, at the pin | Layout, wherever it requires one layout        | Cited by section number. Every rule is written in Ferrocup's own words. Its examples are not rules, as its section 1.2 says, so an example alone settles nothing |
| google-java-format 2.0.0                                     | Layout, wherever the guide leaves a choice     | Run on inputs written for Ferrocup. Its output, its command line, its `--help` text and its user documentation are used. Its source and its tests never are      |
| The Java Language Specification, and the JVM Specification   | Whether a rewrite is safe                      | Cited by section number. Never used for layout. Section numbers in this document are those of the Java SE 25 edition                                             |
| The specifications of documentation comments                 | What the text of a documentation comment means | Through the design document for the documentation comment parsers. The formatter keeps a comment's content as those parsers read it                              |

A layout rule is settled in this order:

1. **The guide requires one layout.** That layout is the rule. The tool is run on an input for the
   rule, to show that it agrees.
2. **The guide permits several layouts, or says nothing.** The tool is run, and what it does is the
   rule.
3. **The guide requires one layout and the tool gives another.** This is a disagreement. The work on
   that rule stops, the maintainer is asked, and the answer is written here as the rule. If the
   answer is not what the tool does, it is also a departure.
4. **What the tool does cannot be followed.** That is so when following it would break property 4 or
   5, when the tool refuses a file that Ferrocup must format, or when the product document decides
   otherwise. A departure is proposed to the maintainer.

A guide rule that is not about layout is not a disagreement when the tool leaves the code alone. The
next decision covers those rules.

Each rule under "The layout rules, by area" ends with its source. **(§4.1.2)** names a section of
the guide. **(tool)** marks a rule that rests on the tool's behavior. Only the **(tool)** rules that
"What was consulted" names are confirmed. Each other says what google-java-format 2.0.0 is expected
to do, and is to be confirmed by running it on an input written for the rule. A **(tool)** rule is
not built before it is confirmed, and the test made from that run is then its record. How expected
outputs are made and kept is decided in the design document for the formatter.

**Why:** the product document fixes the order. The marks keep in view which rules have a written
source and which rest on the behavior of one version of one tool, so that a move of the pin shows
what must be run again.

### What the guide asks that the formatter leaves alone

The guide has rules that are met only by adding, removing, moving or renaming tokens. The formatter
applies none of them, unless the rule is one of the rewrites listed below. It lays the code out as
it is written.

| The guide's rule                                                    | Section               |
| ------------------------------------------------------------------- | --------------------- |
| File names, one top-level class in a file, a package declaration    | 2.1, 3.2, 3.4.1       |
| Which characters outside ASCII are written as themselves            | 2.3.3                 |
| No wildcard imports, no module imports, no static import of a class | 3.3.1, 3.3.1.1, 3.3.4 |
| The order of a class's contents, and overloads kept together        | 3.4.2                 |
| Grouping parentheses                                                | 4.7                   |
| A comment on a fall-through, and a `default` label in every switch  | 4.8.4.2, 4.8.4.3      |
| A type-use annotation written right before its type                 | 4.8.5.1               |
| Naming, and programming practices                                   | 5, 6                  |
| The summary fragment, where Javadoc is needed                       | 7.2, 7.3              |

**Why:** the style is the guide's as google-java-format applies it, and the tool applies none of
these. Run on inputs that break them, apart from module imports, naming and programming practices,
google-java-format 2.0.0 changed no token and moved no block tag. Several of them need judgement, or
the meaning of a name, which the formatter does not have, and a change of tokens is made only when
it is a rewrite this document lists as safe. The maintainer decided the test that sorts these rules:
a rule is the formatter's when applying it cannot change what the program does and it can be decided
from the syntax tree of one file, and it is the linter's otherwise, as a rule with a fix where one
can be written. Sorted by that test:

| The guide's rule                                                                                                       | Can applying it change the program?                                                                     | Is one file's tree enough?                                                | By the test         |
| ---------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------- | ------------------- |
| File names, one top-level class in a file, a package declaration                                                       | No                                                                                                      | No: the fix renames, moves or splits a file                               | Linter              |
| A special escape in place of an octal or a Unicode one, and an escape for whitespace other than a space (2.3.1, 2.3.2) | No: the literal has the same value                                                                      | Yes                                                                       | Formatter           |
| Which characters outside ASCII are written as themselves (2.3.3)                                                       | No                                                                                                      | The guide leaves it to judgement                                          | Neither             |
| No wildcard imports, no module imports, no static import of a class                                                    | No                                                                                                      | No: what such an import brings in is written in other files               | Linter              |
| The order of a class's contents, and overloads kept together                                                           | Yes: fields and initializers run in the order written, and the order of methods can be read at run time | Yes                                                                       | Linter              |
| The order of a module's directives                                                                                     | No                                                                                                      | Yes                                                                       | Formatter           |
| Braces on every `if`, `else`, `for`, `do` and `while`                                                                  | No                                                                                                      | Yes                                                                       | Formatter           |
| Grouping parentheses                                                                                                   | No                                                                                                      | The guide leaves it to the author and the reviewer                        | Neither             |
| One variable in a declaration, and no C-style array declarations                                                       | No                                                                                                      | Yes                                                                       | Formatter           |
| A comment on a fall-through                                                                                            | No                                                                                                      | Yes, but the comment's words are the author's                             | Linter, with no fix |
| A `default` label in every switch                                                                                      | Yes: it changes which paths the compiler sees                                                           | Yes                                                                       | Linter              |
| A type-use annotation written right before its type                                                                    | No                                                                                                      | No: whether an annotation is a type-use one is written in its declaration | Linter              |
| The uppercase `L` on a `long` literal                                                                                  | No                                                                                                      | Yes                                                                       | Formatter           |
| Naming                                                                                                                 | A rename reaches every file that uses the name                                                          | No                                                                        | Linter              |
| Programming practices                                                                                                  | Yes                                                                                                     | Some need types                                                           | Linter              |
| The order of block tags                                                                                                | No                                                                                                      | Yes                                                                       | Formatter           |
| The summary fragment, and where Javadoc is needed                                                                      | No                                                                                                      | The words are the author's                                                | Linter, with no fix |

This sorting is a first pass, and each row is settled when its rule is designed. The six rows that
the test gives to the formatter are rewrites of it, as the maintainer decided. They are not in the
first table above, and "Rewrites the guide asks for" describes them.

### The options

The maintainer chose the keys below for the `formatter` table, with these values and defaults. Every
key may be left out. The defaults give the style of google-java-format, apart from the four rewrites
with a key that the guide asks for and the tool does not make, which are on.

| Key                                   | Values                     | Default            | What it sets                                                                          |
| ------------------------------------- | -------------------------- | ------------------ | ------------------------------------------------------------------------------------- |
| `indent-width`                        | An integer from 1 to 16    | `2`                | The number of spaces in one indent                                                    |
| `line-width`                          | An integer from 1 to 1000  | `100`              | The longest line, in the unit decided below                                           |
| `line-ending`                         | `"lf"`, `"crlf"` or `"cr"` | `"lf"`             | The line ending the formatter writes                                                  |
| `sort-imports`                        | `true` or `false`          | `true`             | Whether imports are put in order                                                      |
| `remove-unused-imports`               | `true` or `false`          | `true`             | Whether imports that add nothing are removed                                          |
| `reorder-modifiers`                   | `true` or `false`          | `true`             | Whether a declaration's modifiers are put in the guide's order                        |
| `reflow-long-strings`                 | `true` or `false`          | `true`             | Whether a string literal that is too long is split, and split strings are joined      |
| `format-doc-comments`                 | `true` or `false`          | `true`             | Whether documentation comments are filled and laid out                                |
| `remove-redundant-semicolons`         | `true` or `false`          | `true`             | Whether a semicolon that adds nothing is removed                                      |
| `remove-empty-annotation-parentheses` | `true` or `false`          | `true`             | Whether an annotation's empty parentheses are removed                                 |
| `remove-lambda-parameter-parentheses` | `true` or `false`          | `true`             | Whether the parentheses around a lambda's single parameter are removed                |
| `sort-module-directives`              | `true` or `false`          | `true`             | Whether a module's directives are put in the guide's order                            |
| `add-braces`                          | `true` or `false`          | `true`             | Whether braces are put around the body of every `if`, `else`, `for`, `do` and `while` |
| `uppercase-long-suffix`               | `true` or `false`          | `true`             | Whether the suffix of a `long` literal is written `L`                                 |
| `sort-doc-tags`                       | `true` or `false`          | `true`             | Whether the block tags of a documentation comment are put in the guide's order        |
| `off-marker`                          | A string                   | `"@formatter:off"` | The content of the comment that turns formatting off                                  |
| `on-marker`                           | A string                   | `"@formatter:on"`  | The content of the comment that turns it on again                                     |

```toml
[formatter]
indent-width = 4
line-width = 120
line-ending = "crlf"
reflow-long-strings = false
```

- **The names are written with hyphens,** as every key of `ferrocup.toml` is.
- **Each name says what is set,** with the verb the product document uses for it. No name has "skip"
  or "no" in it, so `false` always means that the formatter does less.
- **Indentation is spaces.** The guide forbids tabs for indentation (§2.3.1), and the product
  document names the width of an indent as the option, not its character.
- **The bounds catch a mistake.** `indent-width = 0` or `line-width = 100000` is far more likely a
  slip than a wish, and each is reported as an error of the configuration. The lower bound of
  `line-width` is 1 because the printer never fails: a line that cannot be made to fit goes over.
  The upper bound of 1000 also keeps a joined string far below the longest constant a class file can
  hold (section 4.4.7 of the JVM Specification).
- **`"lf"` is the default** because the product document forbids working out a file's line ending,
  and a default that depends on the platform would break its promise of the same result on every
  platform. A project that keeps its files with another line ending names it.
- **When an option is `false`, the formatter does not make that rewrite at all.** With
  `sort-imports = false` the imports stay in the order written, each still on a line of its own, and
  an unused one is still removed where it stands if `remove-unused-imports` is `true`. With
  `format-doc-comments = false` a documentation comment is laid out as any other block comment or
  line comment. Its references still count as uses of an import.

The `--help` text of google-java-format 2.0.0 lists an option that turns off each of the five
rewrites, `--aosp` for an indent of 4, `--max-line-length` for the longest line, and
`--cleanup=false`, which turns the three removals off together. So the tool can be the reference at
any `line-width`, at an `indent-width` of 2, and with the three removals all on or all off. With
`--aosp` it also puts the imports in another order, in more groups with a blank line between them,
as a run for this document showed. So at an `indent-width` of 4 it is the reference only with the
sorting of imports turned off on both sides. It makes none of the six rewrites that the guide asks
for, so it is the reference only with each of them that has a key turned off. At any other value,
the style is this document's rules with the numbers changed, and properties 4 and 5 are its checks.

The three removals default to `true`, because the tool makes each of them unless it is told not to.

The six rewrites that the guide asks for each get a key of the same kind, `true` or `false`. The
maintainer decided four of them, each with the default `true`, because the guide comes first and
asks for each: `sort-module-directives`, `add-braces`, `uppercase-long-suffix` and `sort-doc-tags`.
The keys of the other two, the special escapes in literals and one variable in a declaration, are
left for later, and the roadmap lists both rewrites among what comes after its milestones. Neither
of the two is built before its key is decided.

**Why:** the product document lists these options and no others. One flat table of keys is easier to
read, and to print from `ferr config`, than nested tables. The alternative of two keys for
indentation, one for a block and one for a continuation line, is not what the product document lists
and has no reference to test against.

### How the width of an indent scales the style

The guide gives two indents: +2 for a block (§4.2) and at least +4 for a continuation line (§4.5.2).
The style writes every indent of code in those two units:

- **A block indent** is `indent-width` spaces.
- **A continuation indent** is twice `indent-width` spaces.
- **No other number in a code rule changes** with the option. A rule that counts columns of content,
  such as one that fills short items, keeps its number.
- **Inside a documentation comment nothing scales.** The indents there are the guide's own for
  Javadoc (§7.1.3), and in a Markdown comment a deeper indent would turn text into a code block.

With `indent-width = 4` the indents are those of the tool's style for the Android Open Source
Project, which it offers as a command-line option. Run with that option on an input written for this
document, google-java-format 2.0.0 gave a block indent of 4 and a continuation indent of 8, and left
the indents inside a documentation comment as they were. That option also changes the order of the
imports, which `indent-width` does not, as "The options" says.

**Why:** the guide ties the two indents together, and one number that sets both keeps the style
recognizable at any width.

### The unit a line's length is counted in

A line's length is the number of Unicode code points in it, from its first character to the last one
before the line ending. Indentation and comment markers count. A tab inside a comment or a literal
counts as one. A Unicode escape counts as the characters written, not as the one it stands for.
Display width is not used: a wide character and a combining character each count as one.

The limit applies to code and to documentation comments. A line may still go over it, and the
formatter never fails because of that. These lines go over: a package declaration or an import,
which are never wrapped (§3.2, §3.3.2); the content of a text block (§4.8.9); a single token longer
than the room left; a word of a documentation comment that is longer than the room left (§4.4,
exception 1); and text that is copied as written.

**Why:** section 4.4 of the guide defines the limit in these words: a character is any Unicode code
point, whatever its display width. The count does not depend on an encoding, and Ferrocup's text is
UTF-8, where a code point is cheap to count.

The tool counts UTF-16 code units instead, so that a character outside the Basic Multilingual Plane
counts as two. Run on lines with ten such characters in a string or in a comment, google-java-format
2.0.0 kept a line of 90 code points and broke one of 91. A wide character and a combining mark
inside the plane each counted as one. So the guide and the tool disagree. The maintainer decided
that the unit is code points, and the tool's count is a listed departure. The tool also refuses a
file in which a name holds a character outside the plane, which javac accepts.

### The rewrites beyond layout

Layout is the whitespace between tokens. Every other change is a rewrite, and these are all of them.
"Safe" means that the compilation unit has the same meaning under the Java Language Specification
before and after. A rewrite may turn a file that javac rejects into one that it accepts, such as by
removing an import of a class that does not exist. That is not a change to what a program does.

| Rewrite                                              | Turned off by                                 | What changes                                                                                                                                           |
| ---------------------------------------------------- | --------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Sorting imports                                      | `sort-imports = false`                        | The order of the import declarations                                                                                                                   |
| Removing unused imports                              | `remove-unused-imports = false`               | Import declarations are removed                                                                                                                        |
| Reordering modifiers                                 | `reorder-modifiers = false`                   | The order of a declaration's keyword modifiers                                                                                                         |
| Reflowing long strings                               | `reflow-long-strings = false`                 | String literals are split and joined around `+`                                                                                                        |
| Formatting documentation comments                    | `format-doc-comments = false`                 | The text of a documentation comment                                                                                                                    |
| Removing a redundant semicolon                       | `remove-redundant-semicolons = false`         | A `;` token is removed                                                                                                                                 |
| Removing an annotation's empty parentheses           | `remove-empty-annotation-parentheses = false` | A `(` and a `)` token are removed                                                                                                                      |
| Removing the parentheses around one lambda parameter | `remove-lambda-parameter-parentheses = false` | A `(` and a `)` token are removed                                                                                                                      |
| Sorting a module's directives                        | `sort-module-directives = false`              | The order of a module's directives                                                                                                                     |
| Adding braces                                        | `add-braces = false`                          | A `{` and a `}` token are added                                                                                                                        |
| Writing the uppercase `L`                            | `uppercase-long-suffix = false`               | The suffix of a `long` literal                                                                                                                         |
| Sorting block tags                                   | `sort-doc-tags = false`                       | The order of a documentation comment's block tags                                                                                                      |
| Writing special escapes                              | A key not yet named                           | An escape, or a whitespace character, inside a string or character literal                                                                             |
| Splitting declarations                               | A key not yet named                           | Declarations are added, and brackets move to the type                                                                                                  |
| Moving the content of a text block                   | Nothing                                       | The whitespace that starts and ends each line of a text block. A closing delimiter that ends a line of content moves to a line of its own, after a `\` |
| Writing the configured line ending                   | Nothing                                       | Line endings inside comments and text blocks                                                                                                           |
| Re-indenting a comment                               | Nothing                                       | Whitespace at the start and end of a comment's lines                                                                                                   |
| Putting a space after `//`                           | Nothing                                       | One space inside a line comment                                                                                                                        |
| Cutting a long `//` comment                          | Nothing                                       | One comment on a line of its own becomes several                                                                                                       |
| Writing `/* name= */`                                | Nothing                                       | Whitespace inside a block comment                                                                                                                      |

A rewrite is made only where everything it would touch is outside every region that has formatting
turned off. Writing the configured line ending is the one exception: it reaches into a region, as
the maintainer decided.

**No rewrite changes which declaration a documentation comment documents.** The maintainer decided
this. javac marks a declaration as deprecated from the text of its documentation comment, so a
comment that comes to document another declaration changes that one's class file. Where removing a
semicolon, removing an import or sorting the imports would do that, that rewrite is left out: the
semicolon or the import stays, or the imports keep their order. The same holds where a declaration
would lose its comment. Compiled before and after, on JDK 8, 11, 17, 21 and 27, each of these marked
a declaration that was not marked before:

- `/** @deprecated */ ; int x;` with the semicolon removed;
- `/** @deprecated */ import java.util.List;` before a class, with the import removed;
- `import java.util.Map; /** @deprecated */`, then `import java.util.List;`, then a class, with the
  two imports sorted.

**The JDK's documentation tools can read another comment than javac does.** For the first
declaration of a file, javac takes `@deprecated` from the comments right before it, as was seen on
JDK 8, 11, 17, 20, 21, 23, 25 and 27. The documentation tools read its text there too while a
package declaration or an import is above it. When neither is, those of JDK 21 to 27 read the
comment before the first token of the file, also when that token is a `;`. Those of JDK 8 to 20
still read the one before the declaration. This was seen on each JDK from 8 to 27 through
`DocTrees`, and on the pages that the `javadoc` of seven of them wrote:

| File                                 | JDK 8 to 20 | JDK 21 to 27 |
| ------------------------------------ | ----------- | ------------ |
| `import b.B; /** d */ ; class A { }` | None        | None         |
| `/** d */ ; class A { }`             | None        | `d`          |
| `import b.B; ; /** d */ class A { }` | `d`         | `d`          |
| `; /** d */ class A { }`             | `d`         | None         |

So two rewrites are left out in a file with no package declaration:

- **Removing the imports,** when none would stay and the first token would then be a `;`, if a
  documentation comment is before that `;` or right before the first declaration. All the imports
  are then left as written.
- **Removing the `;` that is the first token** of a file with no import, if a documentation comment
  is between it and the next token that stays.

Both hold at every Java version, because a newer JDK can read the files of an older one. A `///` is
the exception: it counts in files for Java 23 and later only, because before that it is a `//`
comment, as the maintainer decided. A field or a method outside every class is treated as a class
is. The JDK does give one without modifiers its own comment after such a `;`, so there the `;` could
go. The maintainer decided all of this.

**A rewrite is made even where it makes the text longer or the tree deeper,** as the maintainer
decided. Braces and the splitting of a string each add a level to the tree. A file nested close to
the limit can then come out nested deeper than the parser reads. Ferrocup writes that result, and
the next run reports the file as nested too deeply and leaves it as it is. One limit stands: a
result of more bytes than a `u32` can count is not written, and the file is reported.

The rewrites of program tokens were also tried against javac for this document. One file was written
twice, before and after these rewrites: imports sorted, unused and repeated imports removed,
modifiers reordered, strings split in seven of the positions that "Reflowing long strings" allows,
and a text block moved to another indent. Compiled without debug information, the two gave the same
class files, byte for byte, with javac 27.0.1.1 and, without the text block, with the javac of
JDK 8.

#### Sorting imports

The import declarations are put in the order that "The file" gives below.

**Why it is safe:** an import declaration is in scope over the whole compilation unit (section 6.3
of the Java Language Specification), and neither that scope nor the shadowing rules (section 6.4.1)
depend on the order the declarations are written in.

**Except on javac 8, in one case.** This file compiled with javac 1.8.0_502 as it is written, and
failed with its two imports in the other order, because the class `B` was then not found:

```java
package p;

import q.B;
import static p.D.In.*;

public class D {
  static class In extends B {
    static int X = 1;
  }

  int y = X;
}
```

The javac of JDK 11, 17, 21 and 27 took both orders. So, as the maintainer decided, the imports of a
file read as Java 8 are not sorted when a static import names a type that the file declares, or a
member of one. That is decided from the file alone: the name starts with the file's package and one
of its top-level types. Unused imports are still removed, but for those named below.

The javac of JDK 9.0.7.1, 10.0.2 and 11.0.32 took every order of the files tried when the rewrite
was built. The javac of 1.8.0_514 failed on more than the maintainer had decided about. As soon as
an import names a member of a type, it reads what that type extends, and when that leads back to the
file, it knows only the imports above that one. So `import p.F.In.*;` and `import p.F.In.M;`, in the
file that declares `F`, can fail like a static import. So can each of the three when the type is in
another file, and extends a type of this one. When the class that is not found is in the file's own
package too, there may be no error, and the name may come to mean that class.

So at Java 8, the imports are also not sorted when that would change which imports are above one
that may be of a member of a type: a static import, an import of what the file declares, or one with
a word before its last `.` that does not start with a lowercase ASCII letter. One file does not show
whether a word names a type or a package, and the guide's names for packages are all lowercase
(§5.2.1). So a type whose name starts with a lowercase letter, in another file, is still missed.

Removing such an import does the same, because the type is then read later, with more of the file
known: with `import q.H.Unused;` above `import r.C;`, and `H` extending a type of the file, removing
the first changed which class `C` named. It needs no other import, because javac 8 reads such a type
before it knows what the class inherits. So at Java 8 an unused import of that kind always stays.
With `import p.G.X;` as the only import of `class F extends Base`, where `G` extends `F.M`, `M`
extends `B`, and both the package and `Base` have a `B`, removing it made `M` extend `Base.B` in the
place of `p.B`, with no error.

A comment in the import section is never dropped. Run on inputs written for this document,
google-java-format 2.0.0 did this with one:

- a `//` comment after an import on its line moves with that import;
- a `//` comment on a line of its own between two imports moves with the import above it;
- a comment before the first import, or after the last, stays where it is;
- a block comment after an import or between two, a comment that follows a blank line among the
  imports, and a comment inside an import's name each make the tool refuse the file.

Ferrocup refuses no file for a comment. A comment on a line of its own moves with the import below
it, because the design document for comments has such a comment belong to what follows it. The
maintainer decided both, and each is a listed departure.

Those two decisions leave some comments open, and the maintainer decided these as well:

- a comment after an import on its line moves with that import, whether it is a `//` comment or a
  block comment. A documentation comment there that documents the declaration after the imports is
  not such a comment: it belongs to that declaration, and stays before it;
- a comment on a line of its own moves with the import below it even when a blank line stands
  between the two, and that blank line is removed like any other among the imports;
- a comment before the first import that a blank line separates from it is the one exception. It is
  not part of the import section, and it stays where it is, so that a comment at the head of a file
  with no package declaration is never carried down among the imports;
- a comment inside an import's name stays between the same two tokens and moves with the import;
- a comment on a line of its own after the last import belongs to the declaration below it, and
  stays there.

What those leave open is decided so:

- a documentation comment after an import on its line goes with the import below it, on a line of
  its own, or stays before the declaration when no import is below;
- a documentation comment before the first import stays where it is, with what is above it. The
  layout removes the empty line after such a comment, so nothing else would keep one at the head of
  the file from being carried down once another import is added;
- a `///` comment that documents nothing goes where a `//` comment goes, with two exceptions. From
  Java 23, one after an import on its line would document the declaration after the imports if that
  import became the last, unless that has a documentation comment of its own, or no declaration is
  there. All the imports are then left as written. So are they, from Java 23, when a `///` is
  between the last import and a `;` that stays;
- a `;` that is a declaration of its own among the imports, and that stays, goes with none of them.
  Neither does whitespace that is written as a Unicode escape, among the imports, right before them
  or right after them. The imports are then left as written: nothing is sorted and nothing is
  removed. What is after the imports would otherwise come to stand beside an escape before them, and
  a run of `///` lines is only re-indented there. Such a `;` stays while
  `remove-redundant-semicolons` is off, and where "Further rewrites the tool makes" says so. One
  that is removed is not in the way, and the imports are sorted in the same run.

No comment stops the imports from being sorted, but for a documentation comment that would then
document something else, as above, and for the two kinds of `///` comment there. When that comment
would come to do so because no import that stays is below it, all the imports are left as written.
So are they where a `;` would come to be the first token of the file, as "The rewrites beyond
layout" says.

The comments of an import that is removed, on its line or above it, go with the import before it
that stays, after that one's own comments, and move with it. With no such import they stay before
all the imports. The maintainer decided this, to follow the tool. Two things differ from it:

- where a documentation comment is among them, they go with the import after them, or stay after all
  the imports, because one that moves to the end of the imports could come to document what follows;
- where the import they go with is the last of its group, an empty line is before them. Before
  another group, the tool has the empty line after them, and a second run would give them to the
  first import of that group. This follows from `import-comment-below`.

With `sort-imports` off, such a comment stays where it is.

#### Removing unused imports

Four kinds of import declaration are removed:

- **An unused one.** A single-type import or a single-static import is unused when its simple name
  is used nowhere in the file. A use is an identifier with that name, after Unicode escapes are
  translated, anywhere outside the import declarations, unless the identifier is the name being
  declared by a declaration, a label, the name after `::`, or a name after a `.`. A use is also the
  first name of a reference in a documentation comment, such as the class in a `@see`, a `@throws`
  or a `{@link}`, and in a Markdown comment a reference link. So is each type among a reference's
  parameter types, such as `Foo` in `{@link #m(Foo)}`, because the documentation tool needs the
  import to find it. google-java-format 2.0.0 keeps an import that only such a type names, and one
  that only a reference link of a Markdown comment names. It removes one named only by a plain word
  of a comment, by `{@code}` or by `<code>`. It also removes one whose name stands only where the
  four exceptions say: run on an input written for this document, it removed an import named only by
  a declared name, by a label, by the name after `::` or by a name after a `.`.

  From Java 23, each word of a `///` line counts, also of one that documents nothing. Before Java 23
  such a line is a `//` comment, and no word of it is a use, which the maintainer decided.

  In a file for Java 8, an import also stays when a reference has its full name, as
  `{@link q.Store}` has that of `import q.Store;`, because the documentation tool of JDK 8 finds the
  type only with an import. A static import stays as well, as `import static q.Store.open;` does for
  `{@link q.Store#open}`. Any import of the package is enough for it, but only that one counts.
  Every static import that nothing uses stays there too, as "Sorting imports" says. A reference in
  an HTML comment keeps no import, though JDK 8 warns when it cannot find its type. The page is the
  same.

  Where the references of a comment do not say all that it can name, each word counts as a use. That
  is so in a comment with something wrong in it other than a `<` or an `&` that is text; in a
  `{@snippet}`, whose code can name a type in a comment; in an `{@inheritDoc}`; and in a tag that is
  not one of the standard doclet's at the file's version. A project for an older release may use a
  newer documentation tool, which finds references where the older one has text. So each word also
  counts before Java 17 in an inline tag with another one in it, before Java 24 in a `@spec`, and in
  a comment with a doctype before Java 10, with a CDATA section before Java 20, or before Java 9
  with a `-` and a `=` when something in the comment is wrong, because an attribute such as
  `data-x="a"` may be what is wrong. Moving a comment can change what it says when white space of
  Unicode or a control character is where a line could start with it, so each word counts there too.
  A known limit is left for comments that nobody would write, whose import goes though a newer JDK
  finds a reference: one with a `-` right after the name of a block tag, as in `@since-@see B`, and
  before Java 21 an `{@index}` whose text has a brace or a quote that is not closed on its line.
  `{@code}` and `{@literal}` have no references at any version. A Markdown comment is not read for
  its references yet, so each of its words is a use.

- **A repeated one.** An import declaration that is the same as an earlier one, of any kind, a
  module import included.
- **One of the file's own package (tool).** A single-type import of a top-level type of the package
  the file declares.
- **A wildcard import that adds nothing (tool).** `import java.lang.*;`, and a wildcard import of
  the package the file declares.

No other wildcard import and no module import is removed for being unused, and no import is ever
added or widened. Writing a wildcard import out as single-type imports is safe only where it does
not change what any name means, and that takes the files the import names. So it is left to a rule
of the linter, as the sorting above says of wildcard imports.

**Why it is safe:**

- **Unused.** A single-type import only gives a meaning to its simple name (section 7.5.1), and a
  single-static import to the simple name of its member (section 7.5.3). When that name is never
  looked up, no name in the file changes its meaning, but for the fault of javac 8 that "Sorting
  imports" describes. The four exceptions are names that are never looked up in the scope of an
  import: a declared name, a label (section 14.7), and the names after `::` and `.`, which are found
  in what stands to their left (sections 6.5.2 and 15.13). Counting a use that is not one only keeps
  an import, so the count errs on that side. A reference in a documentation comment is counted
  because the documentation tool reads imports to resolve it.
- **Repeated.** A repeated single-type or single-static import is ignored (sections 7.5.1 and
  7.5.3), and a repeated import on demand is redundant (section 7.5.2). So is a repeated module
  import (section 7.5.5). The javac of JDK 25.0.1 and of 27.0.1.1 each gave the same class file with
  and without the repeat, in six arrangements written for this document, and no warning for a
  repeat.
- **Own package.** The type is in scope in every compilation unit of its package, and shadows what
  an import on demand brings in (section 6.4.1), just as the single-type import did. The removal
  would be unsafe only if a class and a package could have the same name, so that the import named a
  member of the class. Section 7.1 forbids that, and javac 27.0.1.1 rejected both arrangements of it
  that were tried for this document.
- **A wildcard that adds nothing.** Every compilation unit imports `java.lang` on demand already
  (section 7.3), and an import on demand that names `java.lang` or the file's own package is ignored
  (section 7.5.2). The types of the file's own package are in scope without it (section 6.3). javac
  27.0.1.1 gave the same class file for one file with and without both imports, in a package that
  declares classes with the names of classes of `java.lang` and of another package imported on
  demand, with the imports in either order. From another package, a use of such a name was the same
  error with and without `import java.lang.*;`. With a module import in the file as well, the javac
  of JDK 25.0.1 and of 27.0.1.1 each gave the same class file with and without the wildcard import
  of the file's own package, where that package declares a class with the name of one that the
  module brings in.

**Left out, because it cannot be shown to be safe from one file:** removing a single-type import of
a class of `java.lang`. A package may declare a class with the name of a `java.lang` class, in
another file, and the single-type import is what hides it. In a test for this document, with a class
`p.String` in the package, removing `import java.lang.String;` from another file of `p` changed
which class `String` named. The tool removes such an import. The maintainer decided that the
formatter does nothing that changes what the program does, so Ferrocup keeps it, which is a listed
departure.

#### Reordering modifiers

The keyword modifiers of a declaration are put in the order of section 4.8.7 of the guide: `public`,
`protected`, `private`, `abstract`, `default`, `static`, `final`, `sealed`, `non-sealed`,
`transient`, `volatile`, `synchronized`, `native`, `strictfp`. The modifiers of a `requires`
directive are put in the order `transitive`, `static` (§4.8.7). google-java-format 2.0.0 leaves
those two as written. The maintainer decided that Ferrocup follows the guide, which is a listed
departure. Only keywords that stand next to each other are reordered: an annotation between two
keywords stays where it is, and the keywords on each side of it are ordered apart (tool). A comment
among the keywords keeps its place and the keywords change places around it, as google-java-format
2.0.0 does: `static /* c */ public` becomes `public /* c */ static`. So a comment before the first
keyword stays before it and no other comment gets there. That matters because javac takes
`@deprecated` only from a comment before the first modifier, and a comment that crossed that place
could change the class file.

The guide has `final` before `sealed` and `non-sealed`, and the tool has it after them. No class can
have both (section 8.1.1.2), so only a file that javac refuses shows it. Ferrocup follows the guide,
which is a listed departure.

A list stays as written when javac's parser would not read its keywords in each order. These are the
lists that hold:

- a modifier other than `abstract`, `final` and `strictfp` on a class in a block. Section 14.3
  forbids each, but the javac of Java 16 and later compiles `final static class A {}` there, and
  refuses `static final class A {}`. So sorting it would break a program that compiles;
- a second modifier on a variable in a block;
- `sealed` or `non-sealed` on anything but a class or an interface, or beside a modifier that no
  class has.

The tool refuses most files with one of these. It sorts `sealed static enum A {}` in a class, and
`final volatile transient int a = 1;` in a block, both of which javac refuses.

**Why it is safe:** the Java Language Specification gives the order of modifiers no meaning. For the
modifiers of a class, a field, a method, a constructor, an interface and a field of an interface it
calls one order customary and not required (sections 8.1.1, 8.3.1, 8.4.3, 8.8.3, 9.1.1 and 9.3). For
a method of an interface, section 9.4 lists the modifiers and says nothing of their order. For
`requires`, section 7.7.1 gives each of the two modifiers a meaning of its own, and gives their
order none. A class file records modifiers as a set of flags (sections 4.1, 4.5 and 4.6 of the JVM
Specification).

#### Reflowing long strings

A string literal that does not fit on its line is split into shorter literals joined by `+` (tool).
Ferrocup makes the rewrite only inside these limits:

- **Only string literals.** A text block and a character literal are never split or joined.
- **Only where `+` already binds, or anything may stand.** A literal is split only when it is an
  operand of a `+` expression, or when nothing binds it more tightly than `+` would: it is a whole
  argument, initializer, element, returned value or parenthesized expression, or an operand of an
  operator of lower precedence than `+`. It is never split when it is the receiver of a call, a
  field access or a method reference, the array of an array access, or the operand of a cast or of
  an operator of higher precedence. No parentheses are added to make room for a split.
- **Only neighbors are joined.** Two literals are joined only when they are next to each other in
  one chain of `+` with no parenthesis between them.
- **Never across an escape.** A split never falls inside an escape sequence or a Unicode escape. Two
  literals are not joined when the first ends with an octal escape that the start of the second
  would make longer (section 3.10.7). Nor are they when the first ends with a backslash character
  and the second starts with `u`, because the join could make a Unicode escape that neither had. The
  backslash may itself be the second half of an escape, one of its halves written as a Unicode
  escape. javac 8, 11, 17, 21 and 27 each gave a joined string of that form another value. Two
  halves of a surrogate pair, each written as a Unicode escape in a literal of its own, stay there.
  Nor does a literal start or end after the first half, written so, or after escaped backslashes
  that follow it, when a backslash is next, unless one does in the file. javac 17, 21 and 27 were
  seen to read two backslashes and a `u` there as a Unicode escape, against section 3.3, so a join
  there gave another string or an error.
- **A join never makes a literal longer than its line.** Two literals with no place to cut at where
  they meet stay apart when they do not fit on a line together. The tool joins them in some cases,
  which is a listed departure.

Inside them, these are the rules:

- **Strings change only when a line of them is too long** once the code is laid out, the code that
  follows on that line included. Literals that each fit on their line stay as they are, also when
  they would fit as one, such as `"a " + "b"` (tool).
- **Then the whole run of neighbors is filled again,** and not only the piece that is too long, so
  breaks that were made by hand are lost (tool). A comment between two literals, or another operand,
  ends the run.
- **A literal is cut before white space,** which starts the next piece, also before one that is
  written as `\t`, and after each `\n` or `\r`, though more would fit on the line (tool). Several of
  those in a row stay together when they are in one literal. Where two literals meet is a place to
  cut too, when the second starts with white space, has no place to cut at or end of a line in it,
  or follows an empty one. The first word of any other stays with the word before it, while the two
  fit on a line. After a `\n` or `\r` the line ends there also when the next literal starts with one
  (tool). Nothing else is a place to cut, and neither is white space that is written as a Unicode
  escape or as another escape sequence (tool). So a text without white space stays too long, and
  what is before it is still cut off, unless that is four columns or less (tool).
- **A run that stays too long is filled until it settles.** A word that is longer than the line
  leaves a line too long, and a second run would fill the same strings again, with other literals
  meeting. So they are filled again at once, until nothing changes.
- **A piece takes as much as fits.** The last leaves room for the code that follows it on its line.
  A comment after the strings does not count for that, and neither does what follows such a comment,
  so that no string is cut for the sake of a comment. That is a listed departure.
- **The pieces are laid out as a sum is,** each on a line of its own, with the later ones at the
  usual indentation of a `+` (tool, on its second run). They are never filled as other short
  operands are, because a line has to end after each `\n`. That is a listed departure.
- **A string of at most seven columns is never cut and never joined,** however narrow its line is,
  because short arguments and operands are laid out in another way.

**Why it is safe:** the value of `"a" + "b"` is the characters of the first followed by the
characters of the second (section 15.18.1). Two literals joined by `+` are a constant expression, so
they are also the same object as the single literal, and may stand wherever a constant is required,
such as in an annotation or a `case` label (sections 15.29 and 3.10.5). In a chain with other
operands, the operand before a literal has already been made into a string by the time the next
literal is added, because `+` groups to the left and one of its operands is a string. So adding two
pieces one after the other gives the same string as adding the whole. The limits above are what keep
the pieces in the same chain of `+`, so that nothing else is regrouped.

#### Formatting documentation comments

A documentation comment is filled to the longest line and laid out as "Documentation comments"
describes below. This changes the comment's whitespace and line breaks, and the few markers that the
rules below name, such as the `<p>` that starts a paragraph.

**Why it is safe:** comments are not tokens (sections 3.5 and 3.7), so the program cannot change
unless the comment ends somewhere else. No rule writes `*/` inside a comment that did not have it
there. If one did, the comment would end early, the tokens after it would differ, and the check of
property 5 would fail.

One part of a documentation comment does reach the compiler: javac marks a declaration as deprecated
in its class file (section 4.7.15 of the JVM Specification) from the text of its documentation
comment. Run on JDK 8, 11, 17, 21 and 23 to 27, on inputs written for this document, javac gave the
same answers at every version:

- **A line marks the declaration** when its first text, after whitespace and any run of `*`, is
  `@deprecated` followed by whitespace or by the end of the line. The line straight after `/**`
  counts. So does a line inside `{@code}`, where the documentation tool sees no block tag, and a
  line inside `<pre>`.
- **A tab or a form feed right after the word hides it before Java 21** when an annotation processor
  runs, and only then. So a comment of an earlier version with text after such a character is only
  re-indented. One at the end of a line is taken away, as at the end of any line of a comment, and
  that processor then sees the word.
- **Nothing else does:** not the word in the middle of a line, not `@deprecated` with another
  character straight after it, such as `.`, `:` or `}`, not `@Deprecated`, and not the word after a
  `*` or a `-` that is itself set off by a space.
- **Only a comment before the declaration's first modifier or annotation counts.** The same comment
  after an annotation, or between two modifiers, marks nothing.
- **A Markdown documentation comment never marks,** in any of twelve forms tried, on JDK 23 to 27.

So the rule is about lines and not about block tags alone, and the formatter keeps both:

- **The content is kept as the documentation comment parser reads it:** the same block tags, in the
  same order apart from what the rewrite that sorts block tags moves, the same inline tags, the same
  words, and every piece of code, preformatted text and table as written.
- **No line starts with a word that would begin a block tag, or a Markdown block, unless it began
  one before.**
- **In a traditional comment, a line starts with `@deprecated` after formatting exactly when it did
  before,** whatever the parser makes of that line.
- **Before Java 21, an `@` in an inline tag with a label or a description stays on the line of the
  tag's `{@`,** as in `{@link After @After}`, also where that passes the longest line. Those JDKs
  can end the tag at such an `@` when a line ends between the two, also in the middle of a line, and
  then read a block tag there, as javac 17 does for a line that ends after the reference of a
  `{@link}`. Not every place between the two does that, such as a line end right after `{@link`, and
  the formatter breaks at none of them. From Java 21 the comment is laid out as usual.
- **A comment that cannot be reflowed with those guarantees is only re-indented.**

These parts of the layout say what "as written" and "the same words" are taken to mean:

- **Copied text keeps its white space and its line breaks,** and nothing in it is joined or broken.
  It is the text of `{@code}` and of `{@value}` or `{@index}` with a string in it, of `<code>`,
  `<pre>` and `<table>`, of an HTML comment, of a value in quotation marks that has white space in
  it, and of an inline tag that the JDK of the file's version does not know or that has something
  wrong in it.
- **The text of `{@code}` comes up to the name of its tag** when it is on the next line, so `{@code`
  and `a} b` below it become `{@code a} b`. The documentation tool puts the end of that line on the
  page, where it does not show after other white space. So it is done where white space, the start
  of a line or the start of a block is before the tag. In `({@code` and `a})` the line break stays,
  because the page would have one space less. It also stays in a tag without a text, in the label of
  a link, right after the reference of a `@see` and in a value of an attribute. Elsewhere in the
  code, and in preformatted text, nothing changes.
- **For the same reason no line ends or stops ending right after the name of `{@literal`** when none
  of those is before the tag. A space there stays one, and any other white space has the whole tag
  copied.
- **No white space is put between two words that had none, and none is taken away.** Beside a part
  with lines of its own, such as a list or a `<br>`, white space says nothing and may change.
- **An end tag that HTML lets a page leave out, `</p>`, `</li>`, `</dt>` or `</dd>`, is left out,**
  unless something comes after it that would then be in what it ended. That is text, and after the
  end of an item also a paragraph, a list or any other block, such as a list right in a list. An
  HTML comment between the two changes nothing.
- **These comments are only re-indented:** one with text right after such an end tag, or with such a
  block after the end of an item, also with HTML comments between the two; one with text right
  beside an HTML comment, without white space; one in which a word that starts with `@` would come
  to start a line; one with a block tag that does not start its line, as the JDK reads `@Nullable`
  in `@param a @Nullable b` before Java 21; one with a tag or a `<pre>`, a `<table>` or a `<code>`
  that has no end, or that ends elsewhere than where it started; one with an escape that the JDK has
  for documentation, such as `@@`, at Java 21 and 22 also anywhere in an inline tag that is not
  copied, where those JDKs read one once a line has ended in the tag; one with a Unicode escape of a
  character of ASCII that is no letter and no digit, or of white space; one with an element whose
  text is not read as text of the page, such as `<script>`; one with a block tag that is wrong, such
  as a `@throws` with a `:` right after the name, and that has an element, a string, an inline tag
  or an empty line in it; one with a form feed between its words or after a star, which JDKs read in
  different ways; one with white space of Unicode or a control character where a line could start
  with it, which is after other white space, a star, a `>` or a `}`, because the JDK takes that from
  the start of a line; before Java 16, one with a value of an attribute that starts with `@`; one
  with a `{@snippet}` in the value of an attribute, because a snippet has lines of its own; before
  Java 25, one with copied text of which a line has no star and starts with a `/`; one with a
  problem that a reflow could turn into another; and one in which a line would be indented by more
  than 48 columns after its star, as in nine lists in each other.
- **48 columns are what eight lists in each other take,** at six columns for a `<ul>` and its
  `<li>`. That is half of a line of 100, so past it a line has little room for text. The deepest
  lists of the corpus are two in each other. Without a limit each level goes further in than the one
  around it, so a comment of 20 KB with nothing but lists used 14 GB of memory. An item whose tag
  has long attributes counts in the same way, because its later lines go past the tag.

From Java 23, a run of `///` lines before a declaration is a Markdown documentation comment (JEP
467), and the formatter fills it as one. Below Java 23 the same lines are line comments and are not
filled. Which comment is a declaration's documentation comment is decided by the design document for
comments. A traditional comment that documents nothing is laid out in the same way.
google-java-format 2.0.0 did that for the first of two before a method, one before a statement, one
before an import and one at the end of a class body. A run whose first line starts with `////` is a
banner, and is only re-indented (tool).

**A `///` comment that documents nothing is laid out as the same comment with `//`.** That is each
one before Java 23, also right before a declaration, and from then on each that is not in a run that
documents one. The maintainer decided this. What the tool does depends on the JDK it runs on. On JDK
21 it lays `///` out as `//`, and on JDK 25 and 27 it moves one after code to a line of its own and
fills no list with one in it, which is a listed departure. One thing is not as for `//` at any
version, because it is no layout: no space is put after the slashes, as "Further rewrites the tool
makes" says. Nor is `/// @formatter:off` a marker at any version. Before Java 23 nothing else
differs. From Java 23 on a `;` below such a comment stays, as the same part says, and each word of
the comment counts as a use of an import, because a `///` can be documentation there. The maintainer
decided both, and that neither is so before Java 23. From Java 23 on, each `///` is laid out as
documentation in a file with white space that is written as a Unicode escape. `///` lines that have
only white space between them, with such an escape in it, stay as written, with that white space.
The JDK takes two lines for one comment when exactly one line end is between them, so another line
end beside the escape would change what it reads. The maintainer decided this too. An escape that is
half of a line terminator does not count, because it is written out.

**A Markdown comment has more ways to say something else once its lines move.** So more of it is
copied, and more comments are only re-indented:

- **Only paragraphs are filled.** Any other block that has text is copied line by line: a heading,
  code, a block of HTML, a table, a line across the page and the definition of a link. It moves with
  the quotes and the items that it is in. HTML stays as much further in than those as it was,
  because the page can show that. So does the text of a code span, an HTML tag, an address and a
  title, each with its line breaks.
- **A word that could start a block at the start of a line stays on the line of the word before
  it,** such as `-`, `#`, `1986.` or a tag of HTML, also where it would be text there too.
- **A line that ends on the page ends in the file:** two spaces or a `\` at the end of it stay, and
  nothing after it is joined to it. A comment with such a line inside something that is copied, such
  as an `{@index}` with a quote in it, is only re-indented.
- **White space that a `\` or a `{@@` hides from the JDK stays at the end of its line.** The JDK
  does not look at the two characters after a `\`, nor at the one after a `{@@`. After
  `@param a b \*` and a space, the end of the line would come to be the second of those, and the tag
  on the next line would be text. So a comment with white space there, at the end of a line that
  ends in a `\` and one more character or in a `{@@`, is only re-indented, and keeps it. So is one
  with white space alone on the line after a `\` or a `{@@` that ends a line. Here and in the next
  three rules, a mark or a space that is a Unicode escape is the same as any other.
- **So does white space that keeps a line from ending on the page.** The JDK looks for the two
  spaces that end a line only where the line ends in text. A line that ends in code, a link, HTML or
  another mark ends on the page when the last one that ended in text did, unless a space is after
  the mark, which is text. A paragraph with such a line, after one that ends in two spaces, is only
  re-indented. A line that ends on the page inside an inline tag does not count for what is after
  the tag, because the JDK reads the text of the tag apart.
- **So does white space after a `{` that ends the comment.** Without it the JDK writes one more
  character on the page. In a comment that is only re-indented it stays after a `{` at the end of
  any line, because which line is the last changes when an import between two comments goes.
- **So does white space after the marker of an item alone on its line,** but for a `-`, as in `10.`
  and a space after `Since version`. At the end of a description the JDK leaves such a marker out,
  and without the white space it is on the page. A comment with one is only re-indented, wherever
  the marker is. Other markers may be before it, or a block tag and what that takes, which can also
  be on the lines before.
- **The summary stays what it is.** `javadoc` shows the first sentence as the summary, and the JDK
  ends that at an empty line or before a line that starts with `*`, `_`, `+`, `-`, `=`, `#` or `>`,
  or with a `.` between a `(` and its `)`, but not at each of them, and not only there. As the
  maintainer decided, where it ends is not worked out. All that it can reach counts as the summary,
  and is told by the lines alone: everything up to the first empty line that is not in an inline
  tag, with the code, the list or the table that comes right after the first paragraph.
- **The whole description counts** when the comment starts with an empty line, and when a line up to
  that first empty line ends in a `}` or a `]`, as an inline tag or a reference does, and an empty
  line or a line with such a mark is next. The JDK can go on over empty lines then.
- **In what counts as the summary** no line is broken before a word that starts with one of those
  marks, and a line that starts with one goes on starting a line. So each line of a quote stays a
  line. No empty line is added or removed there or right around it, one at the start of the comment
  included. Only the empty line before the first block tag is always one, and one at the end of the
  comment goes. Outside of it, the empty lines are as the layout says.
- **A snippet has its own lines.** Text after one stays on another line than its end, because the
  JDK reads no Markdown on that line. A line in the text before it stays as well.
- **So does the line after an `{@inheritDoc}`,** and after an inline tag that the JDK does not know.
  The comment that is inherited, or what the tag is made into, can have a block in it. The JDK then
  reads what is on the rest of that line as HTML, and the next line as Markdown again. What is
  before the tag is filled with it.
- **A line is not broken in a reference,** in a link to a program element that is in a quote, in an
  inline tag that is in a quote, or right inside of a bracket. The JDK reads each of those as
  something else, or stops with an error.
- **These comments are only re-indented:** one with a tab, a form feed, a vertical tab, or a Unicode
  escape of a mark or of white space; one with the white space of Unicode or the control characters
  that keep a traditional comment as it is; one with a block tag that is wrong; one with a `<pre>`
  or another tag in a paragraph whose text shows its white space, or in a heading, a table or a
  block of HTML that ends before it does; one with an inline tag or a link to a program element that
  has anything in it but text in a line, such as a `<div>`, an item or an empty line; one with a
  snippet, an `{@inheritDoc}` or a tag that the JDK does not know in a quote, with text after it on
  its line, or with a line after it that could start a table, code, HTML or another block; one with
  a line that ends in a `[` or starts with a `]`; one with a line that ends in a `\` before an empty
  one, or with a `\` right before the last character of the comment or of a tag; one with a fence
  that nothing closes; one with the lines of a table in a paragraph, or with an item there that is
  four or more columns in, which are text on the page; one with a snippet in an item and a later
  line that is four or more columns in, or a line of the same paragraph that is less far in than its
  first; one with code between fences right after the name of a tag, or that an item there starts
  with, unless the text of the tag is two columns in and no line of the code is less far in than its
  fence; one where the fence that ends code in a tag would come to be four or more columns in, which
  is text of the code; one with a heading in an item that starts with a `#` and has a `{@link}` or
  another such tag in it, with anything after it; one with code right after a table, or right after
  a heading with such a tag, because the JDK reads the tags in it only while no empty line is
  between the two; one where a line in what counts as the summary would start with another mark or
  with none, or a mark there that is four or more columns in would be less far in, as in a list in a
  list; one with an item that starts with nothing, with code or with another item; one with a list
  on the line of a tag that is more than one item of one paragraph; one with a line in a tag that
  starts as an item does and is text, with more after its paragraph; and one with a white space that
  is a Unicode escape next to its lines. One with such a white space between two of its lines stays
  as written, as said above.
- **So is one that the JDK may read in another way than Ferrocup,** as the maintainer decided. The
  design document for the documentation comment parser lists those readings, such as that of a
  backtick that starts no code or of a pair of brackets in another one. Each is found by what it
  looks like, so a comment that both read in the same way can be left alone too.

**Known limits.** A few comments are laid out though the JDK then reads them in another way. In a
traditional comment, it is the summary that can change, and each of these can be in a comment that
somebody writes:

- **A `<p>`, a heading or a `<pre>` that comes to start a line, or a `<p>` that is written for an
  empty line,** can end the first sentence, which `javadoc` shows as the summary. That of
  `/** a<p>b c. d */` is `ab c.` before and `a` after. With an empty line in the place of that
  `<p>`, it is `a b c.` before and `a` after. A first paragraph whose last character is a full stop
  has the same summary either way. The maintainer accepted this limit: the `<p>` is written all the
  same, as the tool does (§7.1.2). From Java 20, `/** a<p>b {@return x} */` also loses its
  "Returns:", because `javadoc` makes that from a `{@return}` in the first sentence alone.
- **A `</p>` that is left out** can have ended the first sentence. For `<p>a</p>` with a list, a
  table or a block quote after it and then `c. d`, the summary is `a` before, and goes on to the
  `c.` after.
- **A list, a table or a block quote** in the summary comes to have white space around it, and so do
  the items of a list, because each comes to start a line. For `/** a<ul><li>b</li></ul>c d. e */`
  it is `abc d.` before and `a b c d.` after.

In a Markdown comment, three can be in a comment that somebody writes:

- **A reference that `javadoc` cannot resolve.** The page has a box with an error in its place, and
  the rest of that line as raw text. So where the line ends shows there.
- **A list right before a block tag,** where the text of a tag is on later lines and four or more
  columns in. An inline tag there can become text on the page, or stop being text.
- **A comment that starts with an item of a list with a number of two digits or more, with JDK 23
  alone.** The later lines of such an item are four or more columns in. When it is filled onto more
  lines, JDK 23 leaves those out of the page if nothing but block tags comes after the item, and
  otherwise shows an inline tag in them as text. The formatter reads Markdown as JDK 24 and later
  do, which show all of it.

The others are not likely, and each was found in comments made at random: white space at the end of
the line of an inline tag or a reference, before an empty line, a list, a heading or a quote, which
goes in every comment, and which ended the first sentence; two spaces at the end of a paragraph,
right before a numbered list, which were a line break in the summary only; an item with a heading, a
line across the page such as `---`, an HTML comment or a block of HTML, two empty lines after that
and then more of the item, whose list has less space between its items with one empty line; white
space alone on the last lines of code after a fence that nothing closes, which goes in every
comment, and without which the page has fewer empty lines of the code; a line of text that starts as
a numbered item does, such as `1986. And`, before indented code with an inline tag in it, which is
text on the page once the line is joined; a line that ends in a `\` before a line that starts with a
backtick; white space alone on the line after one that ends in a `\`, which goes in every comment,
and with which a tag after it was one; a quote with a fence and an inline tag in it, with no space
after the `>`; and white space alone on the first line, which goes in every comment, and with which
there was no summary.

What a Markdown comment says is the tree of its blocks, the words in it, the lines of what is
copied, and, in what counts as the summary, where its empty lines and its lines with a mark are. In
a list it is also between which parts an empty line is, because one there puts space between the
items on the page.

#### Changes that have no option

These four are made everywhere outside a region with formatting turned off. None has an option,
because the product document lists none for them. The first reaches into a region as well, as "The
comments that turn formatting off" says.

- **The configured line ending** replaces each line terminator inside a block comment and inside a
  text block, so that a file has one line ending. This is safe in a text block because its line
  terminators are read as a line feed whatever they are (section 3.10.6); javac 27.0.1.1 gave the
  same class file for one text block written with each of the three line endings. Here and between
  tokens, the line terminators that are replaced are the ones that are written out, as the design
  document for the lexer defines that: each holds a carriage return or a line feed as a byte of the
  file. One that is escaped stays an escape. One that is half escape and half bytes is written out,
  so the configured line ending replaces all of it, its escaped half included.
- **Re-indenting.** When a block comment that spans lines moves to another column, its later lines
  move with it (§4.8.6.1). Whitespace at the end of a comment's line is removed (tool). Two spaces
  that end a line with text in a `///` documentation comment stay: they are a line break in
  Markdown, and removing them changes what javadoc writes, as a run of it showed. A form feed there
  stays too, and so does white space after a `\`, which would be a line break without it, after a
  `\` and one more character, after a `{@@`, and after the marker of an item alone on its line. In a
  `///` comment that documents nothing it is removed as in one with `//`.
- **A space after `//`.** Where text follows `//` directly, a space is put between them (§4.6.2,
  item 7). Three kinds of comment stay without one (tool): one whose text starts with a further `/`,
  one that starts with `noinspection`, and one that starts with `$NON-NLS-` and a digit. The last
  two are read by IntelliJ IDEA and by Eclipse. The tool puts a space into those two in some places,
  which is a listed departure. A marker stays without one too, as "The comments that turn formatting
  off" says.

- **A comment that names an argument** is written `/* name= */` (tool). It is a block comment that
  holds, between whitespace, a name, `...` after it or not, and `=`, and no other text. The name is
  one that the language allows (section 3.8), so a keyword is one too (tool). It is rewritten
  wherever it is, over several lines or one. A marker is not rewritten, and no comment is rewritten
  into one.

**Why they are safe:** each changes only whitespace inside a comment that means nothing there, or a
line terminator that the language reads the same way.

#### Further rewrites the tool makes

google-java-format 2.0.0 makes three more changes, each seen by running it on inputs written for
this document. The maintainer decided what Ferrocup does with each:

- **The content of a text block is moved to the indentation of the code around it,** as the tool
  does, with no option. It is safe when the same leading whitespace is replaced on every line that
  counts and on the closing delimiter's line. Section 3.10.6 of the Java Language Specification
  takes that whitespace off as `String.stripIndent` does, and that method's documentation has the
  lines that count, and section 4.8.9 of the guide asks for it. The lines that count are the lines
  of content that are not blank, and the closing delimiter's line. A block is moved when every line
  that counts starts with exactly the whitespace of the one that has the least, character for
  character, tabs included. That whitespace is replaced as one piece, and what a deeper line has
  after it is kept, so each line keeps its place relative to the others. The tool moved such a block
  that was indented with tabs, and wrote spaces. A block whose lines start with different
  whitespace, such as tabs on one line and spaces on another, is left as written, as the maintainer
  decided. The tool moves such a block too, by the number of characters it takes off each line, so
  leaving it is a listed departure. A block whose content starts at the left margin stays there, as
  the tool leaves it and the guide allows. A block is also left as written when whitespace that
  would go or a delimiter is written with a Unicode escape, when a line terminator is written as
  such escapes alone, and when a backslash is right after half of a surrogate pair that is written
  as an escape, which some versions of javac read in another way.

  Whitespace that ends a line is taken off (tool). It is not part of the string either, by the same
  section.

  Where the closing delimiter of such a block, or of one at the left margin, follows content on its
  line, the same rewrite moves it to a line of its own, and writes a `\` at the end of that content
  so that the string gains no line terminator (section 3.10.7). Whitespace between the content and
  the delimiter is removed first. It was not part of the string, because whitespace at the end of a
  line of a text block is taken off (section 3.10.6, again as `String.stripIndent` does), and after
  a `\` it would be. The tool does the same: run on content followed by three spaces and the
  delimiter, it removed the spaces and wrote the `\`, and javac gave the same class file before and
  after. With the spaces kept before the `\`, javac gave another.

- **A `//` comment on a line of its own that is longer than the line is cut into several,** as the
  tool cuts it (tool). The maintainer decided this, with no option. It is cut at the last space that
  the line can end at, each further part starts with `//` and that space, with any more that
  followed it, and a part with no space is left longer. It stays as it is when it starts with `///`,
  or would give a part that is the marker that turns formatting off or on. A comment after code on
  its line is never cut, which is a listed departure: what the tool gives for one can change on a
  second run.
- **Tokens that add nothing are removed, each kind under an option of its own:** a semicolon that is
  an empty declaration or statement, the empty parentheses of an annotation, and the parentheses
  around a lambda's single parameter. These are rewrites of the formatter, like the five above. The
  keys are `remove-redundant-semicolons`, `remove-empty-annotation-parentheses` and
  `remove-lambda-parameter-parentheses`.

Each of the three removals is made only where it cannot change the program. The places were found by
running the tool on inputs written for this document, and each has a test.

**A semicolon** is removed where it is a declaration or a statement of its own:

- at the top level of a file, after an import too. From Java 21 one before an import is an error,
  and the file is left as it is;
- in the body of a class, an interface, an annotation interface, a record or an enum, after its
  constants. The `;` that ends the constants of an enum stays, unless the body holds nothing else,
  as in `enum A { ; }` (tool);
- in a block, and in a `switch` group.

It stays in these places, whatever the tool does:

- where it is the whole body of an `if`, an `else`, a loop or a label (section 14.6 of the Java
  Language Specification; tool);
- where it is the first of its `switch` group and nothing but semicolons is in the group. The
  maintainer decided this: without the `;`, javac 21 and 27 refuse `case String s: ; default:` as a
  fall-through from a pattern;
- where a documentation comment is right before it, comments apart, and what comes next, other
  semicolons and imports apart, can have one: a declaration, but not another statement, a `}` or the
  end of the file. Removing the `;` would give the comment to it. From Java 23 each `///` line
  counts as one. Before, it is a `//` comment and keeps no `;`, which the maintainer decided;
- where it is the first token of a file, and "The rewrites beyond layout" says that it stays;
- where whitespace that is written as a Unicode escape is right before or after it. Two of those
  would come together.

In three places javac can write another class file for the same program once the `;` is gone, as the
javac of each version from 8 to 27 showed without debug information:

- a `try` with nothing but semicolons in its body, as in `try { ; } finally { m(); }`, with a
  `catch` or resources too. javac 8 to 16 leave out a jump then, and without resources also the
  handler of the `finally`, which nothing can reach. From 17 on the class files are the same;
- a `finally` with nothing but semicolons in it. javac leaves out the handler that would only throw
  the exception again;
- two lambdas that are the same without the `;`, such as `x -> { ; return null; }` beside
  `x -> null`. From 11 on, javac writes one method for both in the place of two.

**An annotation's parentheses** are removed when nothing is between them, however much whitespace.
They stay when a comment is inside, or between the name and the `(` (tool), or whitespace that is
written as a Unicode escape. `@A({})` has an argument, and stays.

**A lambda's parentheses** are removed around one bare name, `_` and a name such as `var` or
`record` included. They stay when the parameter has a type, `var` or a modifier (section 15.27.1),
and when something else lies inside: a comment (tool), or whitespace that is written as a Unicode
escape. Before Java 24 they also stay around a `_` right after `yield`, as in `yield (_) -> null;`,
because the javac of JDK 22 and 23 refuses `yield _ -> null;`.

What is left is laid out as if the token had never been there. A comment beside it stays, and line
breaks on its two sides do not add up to an empty line.

**Why options:** each removes a token of the program, so a project must be able to keep its tokens
as written. The five rewrites above each have an option for the same reason.

#### Rewrites the guide asks for

The maintainer decided that six rules of the guide, which the tool applies to no file, are rewrites
of the formatter. Each cannot change the program and is decided from the tree of one file. Each has
an option of its own, is made nowhere inside a region with formatting turned off, and is a listed
departure. One file was written before and after all six, in a test for this document, and javac 17
and javac 27 each wrote the same class file for both, apart from the two cases below that the
rewrites leave alone.

- **Special escapes in literals (§2.3.1, §2.3.2).** In a string literal or a character literal, an
  octal escape or a Unicode escape that stands for a character with a special escape is written as
  that escape, and a whitespace character other than a space that is written as itself is written as
  its escape. The rule is about the characters of the literal's value. A Unicode escape is
  translated before the literal is read (section 3.3 of the Java Language Specification), so one
  that gives a backslash starts an escape sequence, and one that gives the literal's own quote ends
  the literal. Neither is a character of the value, and neither is changed, nor is any part of an
  escape sequence. A space is left alone however it is written, and `\s` is never written. Within
  those limits the literal has the same value (section 3.10.7). A text block is never changed: an
  escape there is read after the block's indentation is taken off, so a tab written as `\t` gives
  another string, as javac showed.
- **The order of a module's directives (§3.5.1).** The directives are put in the guide's order:
  `requires`, `exports`, `opens`, `uses`, `provides`. Those of one kind keep the order they were
  written in, and a comment moves with the directive it belongs to. Section 7.7 gives the order of
  directives no meaning. A comment belongs to a directive as one belongs to an import, under
  "Sorting imports": after a directive on its line to that one, and otherwise to the one below. A
  documentation comment always belongs to the one below, but one that starts with `/***` is as any
  other block comment. A comment on the line of the `{` stays there, and one above the first
  directive with an empty line after it stays at the head of the module. A comment after the last
  directive stays at the end. The directives are left as written when whitespace that is written as
  a Unicode escape is in the body of the module.
- **Braces (§4.1.1).** The body of an `if`, an `else`, a `for`, a `do` or a `while` that is not a
  block is put in braces. An `else` followed directly by `if` stays as it is, and an empty statement
  that is a body becomes `{}`, or a `{` and a `}` on two lines where an empty block in the file has
  them so. The statement after a label is no body, nor is a lambda's. The braces follow the tree, so
  an `else` stays with the `if` it belonged to (section 14.5), and a block that holds one statement
  completes as that statement does (section 14.2), so a pattern variable that a statement introduces
  is still introduced (section 6.3.2), with the exception below. A declaration cannot be such a body
  (section 14.5), so nothing loses its scope. The result is laid out as if the braces had been in
  the file, but an empty line between the header and the body goes. The comments beside the body go
  where these say:
  - Every comment between the header and the body goes into the braces. One on the line of the
    header is after the `{` if it is a `//` comment, and otherwise on a line of its own.
  - A comment after the body on its line goes into the braces with it, also when code is after the
    comment. A `/** */` comment does not, because it can be of a declaration after it, and neither
    do `///` lines that are of one, or, from Java 23, one with nothing but comments between it and a
    `;` that stays because of it. Nor does a line comment that a line terminator written as a
    Unicode escape ends, because the two stay together. Any other comment stays after the `}`, such
    as one on the lines before an `else`.

  The body of a `do` stays as it is when it is an `if` or a loop with a pattern anywhere in its
  header, or in that of an `else if`, or has such a body under a label or another `do`. javac 17 to
  27 let the variable of the pattern out of such a body, although section 6.3.2 does not, so that it
  is in scope in the condition of the `do` and after it. With the braces,
  `do if (!(o() instanceof String v)) return; while (b()); a(v);` calls `a` with a field `v`, or
  does not compile. Around other bodies with a pattern, javac can number the local variables of a
  class file differently, or arrange its jumps in another way, for the same program. Two lambdas
  that the braces make the same get one method from javac 11 on, as when a semicolon is removed.

  A body stays as it is when a region with formatting turned off touches it or one of those
  comments.

- **One variable in a declaration, and no C-style arrays (§4.8.2.1, §4.8.3.2).** A declaration of a
  field or of a local variable that declares several variables becomes one declaration for each, in
  order, with the modifiers, the annotations and the type written again. Brackets after the name of
  a variable or of a parameter, or after a method's parameters, are moved to the type (sections 8.3,
  10.2 and 14.4). Three declarations are left as written. The header of a `for`, which the guide
  excepts. One with a documentation comment, because javac marks every variable of it as deprecated
  from that one comment, and after a split marked the first alone. And one with a comment among its
  variables, or an annotation on a dimension.
- **The uppercase `L` (§4.8.8).** The suffix `l` of a `long` literal is written `L` (section
  3.10.1), also where it is written as a Unicode escape. The digits stay as they are written.
- **The order of block tags (§7.1.3).** The tags `@param`, `@return`, `@throws` and `@deprecated` of
  a documentation comment are put together in that order, where the first of them stood. Tags of one
  kind keep their order. So do the other tags: one that is before the first of the four stays there,
  and the rest follow the last of the four. So `@throws`, `@since`, `@return`, `@param` become
  `@param`, `@return`, `@throws`, `@since`. `@exception` is sorted as `@throws`, because the two are
  one kind to the documentation tool. Each `@deprecated` still starts a line, so the mark javac
  reads is kept. It is made only in a comment that the formatter reflows, so not while
  `format-doc-comments` is off, not in a region with formatting turned off, and not in a comment
  that is only re-indented. One that a new order would let the JDK read in another way, such as with
  a `{@link` without an end in a tag that would come to be the last, is only re-indented as well.

  A tag is moved with all that is in it, to the next tag or the end of the comment. The name has to
  be written exactly so: `@Param` is another tag, and so is a name with a Unicode escape in it. A
  tag of the four that has something wrong in it, such as a `@param` without a name, is moved as any
  other.

The exact places each of the six is made are written here, each with its test, before it is built.

**Why options:** each adds, moves or rewrites tokens that the reference tool leaves alone, so a
project that wants the tool's own output must be able to turn each off.

### The comments that turn formatting off

Two comments mark a region that the formatter copies:

```java
// @formatter:off
int[][] grid = {
  {1, 0, 0},
  {0, 1, 0},
};
// @formatter:on
```

- **A marker is a comment whose content is exactly `@formatter:off` or `@formatter:on`,** once the
  comment's delimiters and the whitespace around the content are taken away. It may be a `//`
  comment or a `/* */` comment on one line. A documentation comment is never a marker, and neither
  is a comment that has any other text.
- **A region runs from the start of an `off` marker to the end of the next `on` marker,** or to the
  end of the file when there is none. An `on` marker outside a region and an `off` marker inside one
  do nothing. An `off` marker before the package declaration, with no `on` marker after it, turns
  formatting off for the whole file.
- **A region is copied as written,** byte for byte, with one exception that the maintainer decided:
  its line endings become the configured one, like every other line ending in the file, so that a
  file has one line ending. Where that would make one line terminator of two, of which one is
  written as a Unicode escape, a space parts them. A region that runs to the end of the file ends
  the file as written.
- **A region need not follow the structure of the code.** It may start in one method and end in the
  next. Tokens outside the region are laid out by the usual rules, and the `off` marker itself is
  placed as any comment is.
- **No rewrite reaches into a region.** A declaration's modifiers are not reordered, a chain of
  strings is not reflowed and a documentation comment is not formatted unless all of it is outside
  every region. A region or a marker inside the import section leaves the whole section as written:
  nothing is sorted and nothing is removed. So does a region between the package declaration and the
  first import, or one that holds the end of that declaration. A `;` before the region that stays
  counts as the package declaration does. One that is removed does not.
- **The code around a region is laid out as if the region were one line,** as wide as its first
  line. The line breaks in it do not break the lists and expressions that it is in. What follows it
  is laid out as after the marker that ends it: a line break after that marker stays.
- **Rows of values stay only in a list that no region touches.**
- **A use of an import inside a region still counts as a use.**
- **A marker is never changed.** No space is added after its `//`.
- **The text of each marker can be set.** The maintainer decided that a project can name its own
  markers in the `formatter` table. `@formatter:off` and `@formatter:on` are the defaults. The keys
  are `off-marker` and `on-marker`, each a string. A comment is then a marker when its content is
  exactly that string, by the same rule as above. A value is refused, as an error of the
  configuration, when it is empty, starts or ends with whitespace, holds a line terminator or `*/`,
  or is the same as the other marker's. Whitespace here is every character that Unicode calls so,
  which is more than Java's. A line terminator is a line feed or a carriage return. The value is
  compared with the other marker's default when the file does not set that one. A line terminator or
  `*/` that is written with Java Unicode escapes is refused too, because Java reads it the same. A
  comment is compared as it is written, so a marker with an escape matches only a comment with the
  same escape. A malformed escape is not refused, though no comment in a file without an error can
  hold one.

**Why:** the two markers are the ones that the formatters of Eclipse and of IntelliJ IDEA read, so
code that already carries them keeps its meaning. Eclipse's published documentation of its
formatter's options gives `@formatter:off` and `@formatter:on` as the default tags, and has their
use on by default. IntelliJ IDEA's help gives the same two as the predefined markers of a setting,
and tells its reader to turn that setting on. It does not say whether the setting is on at first.
One thing differs: Eclipse's documentation says that it finds a tag anywhere inside a comment, and
Ferrocup asks for a comment that holds nothing else. So a marker that shares its comment with other
text turns nothing off in Ferrocup. The match is exact so that prose that mentions a marker cannot
turn formatting off, and so that the rule fits in one sentence of the user guide. A rewrite that
reached into a region, or that sorted imports across a marker, could carry code out of the region or
put an `on` above its `off`. Copying a region keeps properties 4 and 5 without further rules.

Ferrocup has no marker of its own: a project that wants another comment sets one. The tool reads no
such comment: run on a marked region for this document, google-java-format 2.0.0 formatted the code
between the markers. So a region is a listed departure, and a file with a marker is left out of the
comparison with the tool on the corpus.

### The layout rules, by area

These rules hold at the default options. Where a rule says +1 indent it means a block indent, and
where it says a continuation it means a continuation indent, as decided above. One rule holds
everywhere and needs no reference: two tokens are never written so that they read as one token or as
other tokens, so `- -a` keeps its space.

The **(tool)** rules are the ones known to be needed so far, and only those that "What was
consulted" names are confirmed. The list is not complete: where the guide leaves a choice that no
rule here covers, the tool is run, and the rule is written here in the change that builds it.

#### The file

- The parts of a file come in the order written: comments before the package declaration, the
  package declaration, the imports, the type declarations. Exactly one blank line separates each
  part that is present (§3).
- The package declaration is on one line and is never wrapped (§3.2). Each import is on one line and
  is never wrapped (§3.3.2).
- All static imports form one group and all other imports a second, with one blank line between the
  two groups and no other blank line among the imports (§3.3.3).
- Within a group, imports are in ASCII order of the imported names, dots included, and not of the
  lines (§3.3.3). A `.*` counts as part of the name, and a name with a character outside ASCII is
  ordered by its code points (tool), since the guide allows only ASCII in a name (§5.1).
- Module imports form a group of their own, between the two (tool). The guide gives them no place,
  because it does not use them (§3.3.1.1).
- The file ends with one line ending, and has no blank line at its start or its end (tool). A file
  that holds nothing but whitespace becomes one line ending, and an empty file stays empty (tool).
- Two top-level declarations have one blank line between them (tool). Two fields in no class keep
  the blank line that the input has or has not between them, as two fields of a class do.
- Imports that are not sorted keep their order, and the blank lines between them, at most one
  (tool).
- A `;` that is a declaration of its own is on a line of its own, with no blank line before it, but
  for one that the input has after a field (tool). After the `}` of an enum or of an annotation type
  it is on the line of the `}` (tool). What follows it is laid out as if the `;` were not there.
  After a `;` with no declaration before it there is a blank line, but in a file that is a class of
  its own, which is one with a field or a method in no class. There the input's choice is kept
  (tool).

#### Comments

- A comment stays beside the code it was written beside. The design document for comments says which
  token a comment belongs to, and layout never carries a comment past a token.
- A comment is indented with the code around it (§4.2, §4.8.6.1).
- In a block comment that spans lines, later lines that start with `*` have their stars lined up
  under the first star (§4.8.6.1). When some later line has no star, the later lines keep their
  indentation relative to each other. After code on its line, a comment without such stars keeps its
  later lines where they are, such as the body of a native method that JSNI reads. The tool does the
  same after most code, but not in a package declaration, after a modifier or after the name of a
  class.
- A `//` comment after code on its line has one space before it (§4.6.2, item 6).
- The line breaks before and after a comment are those of the input, with at most one blank line
  (tool). The guide allows a comment before any line break (§4.8.6).
- A comment at the end of a line counts toward the length of the line (tool).
- Two block comments, or a block comment and a `//` comment, that start a line are each on a line of
  their own (tool). After code on its line, they stay on it.
- A block comment that follows code has a space before it. It has one after it where the two tokens
  around it would have a space or a line break between them, so `a /* b */;` has none (tool). After
  a `(`, a `.` or a `<` the space is after the comment and not before it (tool). One that starts a
  line has a space after it, but before the `;` that ends something.
- The line breaks in the input after a block comment that follows code are not kept inside a
  declaration or a statement. What follows the comment is laid out as if it were not there, so
  `a = /* b */` and `1;` on the next line become `a = /* b */ 1;` (tool). A comment right after an
  opening bracket keeps them.
- Inside a declaration or a statement, a block comment that starts a line and has code after it on
  that line goes where the code goes, so its line break is not kept either: `(` and `/* a */ int b)`
  on the next line become `(/* a */ int b)` (tool). Another block comment is no such code: two that
  have a line of their own keep it (tool). An empty line after a `//` comment that follows code is
  not kept there, unless another comment is next (tool).
- A documentation comment written between `/**` and `*/` is on lines of its own, wherever it is, and
  has no blank line after it, but before another comment (tool). That holds before every `}` too,
  also where an `else`, a `catch`, a `finally` or the `while` of a `do` goes on after it. One that
  starts with a further `*` is a banner, and is laid out as any block comment (tool).
- In a documentation comment, an empty line does not count as a line without a star. The other lines
  still line up, where they would otherwise stay at the margin that the empty line kept them at.
- A documentation comment between `/**` and `*/` that has another line without a star, and whose
  text is not laid out because `format-doc-comments` is off, moves as one block. Each later line
  moves by as much as the first one, so a comment that is at its place stays as it is, and no star
  is added or lined up. When the comment moves left by more than some later line can, all the later
  lines move by as much as that one can, so they keep their places among each other. This is a
  listed departure.
- Where the layout breaks a line, a comment that follows code on its line stays on that line, with
  what comes after it on the next (tool). Three go with what comes after: a documentation comment,
  one right after an opening bracket, and one that names an argument, such as `/* name= */`, which
  does so also when the file ends the line after it (tool).
- The lines of a block comment do not count as line breaks for the code around it (tool). That is
  laid out as if the comment were its first line and nothing more, so what stands beside the last
  line of the comment can pass the longest line.
- A comment can break a package declaration or an import, and nothing else can. The later lines are
  then at a continuation (§4.5.2; tool, for a package declaration).

#### Type declarations

- The `{` of a body ends the last line of its header after one space. Each member starts a line at
  +1 indent, and the `}` is on a line of its own (§4.1.2, §4.2). An empty body is `{}` (§4.1.3).
- A header also breaks before `class`, `interface` or `record` when modifiers are before it on the
  line and it does not fit there with the name; before the name of an `enum`, at a continuation; and
  before the name of an annotation type (tool).
- A header that does not fit breaks before `extends`, `implements` or `permits`, each clause moving
  to a line of its own at a continuation only when it does not fit where it is, or when the clause
  before it takes more than one line. A clause whose types do not fit puts them one to a line at a
  further continuation. In an enum, they go to a line of their own together, and fill it (tool). A
  short block comment of one line before a type keeps them filled (tool). With another block comment
  among them they go one to a line when that line does not hold them all, which is a listed
  departure.
- One blank line stands between two members (§4.6.1). Between two fields with nothing else between
  them, a blank line is kept if the input has one and not added if it has none (§4.6.1, exception).
- A field with a documentation comment has a blank line on both sides (tool).
- A `;` between members is on a line of its own, laid out as "The file" says for one between
  declarations (tool).
- More than one blank line becomes one (tool). The guide permits more and asks for none (§4.6.1).
- A blank line after the `{` of a class body is kept, and one before its `}` is removed (tool). The
  guide leaves both open (§4.6.1). One before a `;` that comes first is removed too, and one after a
  comment on a line of its own that comes before the `}` is kept (tool).
- A comment after a `{` stays on its line when it is a `//` comment, and any other goes to a line of
  its own (tool). A `}` has a line of its own also after a comment (§4.1.2), which is a listed
  departure.
- Each enum constant is on a line of its own, and blank lines between constants are kept (tool). The
  `;` that ends them follows the last one, or is on a line of its own after a comma (tool). A blank
  line after the `{` of an enum's body is removed (tool). The guide leaves the line break after a
  constant's comma open (§4.8.1). An enum is never laid out as an array initializer, which the guide
  permits and does not require (§4.8.1).
- A record's components break as a method's parameters do (tool).
- The value after `default` in an annotation type breaks as a variable's value does (tool).

#### Members

- A field or variable is its modifiers, its type, its name and its value, each after one space
  (§4.6.2, item 8). When it does not fit, the line breaks after the `=` (§4.5.1, item 2), and the
  value is at a continuation (§4.5.2).
- An array initializer as the value keeps its `{` on the line of the `=` (tool; §4.8.3.1 permits
  it).
- When the type, the name and the `=` do not fit on one line, the name goes to the next line at a
  continuation, and the value is indented from the name (tool).
- A declaration with several variables keeps them, unless the rewrite that splits declarations is
  on. When they do not fit they go one to a line at a continuation, with the first on the line of
  the type if it fits there (tool).
- A method's or constructor's name stays attached to its `(` (§4.5.1, item 3), and a comma stays
  attached to what is before it (§4.5.1, item 4).
- Parameters are all on the line of the name if they fit. Otherwise they are all on the next line at
  a continuation if they fit there. Otherwise there is one to a line at a continuation (tool). They
  are never filled. A type and a name that do not fit on one line break between the two (tool).
- `throws` stays on the line of the `)` if it fits, and otherwise starts the next line at a
  continuation. It starts one as well when there is one parameter to a line, unless a comment puts
  the `)` on a line of its own (tool).
- A method's header that does not fit breaks after its type parameters first, then between its
  return type and its name, and then in its parameters, which are indented from the name (tool). The
  body is indented from the first line.
- A line comment after the last parameter puts the `)` on the next line at a continuation, and does
  not break the parameters (tool).
- A `;`, a `=`, a `default`, a `(` or the `{` of an array that a comment puts on a line of its own
  is at a continuation (tool). The `{` of a body is at the indentation of the declaration.
- An empty body is `{}` (§4.1.3).

#### Annotations and modifiers

- Each annotation of a class, a package, a module, a method or a constructor is on a line of its
  own, at the indentation of the declaration (§4.8.5.2, §4.8.5.3). The guide lets a single
  annotation without arguments share a method's first line. The formatter does not use that (tool).
- A field's annotations share the field's line when none has arguments and the field fits (tool;
  §4.8.5.4 permits it). When one has arguments, each that is before the first keyword is on a line
  of its own (tool). When the field does not fit, they are on one line before it, and each on a line
  of its own when they do not fit there either, or a `//` comment follows one before the last
  (tool).
- Such a field, with annotations on a line before it, has a blank line on both sides (tool). It has
  none for that when it declares several variables, or when a `//` comment on the line of the last
  annotation is what ends that line (tool). There the input's choice is kept.
- The annotations of a parameter and of a local variable follow what the tool does, since the guide
  has no rule for them (§4.8.5.5). Those of a parameter are on its line. When it does not fit, they
  are on one line before it, or one to a line, and the rest is at a continuation (tool). Those of a
  local variable are on lines of their own when there are two or more, or one has arguments (tool).
- An annotation after a keyword modifier stays on the modifier's line (tool). The line can break
  after such an annotation, at the declaration's indentation, when what follows does not fit (tool).
  With a comment among those modifiers or right after them it does not break there, so that a second
  run changes nothing.
- A line break can be between the annotations of a type and the type, as after `new`, in a cast or
  in a type argument, and is there when both do not fit on the line (tool). A comment among them
  keeps them together.
- The formatter cannot know which annotations apply to a type (§4.8.5.1), because that is written in
  the annotation's own declaration. It never moves an annotation among the modifiers. The tool takes
  four annotations for a part of the type after them, and so does Ferrocup (tool): `Nullable` and
  `NonNull`, when the file imports them by name from `org.jspecify.annotations` or from
  `org.checkerframework.checker.nullness.qual`. Right before the type of a method, a field, a
  parameter or a local variable, with nothing but others of them between, such an annotation stays
  on the type's line while the two fit there. When they do not, the line breaks after it, and the
  type is at a continuation (tool). An import of the whole package, and a name written in full, do
  not count (tool). Before a constructor or a class it is an annotation like any other, which is a
  listed departure when it is after a keyword.
- No space stands between an annotation's name and its `(`, nor before the `{` of an array in its
  arguments (§4.6.2, item 3). Arguments that do not fit go one to a line at a continuation (tool).
  They also do when there are several and one of them gives an array by name (tool), and when a `//`
  comment is after the last one, which is a listed departure for a single argument. A single array
  without a name keeps its braces beside the parentheses (tool).
- The name of a declaration's annotation that does not fit on the line breaks before a `.` (§4.5.1,
  item 1), at a continuation, with as many parts of it to a line as fit, also when only a comment
  after it does not fit. The tool does so when the names are those of a package and then of its
  classes, each with a lowercase letter in it. Its other layouts are not followed, which is a listed
  departure, as for a qualified type. When a single argument is neither named nor an array, it goes
  to a line of its own with that, at a continuation, and the name is at two (tool). With a comment
  in the name, the line breaks only where the comment breaks it, and with one right after the name,
  the argument stays beside the `(`. Both are a listed departure.
- One space stands between a type annotation and the `[]` or `...` after it (§4.6.2, item 10).
- Modifiers are separated by one space, in the order that "Reordering modifiers" gives.

#### Types and lists

- No space stands inside `<` and `>` or before `<`, and one stands after each comma (§4.6.2, item
  5). The `&` between bounds has a space on both sides, and a break comes before it (§4.5.1, item 1;
  §4.6.2, item 4).
- A list in brackets that does not fit breaks after its opening bracket. Its items go on one line at
  a continuation if they fit there, and otherwise one to a line. The closing bracket follows the
  last item (tool). This is the shape of type parameters, type arguments, parameters and arguments.
- Arguments that are all at most nine columns wide are filled instead: as many to a line as fit
  (tool). A `//` comment that follows an argument on its line, before the comma or the closing
  parenthesis, counts for its width (tool), so a list whose last argument has a comment most often
  has one to a line. The same holds for the values of an array. A `//` comment inside an argument or
  a value, such as `a // b` before a `+ c`, always gives them one to a line (tool). The width is
  that of the argument as it is laid out on one line, where the tool takes it as the input writes
  it, and so gives the same only when it is run again. A list with a comment in it is only filled
  when each is a `//` comment or a block comment of one line, at most a quarter of the line, right
  after a `(` or a `,` and before an item, and after a `(` on its line, so that a second run changes
  nothing, which is a listed departure. A block comment before the first argument counts for its
  width, and one that names an argument keeps the list from being filled (tool). A comment beside a
  format string is not in the list after it.
- When the first argument is a string with a `%` in it, or strings joined by `+` of which one has a
  `%`, the reference formatter takes it for a format string. When such arguments do not fit on one
  line, the string has a line of its own, and the others are laid out as a list after it (tool).
- What bounds a type parameter or a wildcard goes to the next line, after its `extends` or `super`,
  when it does not fit (tool). Bounds joined by `&` are filled, with the `&` first on its line and a
  further continuation (tool). The name after the annotations of a type parameter, and the `?` after
  those of a wildcard, go to the next line when the whole does not fit (tool).
- A qualified type that does not fit breaks before a `.` (§4.5.1, item 1), with as many names to a
  line as fit. The tool does so when the names are those of a package and then of its classes, each
  with a lowercase letter in it. Its other layouts, for names that Java's conventions do not give,
  are not followed, which is a listed departure. Before type arguments that break, the names are at
  two continuations (tool). With a comment among the names, or among bounds joined by `&`, the line
  breaks only where the comment breaks it.
- One type after `extends`, `implements` or `permits` has its type arguments at a continuation from
  the clause, and one of several has them at two (tool).
- No line breaks before `[]`. The tool can break there, inside type arguments that do not fit, which
  is a listed departure. So is the line break that the tool has after a bound of several lines.
- `[]` stays where the input has it, after the type or after the name, unless the rewrite that
  splits declarations moves it to the type.
- The types after `throws`, and the types of a `catch` joined by `|`, go one to a line when they do
  not fit, the `|` starting its line (§4.5.1, item 1; tool).

#### Blocks and local variables

- A block's `{` ends the line of what it belongs to, after one space. Its statements start lines at
  +1 indent, and its `}` is on a line of its own (§4.1.2, §4.2, §4.6.2, item 3).
- Each statement is on a line of its own (§4.3).
- An empty block is `{}`, except in a statement with several blocks, an `if` with an `else` or a
  `try` with a `catch` or a `finally`, where the `{` and the `}` are on two lines (§4.1.3). They
  also are for an initializer, a `synchronized` statement and a block that is a statement of its own
  (tool).
- A block that is a statement of its own has its `{` on a new line (§4.1.2, exception).
- Blank lines between statements are kept, at most one (§4.6.1; tool). A blank line before a `}` is
  removed (tool), but for one after a comment on a line of its own, and one before a `}` that an
  `else`, a `catch`, a `finally` or the `while` of a `do` goes on after. After a `/** */` it goes in
  those two places as well, as "Comments" says (tool). One after a `{` is kept in the body of a
  method, a constructor, an `if`, an `else`, a loop, a `try`, a `catch` and a `finally`, and removed
  in any other block (tool). The tool also keeps one in a lambda when a comment is after it. When
  the braces of an empty block are on two lines, an empty line between them is kept where one after
  the `{` would be (tool). When nothing but a comment that follows the `{` on its line is in a body,
  no empty line is after that comment (tool). The blocks of an `if` with an `else` and of a `try`
  with a `catch` or a `finally` are the exception: there an empty line after that comment stays, but
  for one after a `/** */`, which the tool takes away on its second run (tool).
- A local variable is laid out as a field is, except for its annotations. When there are several or
  one has an argument, those before the first keyword go one to a line, and the rest to the next
  (tool). A single one is on the line of the variable if the whole fits there.
- A `;` that a comment puts on a line of its own is at the indentation of the statement. After the
  declaration of one local variable, and in a `break` and a `continue`, it is at a continuation, and
  so is a label there (tool, but for the `;` of a `break`).

#### Control flow

- One space stands between a keyword and the `(` after it (§4.6.2, item 1), between a `}` and the
  `else`, `catch`, `finally` or `while` after it on its line (§4.6.2, item 2), and before a `{`
  (§4.6.2, item 3).
- `else`, `catch`, `finally` and a `do` statement's `while` follow their `}` on its line (§4.1.2).
- An `else` after a body without braces starts a line, and so does the `while` of a `do` after one
  (tool). When a `do` is itself such a body, its `while` starts a line only if the whole `do` does
  not fit on the line of the header (tool).
- Braces are added only by the rewrite that adds them. With `add-braces = false`, a body without
  braces follows its header on the same line if it fits there on one line, and otherwise starts the
  next line at +1 indent (tool). An empty statement always starts the next line (tool). After a `//`
  comment that ends the header's line the body is at +1 indent too, which is a listed departure.
- The parentheses of an `if`, a `while` and a `do` have no line break of their own after the `(` or
  before the `)`. What a `synchronized` locks goes to the next line at a continuation when it does
  not fit (tool).
- A `for` header that does not fit breaks after each `;`, all together, with the later parts at a
  continuation (tool). A part that is left out leaves its `;`, and one space stands after each `;`,
  also before the `)` (tool). What the first part declares or sets goes one to a line, at a
  continuation from the later parts, when it does not fit (tool). Several updates are filled, with a
  further continuation, and one after another that takes several lines starts a line (tool). They
  are not filled when a comment is among them.
- An enhanced `for` breaks before the name of its variable when that does not fit (tool), and after
  its `:` (§4.5.1, item 2), which has a space on both sides (§4.6.2, item 4).
- The annotations before the first keyword of a variable in a header are on its line. When they do
  not fit there with the variable, its type starts the next line at a continuation, and if they do
  not fit on one line among themselves, each has its own (tool). In an enhanced `for` that
  continuation is a listed departure.
- A label is on a line of its own, with its statement on the next line at the same indentation
  (tool).
- `return`, `throw` and `yield` are followed by their expression after one space, and break only
  inside it, but for a text block after a `return` or a `yield`, as said below. An `assert` breaks
  before its `:`, at a continuation (tool).

#### Switch and try

- The content of a switch block is at +1 indent, and each label starts at that indent (§4.8.4.1).
- In a switch with colons, a line break follows the colon of each label, and the statements of a
  group are at a further +1 indent (§4.8.4.1).
- In a switch with arrows, a rule is on one line if it fits. An expression that does not fit starts
  the next line at a continuation, right after the arrow, and no other break stands next to the
  arrow (§4.5.1, item 5; §4.8.4.1). A `throw` is treated as an expression is (tool). A block after
  the arrow has its lines at +1 indent from the label (§4.8.4.1).
- A switch expression is laid out as a switch statement (§4.8.4.4).
- A label that does not fit breaks before its guard, and when the rest still does not fit, after
  each comma (tool). The later lines are at a continuation indent (§4.5.2). A `:` that a comment
  puts on a line of its own is at the indentation of the label (tool).
- Empty lines between labels are kept, at most one, and so are those between the statements of a
  group. One after the `{` or after a label is removed, unless a comment is next (tool). An empty
  `switch` has its `{` and its `}` on two lines (tool).
- In a switch with colons, a block after a label starts a line, as any block that is a statement
  does (§4.1.2, exception).
- A comment above a label is at the indentation of the label, and one after the last label or
  statement, before the `}`, is where the statements of a group are (tool).
- One resource of a `try` stays on its line, and two or more go one to a line at a continuation
  (tool). A `;` after the last one has a space after it (tool).
- The parameter of a `catch` goes to the next line, at a continuation, when it does not fit, and
  after that breaks before its name (tool). One of several types stays on the line of its `(` and
  has a line for each type, each later one starting with its `|` at a continuation. The name goes to
  the line after the last type when the two do not fit on one (tool).
- The annotations of a resource and of the parameter of a `catch` are laid out as those of a
  variable in a `for` are. When one has an argument, those before the first keyword always go one to
  a line, and the rest to the next (tool), but not before several types (tool).

#### Operators

- A binary operator, an assignment operator, and the `?` and `:` of a conditional have one space on
  each side (§4.6.2, item 4). A unary operator has none between it and its operand, unless it is a
  sign before another unary operator (tool).
- A line breaks before an operator that is not an assignment, and after one that is (§4.5.1, items 1
  and 2). The break at the higher level of the syntax is taken first (§4.5.1), and each line after
  the first is at a continuation from the line the expression starts on (§4.5.2). Only a comment
  breaks a line after a `(` or after a unary operator, and the next line is then not indented for it
  (tool).
- A run of operators of one precedence stays on one line or breaks before every operator in it, all
  together (tool). When every operand is at most nine columns wide, as many go to a line as fit
  (tool), but not when a comment is among them, which is a listed departure. A conditional that
  breaks puts its `?` and its `:` each at the start of a line (§4.5.1, item 1; tool).
- A cast has one space after its `)` (§4.6.2, item 5), and breaks there (tool). `instanceof` breaks
  before the keyword (§4.5.1, item 1), and once more after it when the type does not fit there
  (tool).
- A break inside the first operand, the condition, or the target of an assignment is at a further
  continuation, so that it is not taken for one of the whole expression (tool).
- Grouping parentheses are never added and never removed (§4.7).

#### Calls and chains

- A method's name stays attached to its `(` (§4.5.1, item 3). Arguments are laid out as the lists
  under "Types and lists" are (tool).
- No space stands around a `.` or a `::` (§4.6.2, item 4), and a break comes before either (§4.5.1,
  item 1).
- A chain that does not fit breaks before every `.`, all together, at a continuation, with the
  arguments of each call at a further one (tool). These dots do not break with the others:
  - Those of a type's name, up to the one after it. As many of them go to a line as fit. "Modules"
    says which names are taken for a type's. The formatter tells them by their letters alone.
  - The first one after `this` or `super`, unless what comes next does not fit. It does break with
    the others when a call of `stream`, `parallelStream` or `toBuilder` is the chain's only one that
    no index follows. After any other name or call, those that so little is before that a break
    saves nothing, by the widths that "Modules" gives, unless the start is written like a type's
    name. With its arguments a call counts in full, as in `ab().c()`.
  - Those up to a call of `stream`, `parallelStream` or `toBuilder`, if the line has room for them.
    When the chain ends in such a call, or has no `.` that breaks with others, the arguments of each
    call are at a continuation from the line that its name is on.
- A chain whose only call has a `.` before it breaks before a `.` only where what comes next does
  not fit, and goes on after the call with one line for each `.` (tool). A call that an index
  follows does not count as one, and a `.` after a part that has several lines breaks too.
- After a literal, a cast, parentheses or an object creation without a body, such a chain goes to a
  line of its own as a whole, unless the call comes first and more follows it. Its later lines are
  at a further continuation. So does one with a call of `stream`, `parallelStream` or `toBuilder`
  (tool). Where a comment that starts that line has the first `.` right after it, the `.` stays
  there, and the others break. After a line comment, so does the tool. After a documentation comment
  the tool breaks before the first `.` too, which is a listed departure that the maintainer decided.
- When a chain starts with a call whose name has four letters or fewer and that has one argument,
  that argument stays after the `(`, as in `when(a.b()).c()` (tool). It does not in a chain with a
  call of `stream`, `parallelStream` or `toBuilder`, or when the name is written like a type's.
- An index breaks after its `[`, at a continuation from the line of the chain's start. The `[` stays
  with what is before it (tool).
- The type arguments of a call stay with its name. When they do not fit, the name goes to the next
  line, at a continuation from the `.`. As many of them go to a line as fit (tool).
- An object creation is laid out as a call, and the body of an anonymous class as a class body,
  indented from the line the expression starts on (§4.1.2). In `a.new B()`, the break before the `.`
  adds no indentation (tool).

#### Lambdas, method references, arrays and patterns

- A lambda's arrow has one space on each side (§4.6.2, item 4). No break stands next to the arrow,
  except right after it when the body is one expression without braces (§4.5.1, item 5). Such a body
  goes to the next line, at a continuation, when it does not fit after the arrow.
- A lambda's block starts on the arrow's line and is laid out as any block (§4.1.2). With nothing in
  it, it is `{}` (tool).
- The parameters of a lambda in parentheses go one to a line when they do not fit. The first stays
  after the `(`, and the others are at a continuation. When an annotation of a parameter has an
  argument, each of the annotations that start the parameter has a line of its own, with the rest of
  it at a continuation (tool).
- A lambda that is a call's only argument stays on the call's line when its start fits there, and
  the lines after that are indented from that line, not from the lambda (tool). One that gives an
  expression does so only when it does not fit on a line of its own either. It does not stay in
  these places (tool):
  - In parentheses or after a cast.
  - In a call that starts the condition of an `if` or a `while`, the selector of a `switch` or the
    first part of a `for`, unless the call's `.` starts a line.
  - With a block, in a call on the first line of a chain that goes on after the call, or in an
    object creation that has a body or that a chain goes on after. An expression stays there. After
    a call it is one continuation further.
- A method reference that does not fit breaks before its `::`, at a continuation. The later lines of
  what is before the `::` are at one more (tool).
- The values of an array that fit are on one line, with no space inside the braces (tool; §4.6.2,
  item 9 leaves the space open). Those that do not fit are laid out as a block, at +1 indent
  (§4.8.3.1): on one line, or as many to a line as fit when each is at most nine columns wide, or
  else one to a line (tool). In an annotation, values that are not all so short go one to a line
  right away (tool). A comma after the last value always gives the values lines of their own (tool).
  Among values that are filled, one after an array of several lines starts a line (tool). The value
  of a variable's array starts on the line of the `=` (tool).
- Short values and short arguments that do not fit on one line go one to a line, and not as many as
  fit, when a comment has a line of its own among them or before the first (tool). A `//` comment
  before a comma does not count.
- An array's values that the input wrote in rows keep the rows, also when they would fit on one line
  (tool). They are in rows when all of this holds:
  - Each line starts at the column of the first value, or further right, where it goes on with the
    row before it.
  - Each row has as many values as the first, but for the last, which may have fewer. At least two
    are complete.
  - The first row has two values that are no arrays, those in an array included.
  - The values that start the rows are all of one kind, such as a name, a call, a string or a sum,
    and in each other column more than half of the rows have one kind. A sign does not count. While
    long strings are split, strings joined by `+` count both as a sum and as a string, because a
    string that is split in a row becomes such a sum. That is a listed departure.
  - No whitespace that is written as a Unicode escape is before the first value, between two or
    before the comma after the last.
  - No `//` comment is before a comma. That is a listed departure: a filled list with such a comment
    can look like rows, and at a narrow width a second run would change it.
- The arguments of a call or an object creation keep their rows too, if each has exactly two (tool)
  and no `//` comment is before a comma. The second is a listed departure, as for the values of an
  array.
- An item that does not fit in its row starts a line, and so does one after an item that takes
  several lines. Such lines are at a continuation, those of the first item included (tool).
- Rows of an array that start with arrays stay when each of them fits on its line. When one does not
  fit, or something in it takes several lines, each item of all the rows is on a line of its own, at
  the column of the first. A comment of several lines does that as well, unless it ends its line
  after a comma or after the `{`, as it does when it starts its line and another comment follows it.
  A documentation comment between the rows does not, because it has lines of its own. An array
  creation with values is an array here. Values that the input has one to a line, the first of them
  an array, stay so when they do not fit on one line, or have such a comment of several lines. That
  holds also when each is short, and an empty line before a comment among them keeps them so when
  they would fit.
- The lengths in an array creation go to the next line, at a continuation, when they do not fit, as
  many to a line as fit. A line starts before one that follows a length with several lines (tool).
- The opening `"""` of a text block starts a line (§4.8.9), after a `return` and a `yield` too,
  where it is at a continuation. That is a listed departure. It stays on the line of an operator, a
  grouping `(`, a `case` or a `throw` that starts the line (tool). Its content is moved to the
  indentation of the line that the `"""` is on (tool). The closing delimiter is on a line of its own
  at the same indentation (§4.8.9), and a `;`, a `,` or a `)` after it stays there, where a call
  goes to the next line (tool). When the content is at the left margin, all of the block is, and its
  `"""` starts a line (tool). The same holds when the line that the `"""` is on has no indentation,
  as after a region that ends in it. Where the closing delimiter ended the last line of content, a
  `\` is written at the end of that line, after the whitespace there is removed, so that the string
  gains no line terminator (tool; section 3.10.7 of the Java Language Specification). "Further
  rewrites the tool makes" says which blocks are moved and why this is safe.
- A record pattern's parts go one to a line, at a continuation, when they do not fit. A pattern of a
  type is laid out as a parameter is (tool).
- No literal is changed, except by a rewrite that "The rewrites beyond layout" lists.

#### Documentation comments

These rules apply when `format-doc-comments` is `true`. A traditional comment is one written between
`/**` and `*/`.

- A traditional comment is written as `/**` on a line, then one line for each line of text, each
  starting with a star under the first star and one space, then `*/` on a line. A comment whose
  whole text fits on one line with its markers, and that has no block tag, is written on one line
  (§7.1.1; tool, for choosing the short form whenever it is allowed).
- Text is filled: its lines are joined and broken again where the next word does not fit (tool). A
  word is never split.
- In a traditional comment, one line that holds only the star stands between two paragraphs and
  before the first block tag. Each paragraph but the first has `<p>` right before its first word. No
  `<p>` stands before another block element, such as a list or a table (§7.1.2).
- A block tag's later lines are at +4 from its `@` in a traditional comment, and at exactly +2 in a
  Markdown comment (§7.1.3).
- In a Markdown comment each line starts with `///` and one space, a line that holds only `///`
  stands between two paragraphs, and no `<p>` is added (§7.1.1, §7.1.2).
- In a Markdown comment a heading that starts with `#`, code between fences and a table have an
  empty line before and after them (tool), but not in a list or in what counts as the summary, where
  it could change the page. Any other block has one where the file has one. No empty line is between
  two block tags, unless such a block ends the first (tool).
- In a Markdown comment one space is after the marker of an item and after the `>` of a quote. The
  later lines of an item are under its text. A `<br>` ends its line (tool).
- Block tags keep their order, unless the rewrite that sorts them is on. A tag with no description
  is kept, though §7.1.3 asks for none.
- An empty line starts a new paragraph after text, and only there: after a list, a table or
  preformatted text no `<p>` is added (tool), and an empty line inside an inline tag or an element's
  tag is white space.
- `<br>` ends its line (tool). `<p>` and `<br>` without attributes are written in this way whatever
  their case, and one before the first word goes if it is a `<p>` (tool).
- A list, `<ul>`, `<ol>` or `<dl>`, has its tags on lines of their own, with an empty line before
  and after it. Its items, `<li>`, `<dt>` and `<dd>`, each start a line at +2 from it. The later
  lines of an item go past its tag, so at +4 from `<li>`, and what is in an item is laid out from
  there. In a list and in the text of a block tag no line is empty, but one after a list (tool).
- A heading and a block quote have an empty line before and after them. The tags of a block quote
  are on lines of their own (tool). An empty line before the end tag of a heading is white space.
- Preformatted text, a table and a snippet have an empty line before and after them, and an HTML
  comment has lines of its own (tool).
- Preformatted text, code, tables and snippets are copied as written. So is the text of an inline
  tag that the JDK of the file's version does not know, as the maintainer decided. In a file read as
  Java 17, `{@snippet}` is such a tag, and a reflow must not join the lines of its body.
- From Java 25 the JDK takes the white space that all lines of a comment start with for no content,
  so preformatted text is written without it. Before Java 25 it is a part of the text, and stays.

#### Modules

- Each annotation of a module is on a line of its own (§4.8.5.2).
- Each directive is on a line of its own. Directives keep their order, unless the rewrite that sorts
  them is on. One blank line stands between two directives of different kinds, and none between two
  of the same kind (§3.5.1; tool, for input that is not in the guide's order).
- The names after `to` and after `with` go one to a line at a continuation, also when there is one
  (tool).
- A name that does not fit breaks before a `.` (§4.5.1, item 1). When there are several, it breaks
  before every one, but for those that so little is before that a break saves nothing: at an indent
  of 2, the first when four characters or fewer are before it. At a wider indent the widths up to
  each of the first dots, added up, may be a continuation and one more (tool).
- When a part of such a name is written like the name of a type, what goes up to it, the nested
  types after it and one part more fill the lines instead, and only the dots after them break
  together. A part is written like that when its first letter is uppercase and it has a lowercase
  letter or is one character long. It does not count after a part such as `aB`, or after one such as
  `AB` that a part in lowercase follows (tool).
- A comment after the `{` stays on its line, with no empty line after it (tool). One before a
  directive or before the `}` is indented as a directive is, and an empty line that the file has
  beside it stays.
- Where a comment breaks the line of a directive, what is after it is at a continuation (§4.5.2).

### Departures from google-java-format

The table lists the departures that are decided. Each follows from a decision of the product
document or of the maintainer that "Already decided" records, and the tool's side of each was seen
in a run for this document. A further departure is found by running the tool, proposed to the
maintainer, and added to the table when it is approved. A departure whose reason starts with "Not
followed yet" is one the maintainer listed before deciding it. Its row goes when Ferrocup follows
the tool, and gets its reason when it is kept.

| Name                             | Input                                                                                                                                                                                                                                                                                                                                                                                               | google-java-format 2.0.0 gives                                                                                                                                                                                          | Ferrocup gives                                                                                                                                        | Reason                                                                                                                                                 |
| -------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `line-ending`                    | A file whose line ending is not the configured one                                                                                                                                                                                                                                                                                                                                                  | The line ending the file has, and in a file with two kinds, the one it finds first                                                                                                                                      | The configured line ending                                                                                                                            | The product document decides it                                                                                                                        |
| `region`                         | Code between the two markers                                                                                                                                                                                                                                                                                                                                                                        | The code formatted like any other, and a space after the `//` of a marker                                                                                                                                               | The code as written, with the configured line ending, and the marker as written                                                                       | The product document decides it                                                                                                                        |
| `line-unit`                      | A line with a character outside the Basic Multilingual Plane                                                                                                                                                                                                                                                                                                                                        | A break where the count of UTF-16 code units passes the limit                                                                                                                                                           | A break where the count of Unicode code points passes it                                                                                              | The guide and the tool disagree, and the maintainer decided for the guide                                                                              |
| `long-line-comment`              | A `//` comment after code on its line that is longer than the line                                                                                                                                                                                                                                                                                                                                  | The comment cut, with the rest on lines below it, and code that it broke joined again where that then fits                                                                                                              | The comment as written, and code before it broken as for any comment, also when that gains nothing                                                    | The tool's result can change on a second run. The maintainer decided                                                                                   |
| `requires-modifiers`             | `requires static transitive`                                                                                                                                                                                                                                                                                                                                                                        | The two modifiers as written                                                                                                                                                                                            | `requires transitive static`, while `reorder-modifiers` is on                                                                                         | The maintainer decided to follow the guide                                                                                                             |
| `final-sealed`                   | A `final` beside a `sealed` or a `non-sealed`, which no program has                                                                                                                                                                                                                                                                                                                                 | `sealed final`                                                                                                                                                                                                          | `final sealed`, while `reorder-modifiers` is on                                                                                                       | The guide and the tool disagree, and the guide comes first (§4.8.7)                                                                                    |
| `import-comment-below`           | A `//` comment on a line of its own between two imports, or a comment on one right above the first                                                                                                                                                                                                                                                                                                  | The comment moved with the import above it, and one above the first left there                                                                                                                                          | The comment moved with the import below it                                                                                                            | The maintainer decided                                                                                                                                 |
| `import-comment-refused`         | A block comment after an import or between two, a comment that follows a blank line among the imports, or a comment inside an import's name                                                                                                                                                                                                                                                         | The file refused. While `sort-imports` is off, the lines after a comment inside the name not indented                                                                                                                   | The file formatted                                                                                                                                    | The tool refuses a file that Ferrocup must format, and the maintainer decided                                                                          |
| `switch-label`                   | The label of a switch with colons that has a guard or does not fit                                                                                                                                                                                                                                                                                                                                  | Its later lines and its guard, always on a line of its own, at the label's own indentation                                                                                                                              | On one line if it fits, and otherwise its later lines and its guard at a continuation indent                                                          | The maintainer decided to follow the guide                                                                                                             |
| `guide-rewrites`                 | Code that one of the six rewrites that the guide asks for changes                                                                                                                                                                                                                                                                                                                                   | The code laid out as written                                                                                                                                                                                            | The rewrite made, while its option is on                                                                                                              | The maintainer decided to follow the guide                                                                                                             |
| `text-block-whitespace`          | A text block whose lines start with different whitespace                                                                                                                                                                                                                                                                                                                                            | The content moved                                                                                                                                                                                                       | The block as written                                                                                                                                  | The maintainer decided                                                                                                                                 |
| `text-block-after-return`        | A `return` or a `yield` of something that starts with a text block                                                                                                                                                                                                                                                                                                                                  | The opening delimiter on the line of the keyword, and the content at the indentation of the keyword                                                                                                                     | The opening delimiter on the next line, and the content level with it, at a continuation                                                              | The maintainer decided to follow the guide, which has the delimiter start a line                                                                       |
| `text-block-in-parentheses`      | A value in parentheses that starts with a text block at the left margin                                                                                                                                                                                                                                                                                                                             | The opening parenthesis on the line of the `=`, and the block after it                                                                                                                                                  | A line break after the `=`, the parenthesis on a line of its own at a continuation, and the block after it                                            | Hardly any code has it, and to follow the tool takes a rule for this place alone                                                                       |
| `java-lang-import`               | A single-type import of a class of `java.lang` whose name the file uses                                                                                                                                                                                                                                                                                                                             | The import removed                                                                                                                                                                                                      | The import kept                                                                                                                                       | Removing it can change which class the name means, and the maintainer decided that the formatter changes nothing the program does                      |
| `doc-comment-owner`              | A documentation comment that would document something else once a semicolon or an import is removed, or the imports are sorted                                                                                                                                                                                                                                                                      | The rewrite made, or the file refused                                                                                                                                                                                   | The rewrite left out                                                                                                                                  | It would change what the program's class files say, and the maintainer decided                                                                         |
| `java-8-static-import`           | At Java 8, a static import that names a type the file declares, not in the style's order                                                                                                                                                                                                                                                                                                            | The imports sorted                                                                                                                                                                                                      | The imports in the order written                                                                                                                      | javac 8 can refuse the sorted file, and the maintainer decided                                                                                         |
| `java-8-member-import`           | At Java 8, an import that may be of a member of a type, where the style's order would change which imports are above it, or that is unused                                                                                                                                                                                                                                                          | The imports sorted, and the unused one removed                                                                                                                                                                          | The imports in the order written, and the unused one kept                                                                                             | javac 8 reads such a type before it knows what the class inherits, so it can refuse the file, or give a name another meaning                           |
| `switch-empty-statement`         | An empty statement that is the only statement of a `switch` group                                                                                                                                                                                                                                                                                                                                   | The `;` removed                                                                                                                                                                                                         | The `;` kept                                                                                                                                          | Without it, code with a pattern label does not compile, and the maintainer decided                                                                     |
| `constant-body-semicolon`        | The first `;` of the body of an enum constant, where something is after it                                                                                                                                                                                                                                                                                                                          | The `;` kept                                                                                                                                                                                                            | The `;` removed                                                                                                                                       | The tool removes it from the body of any other class                                                                                                   |
| `comment-mark`                   | A comment that starts with `$NON-NLS-` and a digit, or with `noinspection`, after a field, a local variable, a parameter, an assignment or a call, on its line                                                                                                                                                                                                                                      | A space after the `//`                                                                                                                                                                                                  | The comment as written                                                                                                                                | Eclipse and IntelliJ IDEA read the comment, and the tool itself leaves it as written on a line of its own and after a `return`. The maintainer decided |
| `doc-comment-stars`              | A documentation comment between `/**` and `*/` with a line that has no star, while `format-doc-comments` is off                                                                                                                                                                                                                                                                                     | A star put before the line, and the stars lined up                                                                                                                                                                      | The comment moved as one block, with no star added or lined up, and an empty line left empty                                                          | A star that is not in the file is more than whitespace, and the option is off. The maintainer decided                                                  |
| `comment-before-brace`           | A block comment that starts a line and has a `}` after it on that line                                                                                                                                                                                                                                                                                                                              | The `}` on the line of the comment                                                                                                                                                                                      | The `}` on a line of its own                                                                                                                          | Section 4.1.2 of the guide has a line break before the `}`, and the maintainer decided to follow it                                                    |
| `three-slashes`                  | A `///` comment that documents nothing, which each does before Java 23, after code on its line, in a list or before a declaration                                                                                                                                                                                                                                                                   | On JDK 25 and 27, the comment on a line of its own, a list with one not filled, and one before a declaration filled as documentation. On JDK 21, the layout of a `//` comment                                           | The layout of the same comment with `//`                                                                                                              | A `///` that is no documentation is a line comment, whatever the JDK that a tool runs on reads. The maintainer decided                                 |
| `four-slashes`                   | A comment that starts with four slashes or more, after code on its line                                                                                                                                                                                                                                                                                                                             | A space after the first two in most places, as in `// // a`, and the comment left on its line                                                                                                                           | The comment as written, and from Java 23 on lines of its own when it documents the declaration after it                                               | From Java 23 the JDK reads it as that declaration's documentation, as it does a `///`, which the tool moves too. The maintainer decided                |
| `markdown-line-break`            | Two spaces that end a line of a `///` comment, from Java 23                                                                                                                                                                                                                                                                                                                                         | The spaces removed                                                                                                                                                                                                      | The spaces kept                                                                                                                                       | They are a line break in Markdown, so javadoc would write other documentation. The maintainer decided                                                  |
| `doc-comment-code`               | Code or preformatted text in a documentation comment, or a value of an attribute with white space                                                                                                                                                                                                                                                                                                   | Code broken and joined as words are, also in brackets and right after the name of a `{@literal`, a `{@code` moved up to its `<pre>`, and the indentation that all its lines share taken away                            | The text as written, and a line break before code that does not fit                                                                                   | The style copies code as written, and the documentation tool shows the white space of preformatted text.                                               |
| `doc-comment-spaces`             | In a documentation comment, a word that ends a line with a hyphen, a space right after `<a href="b">`, or a `<code>` or `</code>` with no white space beside it, near the end of a line                                                                                                                                                                                                             | The next word joined to the first, the space taken away, or a line break right beside the tag                                                                                                                           | A space in the first two places, and a line break only where white space is                                                                           | The page shows it.                                                                                                                                     |
| `doc-comment-margin`             | A documentation comment whose text starts with a star, as in `/** * a */`, or a lone star before its `*/`                                                                                                                                                                                                                                                                                           | One star kept as text                                                                                                                                                                                                   | The text without it                                                                                                                                   | The documentation tool takes the stars that a line starts with for no text.                                                                            |
| `doc-comment-end-tag`            | Text after a `</p>` and an empty line, with no `<p>` before it                                                                                                                                                                                                                                                                                                                                      | The text joined to the paragraph before it                                                                                                                                                                              | A paragraph of its own                                                                                                                                | Joined, the page would show one paragraph for two.                                                                                                     |
| `doc-comment-moved`              | A documentation comment that cannot be laid out without changing what it says, or whose lists are too deep                                                                                                                                                                                                                                                                                          | The comment laid out, with a block tag, white space or a paragraph that was not there                                                                                                                                   | The comment with its lines moved together, and its text as written                                                                                    | The documentation tool would show something else, and deep lists would give the square of their size.                                                  |
| `doc-comment-type-parameter`     | Several spaces, or a line break, between `@param` and the `<T>` of a type parameter                                                                                                                                                                                                                                                                                                                 | The white space kept, or the `<T>` at the start of a line                                                                                                                                                               | One space                                                                                                                                             | It looks like a slip, because the tool fills the space before any other name.                                                                          |
| `doc-comment-at-sign`            | Before Java 21, an `@` in the label of an inline tag that does not fit on the line of the `{@`                                                                                                                                                                                                                                                                                                      | The line broken between the two, also where javadoc then ends the tag and reads a block tag                                                                                                                             | The two on one line                                                                                                                                   | What the comment says comes first                                                                                                                      |
| `annotation-after-keyword`       | A `Nullable` or a `NonNull` that the tool takes for a part of a type, after a keyword of a class or a constructor                                                                                                                                                                                                                                                                                   | A line break before the annotation and one after it                                                                                                                                                                     | `public @Nullable class A`, as for any other annotation                                                                                               | It looks like a slip, because no type is after the annotation                                                                                          |
| `annotation-before-variables`    | A declaration of several variables that wraps, with a `Nullable` or a `NonNull` that stays with the type                                                                                                                                                                                                                                                                                            | The type at the column of the annotation, with the first variable beside it                                                                                                                                             | The type at a continuation, and each variable on its own line                                                                                         | A continuation line is indented (§4.5.2). The maintainer decided                                                                                       |
| `annotation-before-varargs`      | A variable arity parameter with such an annotation, whose type and `...` do not fit on the line                                                                                                                                                                                                                                                                                                     | The `...` on a line of its own                                                                                                                                                                                          | The `...` on the line of its type                                                                                                                     | The `...` is a part of the type. The maintainer decided                                                                                                |
| `annotation-argument-comment`    | A `//` comment after the only argument of an annotation                                                                                                                                                                                                                                                                                                                                             | `@A(1 // b`, and the `)` at the start of the next line                                                                                                                                                                  | The argument and the `)` each on a line at a continuation                                                                                             | The tool does that when there are several arguments, and in a call                                                                                     |
| `module-comment-indent`          | A comment before the `}` of a module, or one inside a directive that ends its line                                                                                                                                                                                                                                                                                                                  | The comment, or the rest of the directive, not indented                                                                                                                                                                 | A comment indented as a directive is, and the rest of the directive at a continuation                                                                 | The guide indents both (§4.2, §4.5.2 and §4.8.6.1), and the tool does so in the body of a class                                                        |
| `blank-line-between-fields`      | A blank line between two fields that each declare several variables                                                                                                                                                                                                                                                                                                                                 | The blank line removed                                                                                                                                                                                                  | The blank line kept                                                                                                                                   | The guide leaves such a line to the author (§4.6.1), and the tool keeps it between any other two fields                                                |
| `array-brackets`                 | An array type whose name or type arguments do not fit, or `[]` after the name of one of several variables that do not fit, or before the `default` of an annotation's element whose array ends in a `,`                                                                                                                                                                                             | The `[]` on a line of its own, and the type arguments indented further                                                                                                                                                  | The `[]` right after the `>`                                                                                                                          | The brackets belong to the type, and a line of their own makes them harder to see                                                                      |
| `bound-after-a-long-one`         | Bounds joined by `&` where one takes several lines                                                                                                                                                                                                                                                                                                                                                  | The `&` after it on a new line, also when it fits                                                                                                                                                                       | The `&` on the line of the `>`, when it fits                                                                                                          | One rule for each bound                                                                                                                                |
| `comment-among-arguments`        | A comment among the updates of a `for` or among short operands, or a block comment among short arguments or an enum's types that is not a short one of one line right before one of them, that do not fit on a line, or a short block comment among arguments that ends in `=` and is no plain name, or a `//` comment of a few columns on a line of its own right before a short argument or value | The lines filled                                                                                                                                                                                                        | One to a line                                                                                                                                         | A filled list with such a comment could change on a second run                                                                                         |
| `unusual-names`                  | A qualified type, or the name of a declaration's annotation, that does not fit, whose names do not follow Java's conventions, such as a class named `URL`                                                                                                                                                                                                                                           | A line for each name, or other breaks, by the case of the letters                                                                                                                                                       | As many names to a line as fit, as for any other                                                                                                      | The layout does not depend on how a name is spelled                                                                                                    |
| `comment-in-an-annotation`       | A comment in the qualified name of an annotation, or right after that name and before the arguments                                                                                                                                                                                                                                                                                                 | The name also broken where it has no comment, and an only argument on a line of its own                                                                                                                                 | The name broken only where a comment in it breaks it, and the argument beside the `(`                                                                 | A comment can break the lines, and a second run could then change them                                                                                 |
| `moved-empty-line`               | An empty line between two empty statements, in the braces of an empty block that become `{}`, or in a header, a call or the arguments of a class with a body, when that goes on one line, or a line break on each side of a parenthesis that is removed from a lambda, beside a comment                                                                                                             | The empty line removed, and one added at a later place, such as before a comment or a `}`, or after a header's `{` or a call                                                                                            | The empty line kept between the statements and removed from all the others, and none added                                                            | An empty line stays where its author put it, or goes                                                                                                   |
| `index-after-an-expression`      | An index after parentheses, a cast, `new int[] {b}` or `a.new B()`, when the chain does not fit                                                                                                                                                                                                                                                                                                     | A line break before the `[`, with what follows the `]` on its line                                                                                                                                                      | A line break after the `[`, and one before the next `.`                                                                                               | An index after a name breaks like that                                                                                                                 |
| `type-after-an-expression`       | A chain that does not fit, where a name written like a type's follows a literal, a cast, parentheses or an object creation                                                                                                                                                                                                                                                                          | The name kept on the line of what is after it, and the later lines indented further                                                                                                                                     | A line for each `.`, as after any other name                                                                                                          | No type can be there                                                                                                                                   |
| `markdown-code`                  | Code between backticks, or HTML, in a `///` comment                                                                                                                                                                                                                                                                                                                                                 | It broken and joined as words are, and `<br/>` written as `<br>`                                                                                                                                                        | It copied as written                                                                                                                                  | The page can show its white space, and the text of `<pre>` does                                                                                        |
| `markdown-heading`               | A heading of a `///` comment that is longer than the line                                                                                                                                                                                                                                                                                                                                           | The heading broken, so that its end is a paragraph                                                                                                                                                                      | The heading as written                                                                                                                                | It would say something else                                                                                                                            |
| `markdown-lines-in-a-list`       | A heading, code between fences or a table in a list of a `///` comment                                                                                                                                                                                                                                                                                                                              | An empty line before and after it                                                                                                                                                                                       | No empty line where the file has none                                                                                                                 | One puts space between the items of the list on the page                                                                                               |
| `markdown-list-in-a-tag`         | A list that starts on the line after a block tag of a `///` comment, with each item as far in                                                                                                                                                                                                                                                                                                       | The items one under the other                                                                                                                                                                                           | The later items in the first                                                                                                                          | The JDK takes the white space before the first item away, so that is how it reads the list                                                             |
| `markdown-moved`                 | A `///` comment that cannot be laid out without a risk to what it says                                                                                                                                                                                                                                                                                                                              | The comment laid out                                                                                                                                                                                                    | The comment only re-indented                                                                                                                          | What it says comes first                                                                                                                               |
| `markdown-left-alone`            | A `///` comment with an underlined heading, a line across the page or the definition of a link                                                                                                                                                                                                                                                                                                      | The comment as written                                                                                                                                                                                                  | The comment laid out                                                                                                                                  | Nothing in it is at risk                                                                                                                               |
| `markdown-spaces`                | More than one space after the marker of an item in a `///` comment, or one letter right after the `///`                                                                                                                                                                                                                                                                                             | Some of the spaces kept in the first item, or no space                                                                                                                                                                  | One space                                                                                                                                             | All items and all comments are laid out in one way                                                                                                     |
| `markdown-summary`               | What can be the summary of a `///` comment: all up to the first empty line, and more after some lines, with a heading, code or a table in it, or a line or a word in it that starts with `*`, `_`, `+`, `-`, `=`, `#` or `.`, or with empty lines around it                                                                                                                                         | An empty line around such a block, one empty line for several and none at the start, and a line that breaks before such a word or no longer does                                                                        | The empty lines of the file, and a line that starts with such a word only where the file has one                                                      | The JDK can end the first sentence at each of them, so the summary could change. The maintainer decided that where it ends is not worked out           |
| `markdown-item-mark`             | A word in the text of a `///` comment, such as `1)`, `32.` or `-`, that could start an item of a list if it came to start a line                                                                                                                                                                                                                                                                    | A line break before the word                                                                                                                                                                                            | A line break before the word before it                                                                                                                | At the start of a line it can start a list, and the rule is the same where it would be text there too. The maintainer decided                          |
| `markdown-snippet`               | A `{@snippet}` in a `///` comment with text around it                                                                                                                                                                                                                                                                                                                                               | An empty line before and after it                                                                                                                                                                                       | The text on lines of its own, without an empty line                                                                                                   | On the line that a snippet ends on, the JDK reads no Markdown, and an empty line makes another paragraph                                               |
| `markdown-reference`             | A reference with a space in it, such as `[List#of(Object, Object)]`, that does not fit on the line                                                                                                                                                                                                                                                                                                  | The line broken in it                                                                                                                                                                                                   | The line broken before it                                                                                                                             | The JDK takes one on two lines for no reference. One that the file has on two lines stays on them                                                      |
| `markdown-several-variables`     | A `///` comment before a field that declares several variables                                                                                                                                                                                                                                                                                                                                      | The comment as written                                                                                                                                                                                                  | The comment laid out                                                                                                                                  | It documents each of the variables                                                                                                                     |
| `rows-of-arrays`                 | Rows of an array that start with arrays, where one does not fit on its line or something in it takes several lines. Values one to a line, the first of them an array, that are short and do not fit on one line, or have a comment among them that is of several lines or after an empty line                                                                                                       | Only that row split. A second run most often splits the others too, but fills lines with short values, does not break at the comment, and leaves what follows an array that holds only a comment on the line of its `}` | All the rows split at once, each item on a line of its own, and such values left one to a line                                                        | The maintainer decided on the split rows. A second run changes nothing, for which such values have to stay as they are                                 |
| `rows-of-strings`                | Values or arguments in rows, some of which are strings joined by `+` in a column of strings, as a string is once it is split                                                                                                                                                                                                                                                                        | The rows lost. A first run that splits the string keeps them, and a second run loses them                                                                                                                               | The rows kept                                                                                                                                         | A string split in a row is such a sum the next time, and a second run changes nothing                                                                  |
| `rows-after-an-operator`         | Values in rows, or arguments in rows of two, whose first has an operator or a separator of several characters before it on its line, such as `->`, `==`, `::`, or the `>>` of a type                                                                                                                                                                                                                | The rows lost                                                                                                                                                                                                           | The rows kept                                                                                                                                         | It looks like a slip, because the tool keeps them after any other token and where the first starts a line. The maintainer decided                      |
| `comment-after-an-arrow`         | A `//` comment after the `->` of a lambda that gives an expression                                                                                                                                                                                                                                                                                                                                  | The expression at the indentation of the line of the `->`                                                                                                                                                               | The expression at a continuation from there, and the lambda after an `=` on a line of its own                                                         | The expression is then indented as it is when it does not fit                                                                                          |
| `comment-beside-a-brace`         | A block comment after the `{` of an array's values, one before a comma that ends them, or a comment on a line of its own before the `}`                                                                                                                                                                                                                                                             | `{/* b */ 1}` broken with the comment on its own line, the comma not breaking the lines, or the values left beside the `{`                                                                                              | The values laid out as they are without the comment                                                                                                   | A comment changes nothing about the lines around it                                                                                                    |
| `comment-before-a-lambda`        | A comment on a line of its own before the first argument or value, which is a lambda with one parameter and no parentheses, such as `a -> 1`                                                                                                                                                                                                                                                        | The arguments or values one to a line                                                                                                                                                                                   | On one line if they fit, as before any other first argument                                                                                           | The maintainer decided. The tool does not do so before `() -> 1` or `a + 1`                                                                            |
| `comment-before-a-dot`           | A block comment that starts a line, before a `.` on that line                                                                                                                                                                                                                                                                                                                                       | The comment kept on the line of the `.`                                                                                                                                                                                 | The comment at the end of the line before                                                                                                             | Its place is then the same when the chain fits on a line, and a second run changes nothing                                                             |
| `comment-before-a-comma`         | The values of an array in rows, or arguments of a call or an object creation in rows of two, with a `//` comment before a comma                                                                                                                                                                                                                                                                     | The rows kept, with the comma at a continuation, or at the column of the row where rows start with arrays, and before an argument on a line of its own                                                                  | The list laid out as one in no rows is: filled when what is in it is short, and otherwise one to a line                                               | A filled list with such a comment can look like rows, and at a narrow width a second run would change it. The maintainer decided                       |
| `type-before-class`              | A chain that does not fit and starts with `int.class` or `A[].class`                                                                                                                                                                                                                                                                                                                                | A line break before `.class`                                                                                                                                                                                            | `int.class` kept together                                                                                                                             | It is one literal, as `A.class` is, which the tool keeps together                                                                                      |
| `annotation-in-a-header`         | An annotated variable of an enhanced `for`, when the header does not fit                                                                                                                                                                                                                                                                                                                            | A line break after the annotation, with the type at the indentation of the `for`                                                                                                                                        | A line break only if the annotation and the variable do not fit on one line, with the type at a continuation                                          | The next line stays a continuation of the header                                                                                                       |
| `body-after-a-comment`           | A body without braces, after a `//` comment on the line of its header, while `add-braces` is off                                                                                                                                                                                                                                                                                                    | The body at the indentation of its header                                                                                                                                                                               | The body at +1 indent                                                                                                                                 | At the other place it reads as a statement of its own                                                                                                  |
| `string-refused`                 | A long string that is an operand of `==`, of a cast, or of an operator such as `*`, or that has a neighbor it cannot be joined to                                                                                                                                                                                                                                                                   | The file refused, because the string would be another                                                                                                                                                                   | The string split where the limits allow it, and otherwise as written                                                                                  | The tool refuses a file that Ferrocup must format                                                                                                      |
| `string-join`                    | Neighboring literals, one of them too long, with no white space where two of them meet, that do not fit on a line together                                                                                                                                                                                                                                                                          | Some of them joined into a literal longer than the line                                                                                                                                                                 | Each left a literal of its own                                                                                                                        | A join never makes a literal longer than its line, as the rewrite's limits say                                                                         |
| `string-lines`                   | Literals next to each other in a chain of `+` that does not fit, in which every operand is at most nine columns wide                                                                                                                                                                                                                                                                                | As many to a line as fit                                                                                                                                                                                                | One to a line                                                                                                                                         | Strings are cut after each `\n`, one piece to a line, and a second run would fill the pieces                                                           |
| `string-cut-early`               | A long string that is split, in a branch of a conditional, after `return`, `yield` or `throw`, after the `:` of an `assert`, or in parentheses                                                                                                                                                                                                                                                      | The later pieces cut before the longest line, by up to 8 columns as seen, because a second run moves them to the left and does not cut them again                                                                       | Each piece cut for the place that it is at                                                                                                            | As much as fits stays on a line. The maintainer decided                                                                                                |
| `comment-after-a-string`         | A string that fits on its line, with a comment after it that does not                                                                                                                                                                                                                                                                                                                               | The string split, with what can be moved off the line of the comment                                                                                                                                                    | The string as written                                                                                                                                 | No string is cut for the sake of a comment                                                                                                             |
| `empty-comment`                  | A `//` with nothing after it, where the line with it is exactly as wide as the longest line                                                                                                                                                                                                                                                                                                         | The code broken to make room                                                                                                                                                                                            | The line as written                                                                                                                                   | The line is no wider than the limit, and the tool keeps one with any other comment of that width. The maintainer decided                               |
| `resource-at-the-limit`          | A resource of a `try` that another one follows, where the line with its `;` is exactly as wide as the longest line                                                                                                                                                                                                                                                                                  | The code broken to make room                                                                                                                                                                                            | The line as written                                                                                                                                   | The line is no wider than the limit, and the tool keeps the last resource, or a local variable, of that width. The maintainer decided                  |
| `lambda-after-a-short-name`      | A lambda in a call whose first name has four characters or fewer, where the call starts the condition of an `if`, a `while` or a `switch`, when it does not fit                                                                                                                                                                                                                                     | The lambda and its body indented from the call that holds it                                                                                                                                                            | The body indented from the line of the condition                                                                                                      | Not followed yet: the maintainer listed it while the tool's rule is worked out                                                                         |
| `comment-in-an-index`            | A `//` comment right before the `]` of an index, or right after a `.` that only names are before, ahead of a method's name                                                                                                                                                                                                                                                                          | The comment left beside the `[` or the `.`                                                                                                                                                                              | A line break after the `[` or before the `.`                                                                                                          | Not followed yet: the maintainer listed it while the tool's rule is worked out                                                                         |
| `comment-after-when`             | A `//` comment after the `when` of a `case`                                                                                                                                                                                                                                                                                                                                                         | The expression after the `->` on a line of its own                                                                                                                                                                      | The expression after the `->` on its line                                                                                                             | Not followed yet: the maintainer listed it while the tool's rule is worked out                                                                         |
| `comment-in-a-for-header`        | A `//` comment right before the `)` of a `for` header whose update is empty, or after a declaration that starts the header                                                                                                                                                                                                                                                                          | A line break at each `;`, and after a declaration its `;` indented further                                                                                                                                              | No break at a `;` that the comment does not need                                                                                                      | Not followed yet: the maintainer listed it while the tool's rule is worked out                                                                         |
| `brace-or-comma-after-a-comment` | A `{` or a `,` that a comment puts on a line of its own: the `{` of a method, a constructor, a class or an interface, or a `,` among parameters or record components                                                                                                                                                                                                                                | The `{` or the `,` indented further                                                                                                                                                                                     | The `{` or the `,` under the start of its declaration or of the item before it                                                                        | Not followed yet: the maintainer listed it while the tool's rule is worked out                                                                         |
| `empty-line-before-a-comma`      | An empty line between the arguments of an enum constant, in their parentheses, and the `,` after them                                                                                                                                                                                                                                                                                               | An empty line before the next constant                                                                                                                                                                                  | No empty line                                                                                                                                         | Not followed yet: the maintainer listed it while the tool's rule is worked out                                                                         |
| `comment-stars-after-code`       | A block comment whose later lines start with `*`, after a declaration on its line or inside an expression or a list                                                                                                                                                                                                                                                                                 | The later lines as written                                                                                                                                                                                              | Their stars lined up under the first, as section 4.8.6.1 of the guide has them                                                                        | Not followed yet: the maintainer listed it while the tool's rule is worked out                                                                         |
| `two-unary-minuses`              | `- -` before a literal with a suffix that takes a member, as in `- -1L.a`                                                                                                                                                                                                                                                                                                                           | `--1L.a`, which is another program                                                                                                                                                                                      | `- -1L.a`                                                                                                                                             | Not followed yet: the maintainer listed it while the tool's rule is worked out                                                                         |
| `module-closing-line`            | A module with a block comment over several lines on the line of its `{`, a line comment after that, and an empty line before its `}`                                                                                                                                                                                                                                                                | The empty line kept                                                                                                                                                                                                     | No empty line                                                                                                                                         | Not followed yet: the maintainer listed it while the tool's rule is worked out                                                                         |
| `type-after-a-long-annotation`   | A type with an annotation that does not fit with it on a line: after `extends`, `throws`, `instanceof` or a qualifier, before `[]`, or, with type arguments, after `new` or in a cast                                                                                                                                                                                                               | A line break right after the annotation, and a `[]` on a line of its own indented further                                                                                                                               | A break before the keyword or the `.`, or none after the annotation, which can leave a line over the limit, and the `[]` indented by one continuation | Not followed yet: the maintainer listed it while the tool's rule is worked out                                                                         |
| `record-type-parameters`         | A record with type parameters whose header does not fit                                                                                                                                                                                                                                                                                                                                             | The components on a line of their own                                                                                                                                                                                   | The components after the type parameters                                                                                                              | Not followed yet: the maintainer listed it while the tool's rule is worked out                                                                         |
| `doc-comment-cut-reference`      | A reference that the JDK reads no member from, at the end of a line of a documentation comment                                                                                                                                                                                                                                                                                                      | The line broken after `{@link`                                                                                                                                                                                          | The tag kept whole on the next line                                                                                                                   | Not followed yet: the maintainer listed it while the tool's rule is worked out                                                                         |
| `comment-cut-at-a-tab`           | A `//` comment that is too long and has a tab near where it is cut                                                                                                                                                                                                                                                                                                                                  | The comment cut at the tab                                                                                                                                                                                              | The comment cut at a space                                                                                                                            | Not followed yet: the maintainer listed it while the tool's rule is worked out                                                                         |
| `comment-word-too-long`          | A `//` comment with two spaces or more before a word too long for the line                                                                                                                                                                                                                                                                                                                          | A `//` with nothing after it, then the word                                                                                                                                                                             | The comment as written                                                                                                                                | Not followed yet: the maintainer listed it while the tool's rule is worked out                                                                         |
| `banner-comment`                 | A comment that starts with three slashes or more and documents nothing, on a line of its own, too long for the line                                                                                                                                                                                                                                                                                 | The comment cut                                                                                                                                                                                                         | The comment as written                                                                                                                                | Not followed yet: the maintainer listed it while the tool's rule is worked out                                                                         |

- **A departure has one of five reasons:** following the tool would break property 4; following it
  would break property 5 or change what the documentation tool shows; the tool refuses a file that
  Ferrocup must format; the product document decides otherwise; or the maintainer decides otherwise,
  whether or not the guide and the tool disagree.
- **A departure is shown by cases.** Each row has at least one case, small enough to read. A row
  that covers several rules, as `guide-rewrites` does, has one for each.
- **Each case records both outputs,** or the tool's refusal where it gives no output. The comparison
  with the tool checks that the tool still gives its side, so a departure that a later version of
  the tool no longer makes is seen when the pin moves.
- **Each row has a name.** The check of the departures, in the design document for the formatter,
  ties each case to a row by it.

**Why:** the roadmap closes milestone 4 only when every remaining difference from the tool is a
listed departure, so the list must be exact, and each entry must be something a check can run.

A range of lines is a departure too, which the maintainer decided. It has no row above, because each
case is a whole file. Given a range, the tool still sorts the imports of the whole file, removes the
unused ones, and changes the indentation of lines outside the range. Ferrocup changes nothing
outside the units that the range touches. The design document for the formatter says what a unit is.

These are further places where a departure is proposed or expected. None is decided. Each says what
a run of google-java-format 2.0.0 has shown so far, and the rest is checked against the tool before
the departure is proposed:

- **A documentation comment whose formatted form the tool changes again on each run.** One was
  found: an empty line inside an inline tag. The tool puts a `<p>` before the text after it, and one
  more each time. Ferrocup reads the empty line as white space. No case shows it, because the tool's
  side has no last form.
- **Other code that an older Java version reads differently.** The tool reads every file as the
  newest Java does. Run on inputs written for this document, it refused a file that uses a variable
  named `_`, and one that declares a class named `var`, `record`, `sealed` or `permits`, and it
  wrote the call `yield(1);` as a `yield` statement, `yield (1);`. Ferrocup reads each as the file's
  Java version does.
- **A name with a character outside the Basic Multilingual Plane.** The tool refuses the file.
- **Very deep expressions.** If each level of a long chain of conditionals or casts is indented from
  the one before, the output grows with the square of the input. A cap on that indentation would be
  a departure, and belongs to the design document for the formatter.

## How it is checked

The style carries properties 4, 5 and 6 of
[the architecture document](../architecture.md#how-correctness-is-shown). The checks themselves are
designed in the design document for the formatter. What the style asks of them is this.

- **Property 4, a default test and a fuzz target.** Every test input is formatted twice, at the
  default options and at other values of each option, narrow values of `line-width` among them. A
  rule whose output changes on a second run is wrong, whatever the tool does.
- **Property 5, a default test and a fuzz target.** The check accepts a difference between the two
  trees only when it is one of the rewrites listed above, and only when that rewrite's option is on:
  - the imports are the same set, apart from removed ones, and the check works out for itself that
    each removed import was unused, repeated, of the file's own package or a wildcard that adds
    nothing;
  - a declaration's keyword modifiers are the same set;
  - a chain of `+` gives the same string values in the same order, with neighboring literals read as
    one value;
  - a documentation comment has the same content as its parser reads it, and any other comment the
    same text apart from the whitespace changes listed;
  - a traditional documentation comment has as many lines that start with `@deprecated`, by the rule
    of lines that "Formatting documentation comments" gives, as it had before;
  - a text block has the same value;
  - a `;`, an annotation's empty parentheses, or the parentheses around one lambda parameter is gone
    only where this document lets it go;
  - a string literal, a character literal and a `long` literal have the same value;
  - a module has the same directives, and a documentation comment the same block tags;
  - braces are new only around the one statement that was a body, and a declaration is split, or its
    brackets moved, only where this document lets it.
- **Property 6.** No rule reads anything but the file, its Java version and the options, so the
  style adds nothing to check beyond the tests the design document for the engine describes.
- **The comparison with google-java-format 2.0.0, a check that is asked for.** It needs a JVM and
  the fetched tool. Every rule, from the guide or from the tool, has an input written for it, and
  Ferrocup's output on that input is compared with the tool's. An option is compared only at values
  the tool can be run with. A difference between the guide and the tool's output stops the work, as
  decided above.
- **A check of each rewrite against javac, a check that is asked for.** For each rewrite of program
  tokens, a set of self-contained inputs is compiled before and after formatting, without debug
  information, and the class files are compared byte for byte. Each input is compiled by the JDK of
  each compared version at which it is valid, each as itself, as the architecture document asks of a
  check that runs a JDK. The reflow of documentation comments and the sorting of block tags are
  compared in the same way, on declarations whose comments have `@deprecated` in them, because that
  mark is in the class file. It is the test that was run by hand for this document. Whether it holds
  for every input is not known: where a rewrite is safe and the class files still differ, the case
  is written down.

## What was consulted

- [The product document](../product.md), [the architecture document](../architecture.md),
  [the roadmap](../roadmap.md) and [the provenance rules](../agents/provenance.md).
- The Google Java Style Guide, file `javaguide.md`, at commit
  `c0dac57f2c52b7ddd228d5ffdf4040436f4d8880`: all of it, cited above by section.
- The Java Language Specification, sections 3.3, 3.5, 3.7, 3.10.1, 3.10.5 to 3.10.7, 6.3, 6.3.2,
  6.4.1, 6.5.2, 7.1, 7.3, 7.5.1 to 7.5.5, 7.7, 7.7.1, 8.1.1, 8.3, 8.3.1, 8.4.3, 8.8.3, 9.1.1, 9.3,
  9.4, 10.2, 14.2, 14.4 to 14.7, 15.13, 15.18.1, 15.27.1 and 15.29, and the JVM Specification,
  sections 4.1, 4.4.7, 4.5, 4.6 and 4.7.15. Each was read in the Java SE 25 edition, by its title
  and by the sentence this document leans on. One citation was wrong and is corrected: the order of
  the modifiers of an interface's field is in section 9.3, and section 9.4 has none for a method.
- The documentation of `String.stripIndent` in the Java SE 25 API, which section 3.10.6 points to,
  for the lines that count and for the whitespace taken off the end of a line.
- The published API documentation of Eclipse JDT for the options of its formatter, for the two
  default tags and for the option that turns them on, and IntelliJ IDEA's help pages on reformatting
  code and on the code style settings, for its two markers and the setting that turns them on. No
  source of either was read, and neither formatter was run.
- javac 25.0.1 (Corretto) and 27.0.1.1 (Temurin), run on inputs written for this document: a
  repeated module import in six arrangements, and a wildcard import of the file's own package beside
  a module import, each with the class files compared.
- JEP 467, for the Java version from which `///` is a documentation comment.
- javac 27.0.1.1 (Temurin), and the javac of Corretto 8.502.07.1, run on inputs written for this
  document: the comparison of class files before and after each rewrite, the `java.lang` import, the
  class and package of one name, and the three line endings in a text block. javac 27.0.1.1 was also
  run on one file with and without the two wildcard imports that add nothing, and on seven text
  blocks before and after google-java-format 2.0.0 moved them, with the class files compared.
- javac of Corretto 8.502.07.1, 17.0.17, 21.0.11, 25.0.1 and 26.0.1 and of Temurin 11.0.32, 23.0.2,
  24.0.2 and 27.0.1.1, run on 40 forms of a comment with `@deprecated`, written for this document.
  Which declarations each marked was read from its class files.
- `javadoc` of Temurin 11.0.32, 17.0.21.1, 21.0.13.1, 23.0.2, 24.0.2, 25.0.5.1 and 27.0.1.1, run on
  comments written for this document before and after they were formatted, for the known limits on
  the summary, on a fence that nothing closes, on empty lines in an item and on an item with a
  number of two digits or more. Those of Temurin 19 and 20 were run for the "Returns:" alone, and a
  `///` comment was given to 23 and later alone.
- javac of Temurin 1.8.0_514 and 11.0.32 and of Zulu 9.0.7.1 and 10.0.2, run on orders of the
  imports of files that lead back to themselves, written for this document.
- javac of Corretto 17.0.17 and of Temurin 27.0.1.1, run on one file written before and after the
  six rewrites that the guide asks for, with the two class files compared.
- google-java-format 2.0.0, as the jar with its dependencies from its release, whose SHA-256 was
  checked against the one its release page lists. It was run on Temurin 27.0.1.1, on inputs written
  for this document, and needs Java 21 or later to run. Its `--help` text gave the options. The runs
  cover the three removals, the unit of a line, comments among imports and among modifiers, the
  references of documentation comments, the rules it leaves alone, text blocks, long comments, the
  markers, a module's directives, annotations on fields, the wider indent, ranges of lines, the
  three line endings, a long switch label and wildcard imports. Later runs cover text blocks whose
  lines start with different whitespace and whose closing delimiter follows content, the order of
  imports with `--aosp`, imports named only where the four exceptions say, code that an older Java
  version reads differently, and a line that could start with `@deprecated`: run on a paragraph with
  the word in the middle of a line, at fourteen lengths of that line, the tool never started a line
  with it.
- The same google-java-format, run on the inputs in `crates/ferrocup_java_format/tests/cases/`, with
  each result kept beside its input. They confirm the **(tool)** rules under "The file", and those
  under "Comments", "Type declarations", "Members", "Modules", "Annotations and modifiers", "Types
  and lists", "Blocks and local variables", "Control flow", "Switch and try", "Operators", "Calls
  and chains", "Lambdas, method references, arrays and patterns" and "Documentation comments". The
  other **(tool)** rules are not confirmed.

## Open questions

| Question                                                                                                                                         | Decided in         | Recommendation                                                                                                                                                               |
| ------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| What are the exact places of the two rewrites that the guide asks for and that are not built, special escapes and one variable in a declaration? | When each is built | Write them under "Rewrites the guide asks for", each with its test and its comparison of class files, before the rewrite is built. The limits known so far are there already |
