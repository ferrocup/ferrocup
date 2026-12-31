# Design: the comparison with javac, and the corpus

This document covers the check that compares Ferrocup's lexer and parser with javac, the small Java
programs that run a JDK for it, the corpus it runs on and the tool that fetches the corpus, and the
check of the identifier tables against a JDK. It is not a crate: it is a check of
`ferrocup_java_lexer` and `ferrocup_java_parser`, built in
[milestone 2, Java syntax](../roadmap.md#2-java-syntax). Where it disagrees with
[the product document](../product.md) or [the architecture document](../architecture.md), they are
right and this one changes.

## What it is for

A formatter that reads a file differently from the compiler can rewrite it into another program
while every test of its own passes. Ferrocup's parser is written by hand, so nothing but a second
reader of Java can show that it reads Java as Java is read. javac is that reader.

The comparison answers three questions for an input and a Java version:

- Does Ferrocup accept the input exactly when javac's parser does?
- Where both accept, are the tokens the same?
- Where both accept, does the tree have the same shape?

It asks them of inputs written for Ferrocup, of the files of a corpus, and of corpus files broken
one token at a time. Every place where the two differ is either a bug that is fixed or a difference
that is written down with its reason.

The lexer, the parser, the tree and the placement of comments each have a design document of their
own. This one says only how they are compared with javac.

## Already decided

| Decision                                                                                                                                                                                                                                                                                                                             | Recorded in                                                                                       |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------- |
| Property 3: the parser accepts what javac's parser accepts and rejects what it rejects. Where both accept, their tokens agree, and so do the shapes of their trees, once each chain that is one node in Ferrocup's tree is written as javac's nested trees. It is checked by running javac on the same inputs and comparing          | The architecture document                                                                         |
| What is compared is whether each input is accepted or rejected at each version. Only javac's parser is meant: an error that javac finds after parsing is not compared. For an input that both accept, the tokens and the shape of the tree are compared as well                                                                      | Decided by the maintainer; recorded here                                                          |
| A file that Ferrocup refuses before it is lexed, such as one that starts with a byte-order mark, is left out and counted                                                                                                                                                                                                             | Decided by the maintainer; recorded here                                                          |
| The comparison runs on hand-written inputs, on a corpus, and on corpus files broken one token at a time, at Java 8, 11, 17, 21 and 25 and at the newest release, now 27                                                                                                                                                              | The roadmap                                                                                       |
| An outside tool is run and never read. It is pinned to a version, fetched when a check needs it, and never committed. Every known difference is written down, one case at a time, with the reason Ferrocup differs                                                                                                                   | The architecture document                                                                         |
| A JDK of each compared version is pinned: the Eclipse Temurin build where one exists, then Azul Zulu, then Amazon Corretto, with a vendor whose build of that version also comes for macOS on ARM64 before one whose build does not. The exact build of each is pinned in the change that adds it. The newest release is now 27      | Decided by the maintainer; recorded here                                                          |
| A small Java program in the repository drives javac through its compiler interface. Running javac showed that its public interface gives no tokens, and what the program uses beyond that interface is decided below                                                                                                                 | Decided by the maintainer; recorded here                                                          |
| The small Java programs that run a JDK for a check live in `tools/`, and so does the tool that fetches the corpus, in the workspace for stable Rust                                                                                                                                                                                  | The architecture document                                                                         |
| Default tests need no network, no JVM and no fetched files. A comparison with an outside tool is a separate check that is asked for                                                                                                                                                                                                  | The architecture document                                                                         |
| A check that is asked for runs in a CI job of its own that has what it needs, and by hand with a recipe of its own                                                                                                                                                                                                                   | Decided by the maintainer; recorded here                                                          |
| In CI, a JDK is installed by GitHub's Java setup action, `actions/setup-java`. A developer supplies the pinned JDKs however they see fit: Ferrocup names no tool for it, and a check is given a JDK's folder                                                                                                                         | Decided by the maintainer; recorded here                                                          |
| The check of the identifier tables runs on a JDK of every Java version from 8 to the newest. The build of each version is chosen as for the compared versions                                                                                                                                                                        | Decided by the maintainer; recorded here                                                          |
| The documentation comment of each declaration is part of the comparison: whether javac gives a declaration one, and where it starts                                                                                                                                                                                                  | Decided by the maintainer; recorded here                                                          |
| The value of a token is not compared, such as a name with its escapes translated or the number a literal stands for. The kind and the range of each token are                                                                                                                                                                        | Decided by the maintainer; recorded here                                                          |
| Where javac and the Java Language Specification differ, Ferrocup follows javac, unless a design document decides a case the other way. Each case is raised with the maintainer and written down                                                                                                                                      | The architecture document                                                                         |
| The corpus starts as the latest release of Apache Commons Lang, pinned, and is likely to grow                                                                                                                                                                                                                                        | The roadmap                                                                                       |
| A committed list names each project's repository, its release, the full hash of that release's commit and its license. A small tool in `tools/` runs `git` to fetch that one commit, without its history, into a folder that Git ignores, and does nothing when the folder already holds it. No checksum is kept apart from the hash | Decided by the maintainer; recorded here                                                          |
| Fetched test input comes from an unrelated project whose license allows it. A fetched file may be read and is never committed. A test added from one is first reduced to a minimal case that is not related to its source, and neither the case nor the description of its change names the source                                   | The architecture document, the provenance rules                                                   |
| The tests of a tool that Ferrocup competes with are never fetched, and the source of javac and the JDK is never read                                                                                                                                                                                                                 | The provenance rules                                                                              |
| The names and signatures of a JDK's classes may be learned from what `javap` prints, classes the JDK does not export included, so that a check can call them when it runs the JDK. Never `javap -c`, or any other output that shows the code of a method                                                                             | The provenance rules                                                                              |
| Each identifier table is checked against a JDK of its version, as a check that is asked for. A small Java program lists the identifier characters that a JDK reports, and the table for that version must match. Each older JDK the check needs is pinned as the newest is                                                           | Decided by the maintainer; recorded here                                                          |
| A name is read by the Unicode version of the file's Java version. The javac of that version runs on its own JDK, and a hand-written input for each compared version confirms that the two agree on a name                                                                                                                            | Decided by the maintainer; recorded here                                                          |
| Deep nesting has a fixed limit in Ferrocup, and nesting deeper than it is an error                                                                                                                                                                                                                                                   | The architecture document                                                                         |
| A run of operators of one precedence, a chain of `else if`, and a chain of calls and selections are each one node of Ferrocup's tree                                                                                                                                                                                                 | The architecture document                                                                         |
| The time the check takes on the corpus is measured when it first runs, and written down. The check is split by Java version only if one job is too slow to wait for on a pull request                                                                                                                                                | Decided by the maintainer; recorded here                                                          |
| A hand-written input may carry javac's recorded answers at versions other than the six, so that each reading that depends on the version is compared with javac at the version before it and at its own. The corpus and the broken files stay at the six versions                                                                    | Decided by the maintainer; recorded here, and named in [the roadmap](../roadmap.md#2-java-syntax) |
| Ferrocup at a Java version does what the javac of that version does, and not what a newer javac does when `--release`, `--source` or `--target` names that version                                                                                                                                                                   | The architecture document                                                                         |
| The comparison runs the javac of each compared version, on a pinned JDK of that version, for all that it compares: whether an input is accepted or rejected, its tokens, its tree and the documentation comment of each declaration. No javac is run with `--release`, `--source` or `--target`                                      | Decided by the maintainer; recorded here, and named in [the roadmap](../roadmap.md#2-java-syntax) |
| At a version before 23, where javac gives a comment no range, a comment is compared by its style and its place: the same comments, in the same order, between the same two tokens. The range of a comment is compared at 25 and at 27                                                                                                | Decided by the maintainer; recorded here                                                          |
| Ferrocup drops no comment anywhere. Where javac's scanner gives none for a `//` comment at the end of a file, that is a listed difference from javac: at every version, for one with no line terminator after it                                                                                                                     | Decided by the maintainer; recorded here                                                          |

## Decisions

### Three ways the comparison runs

The same comparing code runs in three settings.

1. **In the default tests, against javac's recorded answers.** Each hand-written input has a file
   beside it that holds what the program below printed for it at each version. The default tests run
   Ferrocup on the input and compare with that file. They start no JVM.
2. **In the check that is asked for, against javac itself.** The check runs the program on the
   pinned JDK of each version over every hand-written input and fails when what it prints differs
   from the recorded file by one byte. It then runs the comparison on the corpus and on the broken
   files.
3. **By hand, on any file,** with the same recipe, when a difference is being looked into.

**Why:** the architecture document makes the comparison a check that is asked for, because it needs
a JVM and fetched files. But a parser change that breaks agreement on a hand-written input should
fail at once, on every platform, for someone with no JDK. The provenance rules allow the output of a
tool on Ferrocup's own inputs to be committed, so the recorded answers give that. The check that is
asked for keeps the recorded answers honest: a recorded file is only ever written by running javac,
never edited by hand.

The alternative is to compare only when javac is run. It loses because the hand-written inputs would
then protect nothing between two runs of a check that most changes do not ask for.

### The comparing code lives in the parser's tests

The code that reads the program's output, puts Ferrocup's tokens and tree in javac's terms and
compares them is test code of `ferrocup_java_parser`. The part that needs the program's fresh output
or the corpus is marked so that the default tests skip it, and it reads where to find them from two
environment variables, `FERROCUP_JAVAC_OUTPUT` and `FERROCUP_CORPUS`. The Rust code never starts a
JVM: the recipe runs the program and leaves its output in a folder that Git ignores.

**Why:** the parser's tests may already depend on the lexer and the tree, and the default tests and
the check must use one mapping, or they could disagree. The alternative is a tool of its own in
`tools/`. That is a new crate, which the architecture document's list of tools does not have, and it
would hold the mapping away from the tests that need it.

### Each version's own javac is the one that is run

The maintainer decided that Ferrocup at a Java version does what the javac of that version does, and
that the comparison runs each version's own javac for all that it compares: whether an input is
accepted or rejected, its tokens, its tree and the documentation comment of each declaration. No
javac is run with `--release`, `--source` or `--target`.

- **A JDK of each version from 8 to the newest is pinned** in `tools/jdks.txt`, as the JDKs of the
  check of the identifier tables are, and by the same order of builds. A hand-written input that
  carries answers at a version between two of the six needs a JDK of that version too. The check of
  the identifier tables already needs one of every version from 8 to the newest.
- **One program serves every JDK.** It is written in the Java of version 8, so each JDK's own
  `javac` compiles the same source. A trial for this document compiled and ran such a program on JDK
  1.8.0_502, 11.0.32, 17.0.17, 21.0.11, 23.0.2, 25.0.1 and 27.0.1.1, each acting as itself.
- **The parse, the errors and the tree are asked for through the public interface,** which each of
  those JDKs has. A tree's start and end are asked for with the form that names the compilation unit
  and the tree. JDK 27 also has a form that names the tree alone. JDK 11, 17, 21, 23, 24, 25 and 26
  refused to compile a program that used it.
- **Tokens are read in the same way on every JDK.** `javap` showed the same signatures on all seven
  for the scanner's factory, for a token's kind and its two positions, and for the comments a token
  carries. The trial printed the kind and the range of every token of its inputs on each.
- **A comment's range is given from JDK 23 only.** On every JDK the scanner gives a comment's style
  and its place in the sequence. On JDK 8, 11, 17 and 21, `javap` shows no method that says where a
  comment starts and ends. The one position method there answers for a place inside the content of a
  documentation comment: asked about a `//` comment, it gave -1 on JDK 21 and threw on JDK 8, 11
  and 17. From JDK 23 a comment has a position of its own. Its end is asked for in one way on JDK 23
  to 26 and in another on JDK 27. "How tokens are compared" says what is compared for a comment
  before Java 23.
- **The part that asks for a comment's range is a second small source file,** one for each shape of
  javac's interface, and the recipe compiles the one that fits the JDK. The main program stays one
  source. The alternative is to call those methods by reflection from the one source. It loses: a
  method that moves in a new JDK would then show when the program runs, and not when it is compiled.
- **The name of a style changed.** javac 8, 11, 17 and 21 gave a documentation comment the style
  `JAVADOC`. javac 23, 25 and 27 gave `JAVADOC_BLOCK` or `JAVADOC_LINE`. The mapping in the
  comparing code knows both.

An observation in this document, or in the design documents for the lexer and for the parser, that
names an older version was made on javac 27 with `--release`, unless it says which javac it was. The
hand-written input made from each is what confirms it on the version's own javac.

**Why not the newest javac alone:** it is not a faithful older javac. Run with `--release 8`, javac
27 accepted U+08A1 in a name, which the `Character` class of a JDK 8 says is no part of a name. It
gave a `///` line as documentation, where javac 8, 11, 17 and 21 each gave a `//` comment. It
accepted `_` as the name of a lambda's parameter, which javac 1.8.0_502 rejects. It will also stop
reading the oldest versions: javac 27 already refuses `--release 7`.

### The program that drives javac

A Java program in `tools/`, with no package, no dependency and no build tool: one main source file,
and the small files for a comment's range that the section above describes. For each compared
version, the recipe compiles it with the `javac` of that version's pinned JDK into a folder that Git
ignores, and runs it with that JDK's `java` on a list of files. The version the files are read at is
the JDK's own.

- **javac reads each file from the disk,** as UTF-8, through its own file objects. The program reads
  the file as well and decodes it strictly, so a file that is not UTF-8 is never handed over and
  every position javac gives is an offset into text the program holds. Handing javac the text from
  memory gives other answers: the javac of JDK 8 to 15 then leaves out one whitespace character at
  the end, and accepts a file that ends in a Ctrl-Z and a line feed, which it refuses from a disk.
- **It asks javac to parse and nothing more.** The one option is `-proc:none`. No option names a
  version. The task's parse step is run, and no later step.
- **It turns every position into a byte offset.** javac counts UTF-16 code units. The program
  converts, so the Rust side compares byte offsets with byte offsets and never works out a column.
- **It runs javac on a thread with a large stack.** With the default stack, the parser of javac 27
  overflowed on 10,000 nested parentheses; with a stack of 1 GiB it parsed them. That is ten times
  the depth of Ferrocup's limit on nesting, so the stack stays at 1 GiB.
- **A file that makes javac throw gets no answer.** The program catches what javac throws for one
  file, says so in that file's record, and goes on to the next file. A mistake of the program's own
  stops it. One hand-written input is without an answer for this reason, at Java 27, and the test
  that compares them allows no other. The javac of Java 26 was seen to throw on such text too, as on
  `@A b.C::<D>e`.
- **It asks for nothing after the parse that the comparison does not use,** because a question can
  make javac throw where its parse did not, and the file would then have no answer. Two were seen:
  - The trees of a file that javac refuses are not looked at. The javac of Java 8 refuses
    `for (a : b) {}`, and threw when it was asked where a tree that it made up there starts.
  - The content of a Markdown comment is asked for as it is written. The javac of Java 25 and 27
    otherwise turns the Markdown into other trees, and threw at a link that has nothing but a line
    terminator between its `[` and its reference. The comparison uses only where the content starts,
    and leaving this step out changed no recorded answer. The program gives `JavacTrees` a step of
    its own that changes nothing, because javac takes its own when it is given none. `JavacTrees` is
    outside the public interface. `javap` gave its signatures, and its package is open to the
    program already. The maintainer approved it.
- **It asks javac for a tree's start only where it must.** javac 27 was seen to take time that grows
  with the square of the length of a chain of operators when it is asked for the start of every tree
  in the chain: 1, 3 and 11 seconds for chains of 10,000, 20,000 and 40,000 operands. The start of
  such a tree is the start of its left operand, so the program asks once, at the bottom of a chain,
  and uses the answer for each tree above it. In a chain of up to 100 operators it also asks for
  each start, and stops if one is another.

**Why no build tool:** the program is a few files that use only the JDK. A build tool for it would
be a dependency to approve, pin and update, and it would add nothing that `javac` and `java` do not
already do.

**Why one run for each version:** the version is the JDK that runs the program.

### Tokens need javac's scanner, which is not public

javac's public interface gives no tokens. The module `jdk.compiler` exports four packages:
`com.sun.source.doctree`, `com.sun.source.tree`, `com.sun.source.util` and `com.sun.tools.javac`.
None of them has a type for a token. The tree they give has a position for a tree, but none for a
keyword, a separator, an operator or the name of a declaration, and it holds no comment that is not
documentation.

The program reads tokens from javac's own scanner, in the package `com.sun.tools.javac.parser`,
which `jdk.compiler` does not export. Reaching it needs three packages opened to the program with
`--add-exports`, both when it is compiled and when it is run: `com.sun.tools.javac.api`,
`com.sun.tools.javac.parser` and `com.sun.tools.javac.util`. One other thing leaves the public
interface, the step for Markdown comments that the section above describes. The parse, the errors,
the tree and its positions stay on it. JDK 8 has no modules. There the compiler's classes are in
`tools.jar`, which is put on the class path, and no such option is given.

What Ferrocup knows of these classes comes from two things and no other: the names and signatures
that the JDK's own `javap` prints for them, and what they do when they are run. `javap` is never run
with `-c`, or with any other option that shows the code of a method, and javac's source is never
read. The program's source lists every class of javac that it names outside the public interface.

The provenance rules allow both: calling classes that a JDK does not export, and learning their
signatures from `javap`. The maintainer approved the choice to lean on a part of javac that may
change without notice.

**Why:** the lexer is where a formatter's worst mistakes begin, and a tree comparison does not see
most tokens. A wrong range for a comment or a string changes no tree. The cost is that a new JDK may
move the scanner. That is bounded: each JDK is pinned, the program names few classes, and the first
run on a new JDK shows a break as a failure to compile.

The alternative is to compare trees only and trust the lexer's own tests for tokens. It loses
because it gives up half of property 3 for every token that is not a leaf of javac's tree.

### What the program prints

Plain text, one record on a line, fields separated by one space, so that the Rust side reads it with
no dependency. A position is a byte offset into the file, or `-` where javac gives none.

```text
J <version> <vendor>                 the JDK that ran: once, first
V <release>                          the version the files were read at: once
F <status> <path>                    one for each file, followed by that file's records
E <start> <end> <position> <code>    an error of javac's parse, in the order javac reports them
S <start> <end> <position> <code>    an error of javac's scanner, when it reads the file alone
T <start> <end> <KIND>               a token, with the name of the scanner's kind
C <start> <end> <STYLE>              a comment, with the name of the scanner's style
N <depth> <start> <end> <KIND>       a tree, with the name of its kind in the public interface
D <start> <comment>                  a declaration that has a documentation comment
```

- **The status** is `ok` when javac's parse reported no error for the file, `error` when it reported
  one, `not-utf8`, `unreadable`, or `crashed:` and the class of what javac threw.
- **The path** comes last, so a space in it needs no escape. A backslash, a line feed and a carriage
  return in it are escaped. For a hand-written input it is the file's name alone, so a recorded file
  is the same on every machine.
- **Tokens and comments** are one sequence in the order of the file. The end of the file is not
  printed, but a comment that javac gives with it is printed like any other. The start and the end
  of a comment are `-` on a JDK that gives it no range, which is every JDK before 23.
- **Trees** are printed for a file that javac accepts, or refuses only for its name, as "Accepted or
  rejected" below has it. For any other, javac makes up trees for what it cannot read, and nothing
  compares them. They come in the order javac's own tree scanner of the public interface visits
  them, a tree before what it holds, each with its depth. A tree that javac holds in two places is
  printed in both.
- **A `D` record** is printed for each declaration that javac gives a documentation comment. The
  design document for where a comment belongs lists the kinds of declaration that can have one.
  `<start>` is the start of the declaration's tree, as its `N` record has it, and `<comment>` is
  where the content of its documentation comment starts, or `-` for a comment with nothing in it. A
  declaration with none has no `D` record. Both are asked for through javac's public tree interface,
  once the step for Markdown is replaced as "The program that drives javac" says, and the first run
  on each older JDK confirms what it gives there. One difference is known: JDK 8 gives a package
  declaration's comment to the `COMPILATION_UNIT` tree, since it has no `PACKAGE` tree, so the
  comparing code expects it there at Java 8. The tree of a file is no declaration otherwise, so a
  comment that javac gives it in a file without a package declaration, as each compared version does
  for one before the first import of a file with a class, is not printed, as the maintainer decided.
  Run on Temurin 27.0.1.1+4, that interface gave a declaration's documentation comment as text, and
  a position for each node of its content, and no position for the comment's own start. For a
  `/** */` comment that starts at offset 14 it gave 23, where the first word starts. For a run of
  `///` lines it gave the start of the text after the first `///`. For `/** */` with nothing inside
  it gave no position. So Ferrocup's side is put in the same terms: for an input that both accept,
  the documentation comment that `ferrocup_java_syntax` gives a declaration must be the comment that
  holds that offset, and where there is no offset, the declaration must have one with nothing in it.
  The `D` records of a file come after its `N` records. A difference is listed like any other.
- **The `J` record** has what the JDK's properties `java.runtime.version` and `java.vendor` say. The
  vendor comes last, because its name can hold a space. It lets the check refuse a JDK that is not
  the pinned build, and makes a recorded file say which JDK wrote it.
- **The message of an error is not printed.** It is written for a person, and it changes between
  JDKs. The code, such as `compiler.err.expected`, is printed to help a person who reads a
  difference. The comparison does not use it, but for the one code named below.
- **An `S` record** is printed for each error that the scanner reports when it reads the file
  without the parser. The parse reports the same error among its own, but does not say whose it is,
  and the tokens do not always show it: for a wrong escape in a string the scanner reports an error
  and gives an ordinary `STRINGLITERAL`. The comparison uses only the first place in the file that
  such a record names.

### Accepted or rejected

- **javac rejects** an input at a version when its parse reports at least one diagnostic of the kind
  error for that file. A warning does not count.
- **Ferrocup rejects** an input at a version when its lexer or its parser reports at least one error
  at that version.
- **One error of javac's is left out:** `compiler.err.bad.file.name`. javac was seen to report it
  for a compact source file whose name is not an identifier, such as `a-b.java`. It depends on the
  name of the file, which Ferrocup's parser never sees.
- **An input that javac gives no answer for,** because it threw, is left out of the comparison at
  that version and counted. Ferrocup still reads it, and property 1 is still checked on it.
- **An input that Ferrocup refuses before it is lexed** is left out and counted, as decided.

The two must agree at each of the six versions. Where they do not, the input fails the check, unless
the difference is one the list below holds.

**Why only whether, and not where:** where the first error sits and how many follow depend on how
each parser recovers, and Ferrocup does not copy javac's recovery. Whether a file is valid is the
question a formatter's user is affected by: Ferrocup formats what it accepts.

### How tokens are compared

For an input that both accept, Ferrocup's tokens are put in javac's terms and the two sequences must
be equal, record for record: the kind and the byte range.

- **White space and line terminators are dropped** from Ferrocup's side. javac's scanner gives none.
  Property 1 already shows that Ferrocup accounts for every byte.
- **Each kind of the lexer has javac's name for the same token,** in one table in the comparing
  code. The table is written so that a kind added to the lexer and not to the table fails to
  compile.
- **Where the lexer cuts the text differently from javac's scanner by design,** the comparing code
  joins or splits Ferrocup's tokens into javac's. The rule is written down with an input that shows
  javac's side. The design document for the lexer says where it cuts.

- **Up to JDK 15, a place where a Unicode escape starts is moved to the escape's last digit.** The
  javac of those versions has a token that starts with an escape start there, and one that an escape
  follows end there, and its trees too. Ferrocup's ranges are those of the text as written.
- **From JDK 16, a Ctrl-Z that ends the file is no part of it,** which shows in where the tree of a
  file with nothing in it starts. One inside a `//` comment is part of the comment.

Where both reject an input, the tokens are compared as well. A parser's error changes nothing about
them, so this checks kinds that the grammar cannot read yet. After an error of either lexer the two
go on in ways of their own, so then only the tokens that end before it are compared, and the check
prints how many inputs have an error of a lexer. javac's scanner has an error where it gives a token
of the kind `ERROR` or where an `S` record is. The two lexers have the same error only when the
first of javac's is inside Ferrocup's first one or at its end, where javac has the first wrong digit
of a Unicode escape, or at the opening quote of a character literal that Ferrocup's is in, where
javac has a wrong escape of one. javac leaves a wrong binary or octal digit and a character literal
that is too large to a later step, so what its scanner reports at the end of one is another error.
javac's error is where its first `S` record is, or without one where its first `ERROR` token starts,
which may be long before the error, at the quote of a string. Otherwise the side whose error comes
first has it alone. An input in which only one side has an error is named in the check, with its
versions, and the check fails on any other. An `S` record alone does not end the comparison of the
tokens. It fails the check in a file that javac accepts, and in one that Ferrocup accepts, but for
the two listed differences that are about what the scanner refuses: the count of backslashes, and
the empty string whose opening quote is an escape. javac's scanner reports two dots, as in `a..b`,
and leaves `08` to its parser, where Ferrocup does it the other way round.

These are what javac was seen to give. Each becomes a hand-written input when the comparison is
built, and the mapping follows them:

| What                                                           | What javac's scanner gives                                                                                                                                            |
| -------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `_`                                                            | `UNDERSCORE`, on javac 8, 11, 17, 21, 23, 25 and 27, each as itself. The lexer gives an `Identifier`, so the mapping gives an identifier that spells `_` this kind    |
| `var`, `record`, `sealed`, `permits` and `yield`               | `IDENTIFIER`, on each of those seven                                                                                                                                  |
| `non-sealed`                                                   | `IDENTIFIER`, `SUB`, `IDENTIFIER`                                                                                                                                     |
| `>>` and `>>>`, also where they close type arguments           | One token: `GTGT`, `GTGTGT`, on each of those seven                                                                                                                   |
| A name with a Unicode escape in it                             | One `IDENTIFIER` whose range covers the escape as written                                                                                                             |
| A `//` comment ended by a line terminator written as an escape | The comment ends before the escape, and no token or comment covers the escape                                                                                         |
| A run of `///` lines                                           | On javac 23, 25 and 27, one comment of the style `JAVADOC_LINE`, and a blank line ends the run. On javac 8, 11, 17 and 21, each line is a comment of the style `LINE` |
| `/**/`                                                         | A documentation comment: the style `JAVADOC` on javac 8, 11, 17 and 21, and `JAVADOC_BLOCK` on javac 23, 25 and 27                                                    |
| A file that starts with a byte-order mark                      | An `ERROR` token over the mark, and the error `compiler.err.illegal.char`                                                                                             |

A row that names no javac was seen on javac 27, at each of the six versions with `--release`. The
hand-written input made from it confirms it on each version's own javac.

A comment that javac gives no range is compared by its style and its place: the same comments, in
the same order, between the same two tokens. The maintainer decided this for the versions before 23.
The range of a comment is compared at 25 and at 27. The lexer reads a comment in the same way at
every version, but for a `///` line, so the two versions that have ranges cover the code that the
other four run.

javac's scanner gives a comment with the token that follows it, and gives the comments that nothing
follows with the end of the file. Run on files that end in a comment, the javac of each of the seven
JDKs gave this:

| The last thing in the file                                                  | What javac's scanner gives                                                                                                                                                                  |
| --------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A `/* */` or a `/** */` comment, with or without a line terminator after it | The comment, on each of the seven                                                                                                                                                           |
| A `//` comment with no line terminator after it                             | No comment, on each of the seven. That is so when the comment is the whole file, when it follows code on its line and when it is empty. A `//` comment on the line before it is still given |
| A `///` comment with no line terminator after it                            | The comment, with the style `JAVADOC_LINE`, on javac 23, 25 and 27. No comment on javac 8, 11, 17 and 21, where it is a `//` comment                                                        |
| A `//` comment, then a line terminator, whatever follows it                 | The comment, on each of the seven                                                                                                                                                           |

Ferrocup's lexer gives every one of these comments. The maintainer decided that Ferrocup drops no
comment anywhere, so the place where javac gives none is an entry of the list of known differences
below.

An earlier trial handed javac the text from memory, and found that the javac of JDK 8 and 11 gave no
comment either where a single line feed or carriage return followed it. Given the file from the
disk, the javac of every version from 8 to 27 gives that comment. The maintainer had decided that
this would be an entry too. It is none, because javac reads files from a disk.

### How trees are made comparable

For an input that both accept, Ferrocup's tree is turned into javac's records, in javac's order, and
the two sequences must be equal: the depth, the kind and the byte range of every tree.

- **The mapping is on Ferrocup's side, in Rust.** One function walks Ferrocup's tree and writes the
  `N` records javac would give. It takes the Java version, because javac's tree for one text is not
  the same on every JDK. Nothing is dropped or sorted on javac's side.
- **Every kind of tree is compared, types included.** Type arguments, annotations on types and array
  dimensions are where a Java parser most easily reads a file wrongly, so they are not left out to
  make the mapping smaller.
- **Each rule of the mapping comes from running javac** on an input written to show it, and that
  input stays as a test. No rule is written from memory.
- **A chain is one node in Ferrocup's tree, and is written as javac's nested trees.** A run of
  operators of one precedence, a chain of `else if`, and a chain of calls and selections are each
  one node. For each, the function writes the trees javac gives, one inside the other. This is one
  more rule of the mapping, and it comes from running javac like the rest.
- **The position javac prefers for a message is not compared.** The public interface does not give
  it. An operator is told by the kind of its tree.

javac's tree is not the file's tokens in a tree. These were seen on javac 27 and show the kind of
rule the mapping needs:

| What                                              | What javac's tree gives                                                                                                                                                               |
| ------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A declaration with no modifier                    | A `MODIFIERS` tree with no start and no end                                                                                                                                           |
| `int a, b[];`                                     | Two `VARIABLE` trees from the same start. The first ends after its comma. Each holds a tree for `int` with the same range                                                             |
| An enum constant with no arguments and no body    | A `VARIABLE` that holds an `IDENTIFIER` and a `NEW_CLASS` that javac made up, each with a start and no end                                                                            |
| `-1`                                              | One `INT_LITERAL` over the minus and the digits                                                                                                                                       |
| `"a" + "b" + 1`                                   | A `PLUS` of one `STRING_LITERAL` over `"a" + "b"`, and the `1`. JDK 8 has 0 for the end of a `+` in such a run whose last operand is an operation or a cast                           |
| A file of nothing, and a file of one comment      | A `COMPILATION_UNIT` from 0 to 0, and one that starts at the end of the file and ends at 0                                                                                            |
| `if (a) x(); else if (b) y(); else z();`          | An `IF` whose last child is the `IF` of the next `else if`, and so on down the chain                                                                                                  |
| `a.b(c).d.e()`                                    | A `METHOD_INVOCATION` around a `MEMBER_SELECT`, around a `MEMBER_SELECT`, around a `METHOD_INVOCATION`, around a `MEMBER_SELECT`: each step is a tree around all that comes before it |
| `a[i][j]`                                         | An `ARRAY_ACCESS` around an `ARRAY_ACCESS`                                                                                                                                            |
| `a + b - c`                                       | A `MINUS` that holds a `PLUS` and the `c`                                                                                                                                             |
| A step after a number with a minus, as in `-1L.a` | The step around the literal `-1L`. Ferrocup has the minus around the chain, as section 15.15 of the Java Language Specification does                                                  |

One valid file was also read by the javac of JDK 8, 11, 17, 21, 25 and 27, each as itself. The trees
differ in at least these places, and the mapping follows each version's own:

| What                                              | What each javac's tree gives                                                                                                                                                                                                                                                                           |
| ------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| A `;` on its own between or after imports         | JDK 8 to 20 give an `EMPTY_STATEMENT` for each. What stands from the first one on is visited after all the imports, so an import after it comes twice. JDK 21 and later give nothing for one after the last import, and refuse one before an import                                                    |
| A package declaration                             | JDK 8 gives no `PACKAGE` tree, only the tree of the name. JDK 11 and later give one                                                                                                                                                                                                                    |
| Fields and methods outside every class            | All declarations of the file are in a `CLASS` that has no text of its own. It starts at the first of them and ends with the file's last token. JDK 25 gives neither it nor the `COMPILATION_UNIT` an end. The empty `MODIFIERS` before type parameters have no end on JDK 25 and 26. A `;` has no tree |
| A module declaration                              | It starts at its first annotation or at `module`, and never at `open`. Up to JDK 25 it ends where the file does, and so does the `COMPILATION_UNIT`. Later both end at the `}`. No tree says that a module is `open`, or that a `requires` is `static` or `transitive`                                 |
| The end of a package declaration                  | JDK 9 has it where the next token starts. No hand-written input with a package has answers at 9, so the mapping leaves this out                                                                                                                                                                        |
| A label of a `switch`                             | From JDK 21 a `CONSTANT_CASE_LABEL` stands around the constant, and `default` has a `DEFAULT_CASE_LABEL`. JDK 8, 11 and 17 give neither                                                                                                                                                                |
| A pattern that is `_`                             | Its `ANY_PATTERN` starts where the token after the `_` does, and ends where the `_` does                                                                                                                                                                                                               |
| The block of a lambda                             | On JDK 8 it starts where the lambda does                                                                                                                                                                                                                                                               |
| A parameter of a lambda with `var`                | Up to JDK 25 it starts at the `var`, and later at its first modifier                                                                                                                                                                                                                                   |
| Annotations before the type of a method reference | Up to JDK 25 an `ANNOTATED_TYPE` around the whole type, which ends where the reference does. Later one around the name alone. Up to JDK 25 an expression that starts with the reference starts after its annotations too                                                                               |
| Some `MODIFIERS` trees                            | One had a range on JDK 11 and 17, and none on JDK 8 and from JDK 21                                                                                                                                                                                                                                    |
| Some `BLOCK` trees                                | Two started earlier on JDK 8 than on JDK 11 and later                                                                                                                                                                                                                                                  |

The exact rule for the last two is found when the mapping is built, by running each JDK.

**Why javac's terms:** one side must be turned into the other's form. Turning javac's tree into
Ferrocup's would put the mapping in Java, where it is harder to test and where a mistake would hide
a difference on both sides at once. Turning Ferrocup's tree into javac's keeps javac's output
untouched, so a recorded answer is exactly what javac said.

**Why the Rust side and not a third, neutral form:** a neutral form needs two mappings, and every
rule above would have to be written twice.

### Hand-written inputs

A hand-written input is a small Java file written for Ferrocup, and beside it the file of javac's
recorded answers. The versions it is compared at are the ones its recorded file has answers for,
each under its own `V` record. A recorded file is one block for each version, in order, and each
block is a `J` record, a `V` record and the records of the file: what one run of the program prints.
Nothing inside the input names them, so an input can be any bytes at all, an empty file included.

- **Each change that adds grammar adds inputs for it,** at every compared version where the answer
  differs. A construct that starts at a version between two compared ones, such as records at 16,
  has no compared version on each side of its start. Its inputs also carry javac's recorded answers
  at the version before it and at its own, each from a JDK of that version, which the form of a
  recorded file already allows. The maintainer decided that a hand-written input may go beyond the
  six versions in this way. The corpus and the broken files stay at the six.
- **The answers at a version are recorded from the JDK of that version,** and the `J` record of each
  block says which build it was.
- **One input confirms what javac's parse leaves to later steps.** A class that is both `abstract`
  and `final`, a call of a method that does not exist and a string given to an `int` were all
  accepted by the parse.
- **An input that must hold a Unicode escape** is made by a script that builds the backslash, as the
  pitfall in [AGENTS.md](../../AGENTS.md#pitfalls) says.
- **A recorded file is written only by running javac,** with `just record-javac`. A change to one is
  read line by line in review, and its change says why the old answer was wrong or what moved the
  JDK.

### The corpus and its list

The committed list is one text file in `tools/`. For each project it holds a short name, the URL of
its repository, the name of its release, the full hash of that release's commit, and the identifier
of its license. The list is written to be read with no dependency: one `key value` pair on a line,
and a blank line between projects.

- **The corpus is every file whose name ends in `.java`** in a project's commit, test sources
  included, in the order of their paths as bytes. A symbolic link is not followed.
- **The first project is Apache Commons Lang,** at the release and commit that are the latest on the
  day of the change that adds the list. The roadmap says only "the latest release, pinned". The day
  is this document's reading of it, so that the pin is one a person can check.
- **Three projects joined it, to bring syntax that the first lacks:** Hardwood for Markdown
  documentation comments, Helidon for modules, and Airlift for more sealed types and records. The
  maintainer chose them. Each is under the Apache License 2.0.
- **Each corpus file is compared at all six versions,** whatever version its project is written for.
- **Adding a project is a change to the list** that says, in its description, that the project's
  license allows the use and that the project is not related to lexing, parsing, formatting or
  linting. Moving a project to a newer commit is such a change too.
- **A project is judged by what it is about, as the provenance rules judge it,** and not class by
  class. A project whose purpose is to lex, parse, format or lint the source of a programming
  language is left out. A project about something else is not left out because some of its classes
  read or write a small format, such as dates, numbers or the escapes of a string. Apache Commons
  Lang is a library of general helpers, and the provenance rules name it as an unrelated project.

**Why every file at every version:** a file written for Java 8 is still valid input at 27, and words
that became keywords later, such as `record` used as a name, are found only by reading old code at
new versions. What a project written for an old version of Java cannot show is new syntax. The
hand-written inputs carry that until the corpus grows.

### What the comparison on the corpus gave

The first run was on 638 files of Apache Commons Lang 3.22.0, which have 8.9 MB. The javac of each
of the six versions accepted every file and threw on none. At each version its scanner gave
1,042,076 tokens and 12,512 comments, and it gave a documentation comment to 7,019 declarations. JDK
8 gave 662,390 trees, and JDK 27 gave 663,350.

- **Ferrocup agreed on every file at every version,** and each tree gave back its file's text. The
  run found no mistake of Ferrocup's.
- **One listed difference applied, once:** one file has a private method in an interface, which
  javac 8 accepts. No file was left out, and one that is left out fails the check until it is looked
  into.
- **The time:** the whole recipe took 100 seconds in one run and 43 in another, on a Mac on which
  other builds ran at the same time, so both numbers are rough. Running javac took 28 seconds of the
  first, of which JDK 8 needed 13 because it ran as an Intel build under emulation. That is short
  enough for one job.
- **The syntax that no file has,** which the check prints on each run, is what later projects have
  to bring: modules, records, compact constructors, sealed types, text blocks, `var`, `yield`,
  `switch` as an expression, the rules, patterns and guards of a `switch`, type patterns, `_`, `///`
  comments, receiver parameters and casts to several types. Of older syntax it lacks `native`,
  `strictfp`, `*=`, `&=`, `<<=`, an empty statement, `a.new B()` and `A.super.b()`.

With the three projects that joined later, the corpus has 9,930 files. Ferrocup agreed on every one
at every version, and on every file broken by one token, but for listed differences. No file was
left out. The run found no mistake of Ferrocup's, and two of the check's: a file for which the
program asked javac more than it had to, and an error of javac's scanner that was not seen. What no
file has now is `native`, `strictfp`, a receiver parameter, `a.new B()` and a cast to several types.

`just javac-corpus` took 216 seconds on this corpus, in one run on a Mac with an M1 Pro and 32 GB,
on which other work ran at the same time, so the number is rough. Its largest process had 5.7 GB in
memory at its peak: the test that compares the files of the corpus, which reads the answers of all
six versions at once. The one that compares the broken files had about 3.6 GB, and no JDK more than
1.3 GB.

### The tool that fetches the corpus

A small Rust tool in the workspace for stable Rust under `tools/`. It reads the list and, for each
project, makes a folder named after the project in `target/corpus`, which Git ignores.

- **It fetches one commit.** It starts an empty repository in the folder, asks `git` to fetch the
  commit by its full hash with a depth of 1, and checks it out. With git 2.54.0 and a local
  repository, `git fetch --depth 1 <url> <hash>` followed by a checkout gave that commit and no
  history. That the host of each listed project serves a fetch by hash is confirmed in the change
  that adds the project. GitHub does, for the first one.
- **It keeps git from changing a byte.** Before the checkout it writes the repository's own
  attributes file so that no path is treated as text, filtered or expanded. With that file in place,
  a file stored with a line feed was checked out with a line feed although the project's own
  attributes asked for another line ending. So the corpus has the same bytes on every platform. It
  runs no hook, whatever the machine's own configuration of `git` says.
- **It does nothing when the folder already holds the commit:** the folder's repository is at that
  hash and `git` reports no change to its files. A folder in any other state stops the tool with a
  message that names it. The tool never deletes or repairs a folder.
- **It writes the list of the corpus's files,** `target/corpus/files.txt`: the path of each from
  that folder, one on a line, project after project. Both sides of a check read that list, so they
  run on the same files.
- **It never asks for a password,** so a repository that has moved fails instead of waiting.
- **It is the only part of the check that uses the network.** `ferr` never does.
- **Its tests that run `git` are a check that is asked for.** They make repositories on disk and
  fetch from them. The roadmap keeps Git out of the default tests, so these tests are marked for the
  default tests to skip, and the recipe that fetches the corpus runs them first. The tool's reading
  of the list needs no `git` and is a default test.

### Files broken one token at a time

Valid code tests only half of property 3. For each corpus file and each version, one file is made
that differs from it by one token, and it is compared in the same way.

- **Ferrocup's lexer gives the tokens,** white space and comments left out.
- **A hash picks the token and the change.** A 64-bit FNV-1a hash of the file's path inside its
  project, with `/` between its parts, and of the version picks one token and one of three changes:
  remove it, repeat it, or swap it with the next token. The same path and version always give the
  same broken file, on every platform, so a difference can be made again.
- **A space keeps apart tokens that the change brings together,** and a token from a comment beside
  it, so the file differs by one token and not by an accident of joining two, such as two names
  becoming one, or a `/` and a `/* */` comment becoming a `//` comment. The space alone changes
  nothing but a `>>` or a `>>>`, which the lexer gives as several tokens.
- **A token is repeated where a swap can't break the file:** when the next one is written like it,
  as in `))`, and when it is the last of the file.
- **A file with no token has no broken file.** Neither has a file that Ferrocup refuses before it is
  lexed.
- **Broken files are written under the ignored folder,** apart from the project's checkout, in a
  folder for each version, at the project's name and the path the file has inside its project. The
  checkout stays as the tool that fetched it left it. Broken files are never committed. They are
  fetched content with one token changed.
- **The parser's tests write them.** The part of those tests that the default tests skip makes the
  broken files when the recipe asks, and compares them once the program has read them. This document
  reads the architecture document's rule that only `ferrocup_workspace` touches the file system as a
  rule about the code that ships, and not about a test.
- **A broken file that is still valid is compared in full:** its tokens and its tree as well.

**What the first run gave:** all 3,828 broken files were compared, 638 at each version. javac still
accepted 49 of them at Java 8, 37 at 11, 35 at 17, 32 at 21, 37 at 25 and 39 at 27, and Ferrocup
agreed on every one: on the tokens and the tree of those, and on the refusal and the tokens of the
others. No listed difference applied, javac threw on none, and the run found no mistake of
Ferrocup's. The same was done once by hand with 16 other picks of the hash, on 61,248 files. Four of
the listed differences applied there and nothing else differed. The most frequent was a comma with
no parameter before it in a lambda. With these files `just javac-corpus` took 114 seconds, on a Mac
on which other builds ran at the same time.

**Why one token:** a file with one change is close to what a person has on screen while typing, and
it is where the two parsers are most likely to disagree about what is still valid. Larger damage
mostly tests recovery, which is not compared.

**Why a hash and not a random choice:** a failure in CI must be the same failure on a laptop.

### The list of known differences

A difference fails the check until Ferrocup is changed or the difference is listed. The list is a
table in the parser's test folder, and each entry has four things:

- an identifier, such as `unicode-version-of-a-name`;
- a hand-written input that shows it, with javac's recorded answer;
- the reason Ferrocup differs, with the section of the Java Language Specification where one
  applies;
- a rule in the comparing code that recognizes the difference from what the two sides say: the kind
  of Ferrocup's error, or the tokens or trees where the records part.

The check counts how often each entry applied and prints the counts. An entry that never applies on
its own input fails the default tests.

- **A difference is recognized by what the two sides say, never by a file's name.** A list of corpus
  files that show a difference would tie each reduced input to the file it came from, which the
  provenance rules forbid.
- **A new entry needs the maintainer's yes.** It is a place where Ferrocup departs from property 3.
- **An entry is as narrow as its rule can be made.** An entry that would excuse any error at all is
  not a listed difference: it is the comparison turned off.
- **An entry that is recognized by a kind of error names what the error is about.** The kind
  `NeedsVersion` alone is never an entry. It would excuse a wrong `NeedsVersion` on code that is
  correct at the file's version, which is the mistake the comparison is there to find. The entry
  names the construct, and its input is one that javac accepts with that construct in it.

The first entries this document expects, each to be confirmed when it is built:

| Entry                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | Why Ferrocup differs                                                                                                                                                                                                                                                  |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `/**/`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | The maintainer decided that it is an empty `/* */` comment. javac gives it as a documentation comment                                                                                                                                                                 |
| The documentation comment of the first declaration of a file, when a stray `;` starts the file, from Java 21. The javac of JDK 8 to 20 agrees with Ferrocup, so the entry does not apply there.                                                                                                                                                                                                                                                                                                                                                                                         | javac gives the declaration the comment before the `;`, and one after it only to a field or a method without modifiers. The maintainer decided that Ferrocup treats the `;` as it does in a class body, where a comment before it documents nothing                   |
| A documentation comment between the modifiers of a field or a method outside every class and what follows them, from Java 25.                                                                                                                                                                                                                                                                                                                                                                                                                                                           | javac gives it to the declaration, when no documentation comment is before the modifiers. In a class it gives none, and the maintainer decided that Ferrocup treats the two alike                                                                                     |
| A `//` comment that runs to the end of the file with no line terminator, at every version. From Java 23 a `///` comment in that place is not part of the entry, because javac gives it                                                                                                                                                                                                                                                                                                                                                                                                  | The maintainer decided that Ferrocup drops no comment. javac's scanner gives no such comment                                                                                                                                                                          |
| A Ctrl-Z that is not the last character of the file, where a token would start, at Java 16 to 26. The entry applies when it is the first thing Ferrocup reports, and the text before it, read as a file of its own, agrees with what javac gives, trees included                                                                                                                                                                                                                                                                                                                        | The javac of those versions stops reading there, and accepts the file whatever follows. Section 3.5 has a Ctrl-Z only as the last character, and the rest of the file would be dropped without a word.                                                                |
| A file that holds nothing but modifiers, the first of them an annotation, at every version.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | They belong to no declaration. Section 7.3 has none there                                                                                                                                                                                                             |
| A name after a primitive type or an array type, as in `int.A`, and type arguments after an array type, as in `A[]<B>`: an entry for each, at every version.                                                                                                                                                                                                                                                                                                                                                                                                                             | No production has either (sections 4.3 and 10.1), and javac refuses both after parsing                                                                                                                                                                                |
| A parameter with a `.` in its name that does not end in its only `this`: `A b.c` as the first one at Java 8 to 10, as a later one or in a `catch` from Java 11, as a component of a record, and in a lambda at Java 8 and from Java 11, `b.c` alone in a lambda at Java 11 to 20, and `A b.this.c.this` at every version.                                                                                                                                                                                                                                                               | Section 8.4 has only a receiver there, and javac's own versions do not agree                                                                                                                                                                                          |
| An operator directly after the type of an `instanceof`: one that holds its operands more closely, as in `a instanceof B + c`, at Java 8 to 13, and one that assigns, as in `a instanceof B += c`, at Java 8 to 14.                                                                                                                                                                                                                                                                                                                                                                      | No production has either. The javac of those versions takes the operator for a part of the type, and refuses it after parsing                                                                                                                                         |
| Type arguments before a field that another selection comes after, as in `a.<B>c.<D>e()` at every version and `a.<B>c.d()` at Java 8 and 9, annotations before an index, as in `a[1] @B [2]`, and a `>=` that ends type arguments and assigns, as in `a instanceof B<C>=d`, both at every version: an entry for each.                                                                                                                                                                                                                                                                    | No production has any of them                                                                                                                                                                                                                                         |
| Annotations before an expression that is no type and has a `::` after it, as in `@A b()::c`, at Java 8 to 25, and before a class literal of an array there, at every version.                                                                                                                                                                                                                                                                                                                                                                                                           | Section 15.13 has them on a type alone, and javac refuses the first from Java 26                                                                                                                                                                                      |
| A lambda in a constant of a label of a `switch`, in parentheses, in an index, in the middle of a `? :`, with parentheses that can be nothing else, or alone, as in `case b -> c:` at Java 8 to 11. The versions that take one differ by how its parameters are written, and the inputs show them. One in a guard is no part of the entry.                                                                                                                                                                                                                                               | No constant is a lambda (sections 14.11.1 and 15.29)                                                                                                                                                                                                                  |
| A comma among the parameters of a lambda with no parameter before it, as in `(, a) -> b`, from Java 11, and at every version a lambda where the type of a variable would be, as in `a -> b c;` and, but for Java 8, in a resource, `this` as a label, as in `this: a();`, at Java 8 an assignment to a comparison after a label, as in `a: b < c = d;`, and an initializer that is `default`, as in `default {}`: an entry for each.                                                                                                                                                    | Sections 15.27.1, 14.4, 14.7, 15.26 and 8.6 have none of them. javac's parser reads them, and Ferrocup reports each                                                                                                                                                   |
| A receiver as the parameter of a lambda, as in `(A a.this) -> b` at Java 8 and `(final A this) -> b` at Java 8 to 10.                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | Only a method has one (sections 8.4 and 15.27.1), and later versions of javac refuse each                                                                                                                                                                             |
| `var` for a parameter of a lambda with dots or brackets that have an annotation, as in `(var a @B []) -> c`, from Java 11.                                                                                                                                                                                                                                                                                                                                                                                                                                                              | No such parameter has either (section 15.27.1), and javac refuses them without the annotation                                                                                                                                                                         |
| `case a():` at Java 8 to 18, which javac reads as a call, and `case a<b> c:` at Java 8 to 16, which it reads as comparisons. Ferrocup reads patterns that need Java 21: an entry for each.                                                                                                                                                                                                                                                                                                                                                                                              | Neither is a constant (section 15.29), and one reading at every version gives an error that says what is wrong                                                                                                                                                        |
| `case null` at Java 8 to 20.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | javac refuses it after parsing, and the file's text alone shows it                                                                                                                                                                                                    |
| A primitive type after `instanceof`, as in `a instanceof int` at every version and `a instanceof int b` from Java 16, and a type pattern with a primitive type in a label, as in `case int b:`, from Java 21: an entry for each                                                                                                                                                                                                                                                                                                                                                         | They are the syntax of a preview feature. The maintainer decided that what javac refuses after parsing is reported wherever the file's text alone shows it                                                                                                            |
| A field outside every class with brackets after its first name, as in `int a[];`, from Java 25, and one that declares several and gives the first no value, as in `int a, b;`, at Java 25. javac refuses it, and Ferrocup reads it. It is recognized by javac's first error, which is at the type of such a field.                                                                                                                                                                                                                                                                      | Sections 7.3 and 8.3 have both. javac reads them in a class, and the second everywhere from Java 26                                                                                                                                                                   |
| A constant in the label of a `switch` that javac takes a part of for a pattern: with a call or with parentheses after a comparison, as in `case a() + 1:` and `case a < b ? (c > d ? 1 : 2) : 3:`, from Java 19, and with type arguments of a call or a `?` between two comparisons, as in `case a.<B>c():` and `case a < b ? c > d ? 1 : 2 : 3:`, from Java 17. javac refuses it, and Ferrocup reads it. It is recognized by the place of javac's first error, which is in the label and not inside a call, a lambda or the body of a class, by its kind, and by what the label holds. | Those with a `? :` are constants (section 15.29) that javac's parser accepts up to Java 16 or 18, so it is wrong about them. The others are none                                                                                                                      |
| A pattern in the label of a `switch` whose type has a `.` or brackets after type arguments, as in `case a<b>.c d:` at Java 21 to 23 and `case a<b>[] c:` at Java 21 to 26. javac refuses it, and Ferrocup reads it. Inside a record pattern, as in `case A(@B C<D>[] e)`, an annotation before the type does not help. It is recognized by the place of javac's first error and by the type.                                                                                                                                                                                            | Section 14.30.1 has them, later versions of javac read them with `--release 21`, and each version reads them after a `final`                                                                                                                                          |
| Brackets after the name of a lambda's first parameter, right after a type with arguments, as in `(A<B> c[]) -> d`, at every version and wherever the lambda is, also after an annotation. javac refuses it, and Ferrocup reads it. It is recognized by javac's first error, which is at the end of that type.                                                                                                                                                                                                                                                                           | Section 15.27.1 has them, and javac reads the same after a `final`                                                                                                                                                                                                    |
| Brackets after the first parameter of a lambda, where each parameter is a name alone and another one follows, as in `(a[], b) -> c`, at every version. An annotation before the brackets, several pairs, and `var` or `record` as the name change nothing. It is recognized by the shape of the parameters and by where each error of Ferrocup's is.                                                                                                                                                                                                                                    | Section 15.27.1 has brackets only after a type or after a name with a type. javac's parser takes them, leaves them out of its tree, and refuses the same after the only parameter, after a later one, after a name with a `.`, and beside a parameter with a type     |
| A record that is the first declaration of a file, with a `;` before it, as in `; record A() {}`, from Java 21. javac refuses it, and Ferrocup reads it. It is recognized by javac's only error, which is at the first such `;`, and only when no import comes after that `;`.                                                                                                                                                                                                                                                                                                           | Sections 7.3 and 7.6 have it. The javac of Java 16 to 20 reads it, and that of each later version reads a class in the place of the record, and a record after that class. The maintainer accepted the entry                                                          |
| A field or a method that is the first declaration of a file, with a `;` before it, as in `; A b;`, from Java 25, when its type is a class and no type parameters come first. javac refuses it, and Ferrocup reads it. It is recognized as the record is.                                                                                                                                                                                                                                                                                                                                | Sections 7.3, 8.3 and 8.4 have it. javac reads it with a primitive type, and after a class                                                                                                                                                                            |
| `@deprecated` in a `/** */` comment before an annotated `package` at Java 8 to 15, before a component of a record at Java 16 to 26, and before a constant of a label from Java 17. javac refuses it, and Ferrocup reads it. It is recognized by the comment, by javac's error and, but for a component, by where that is.                                                                                                                                                                                                                                                               | A comment changes no program (section 3.7). javac makes a modifier of the tag, and takes none there                                                                                                                                                                   |
| A guard after a record pattern, at Java 21 and 22, when it starts with parentheses and javac finds what may be a lambda or type arguments there, as in `case A(B b) when (c > 1) -> d;`, `when (C) d` and `when ((C) () -> d).e()`. It takes the pattern for a call and refuses it, and Ferrocup reads it. It is recognized by the `(` that the guard starts with, and by the code and the place of javac's first error, which is at the first component of the pattern. javac reads some of these guards, such as `when (c < 1)`, and the rule does not tell them apart.               | Section 14.11.1 has any expression there, and javac reads it from Java 23                                                                                                                                                                                             |
| Four differences in what a token is, which the design document for the lexer describes: runs of backslashes counted another way, a character literal outside the Basic Multilingual Plane at JDK 16 to 24, an empty string whose opening quote is an escape at JDK 13 and 14, and a decimal number that JDK 8 refuses for its exponent alone. Each is recognized by the version, javac's error and what the file holds                                                                                                                                                                  | The maintainer decided each, and the lexer's design document has the reasons                                                                                                                                                                                          |
| A construct that javac's parser accepts and Ferrocup's rejects: one entry for each row of the parser's version table whose last column says "Accepts", one for private methods of interfaces, which javac 8's own parser accepts, one for local enums, which the javac of Java 8 to 15 accepts after a modifier, and one for each of the two places where a file's text shows a preview feature                                                                                                                                                                                         | The maintainer decided that Ferrocup's parser reports it wherever the file's text alone shows it. Each entry is recognized by the construct that Ferrocup's error names, and applies only when every error Ferrocup gives for the input is the error of such an entry |

No input shows some differences, because an entry for each would be one for every odd text. None was
found to be a mistake of Ferrocup's, and a file that has one fails the comparison:

- **Nesting deeper than Ferrocup's limit.** Ferrocup reports it, and javac goes on until its stack
  ends.
- **Two listed differences in one place,** as in `; A b[];` and `; A b, c;`, where javac reports
  both.
- **Rare forms of a listed difference,** where javac's first error is at another place: a comment
  with `@deprecated` before a constant that starts with a comparison, as in `a < b ? 1 : 2`, and an
  annotation after a `.` in the first component, as in `case A(b.@B C c) when (D) e -> f();`, or
  brackets before the `(` of the pattern, which never compile.
- **Text that javac's parser accepts and that never compiles.** Its types: `A<B> @C(1) .D a;`,
  `extends record [] <C>`, `var[] @B [] a` at Java 8 and 9, `a instanceof B<C>[] < d`. Its members:
  `sealed static {}` and a first parameter `B.this c`. Its statements: `a.@B c();`,
  `try (a<b>.c) {}` and `-1++;`. Its labels, at some versions: a type pattern in parentheses,
  `case (final A b) -> c:`, and an annotation first in a constant, `case @A B::new:`. At Java 8 also
  `try (int.A _ = b) {}` and a declaration after a label.
- **Text that Ferrocup accepts, javac's parser refuses, and that never compiles:** a pattern and a
  constant in one label of a `switch`, and comparisons of a truth value there, as in
  `case (a < b > c):` at Java 17 and 18. At Java 8 also `(A<void>) a`.
- **Trees of such text,** as for `a instanceof var @B [] c`.
- **Forms of a guard that the specification has and every javac from 21 on refuses.** Ferrocup
  refuses them too, as the design document for the parser says, so nothing in the comparison shows
  them.

Three readings are not on the list, though a newer javac that acts as an older version differs on
each: the Unicode version a name is read by, a `///` line before Java 23, and `_` as the name of a
lambda's parameter at Java 8. The javac of the version itself is expected to agree with Ferrocup on
all three, and a hand-written input for each shows it. The input for names is made from the
identifier tables: for each compared version it takes a character whose class differs between that
version's table and the newest one, and puts it in a name.

### A reduced case

When the corpus or a broken file shows a bug, the test that is added is a new hand-written input,
cut down until nothing of the fetched file is left but the construct that matters, with names of its
own. Neither the input, a comment in it, its file name nor the description of its change says which
file or project it came from.

### The check of the identifier tables

This document is the home of the check. The design document for the lexer says how the tables are
made and what they hold.

A second Java source file in `tools/`, kept beside the tool that makes the tables, lists the
identifier characters of the JDK that runs it. It has no package, no dependency and no build tool.
It uses only `java.lang.Character`: for every code point from 0 to U+10FFFF it asks whether the code
point may start a Java identifier, may be part of one, and is ignorable in one, and it prints each
run of code points with the same three answers as one line. It is written in the Java of version 8,
so that every JDK from 8 on compiles and runs it.

The check runs the program on a pinned JDK of each Java version from 8 to the newest, and leaves
each list in a folder that Git ignores. A test of `ferrocup_java_lexer` that the default tests skip
reads each list and compares it with the column of the table for that Java version. They must match
for every code point. The Rust code starts no JVM, as in the comparison with javac.

- **The three answers give the class the table holds.** A code point is a start where the first
  answer is yes. Otherwise it is ignorable where the third is yes, a part where the second is yes,
  and none where all three are no.
- **Every version is checked,** and not only the six compared ones. Each version has a column of its
  own in the table, and a JDK can take code points from a later Unicode version than the one its
  documentation names.
- **The JDK of each version is pinned** as the newest is. Its build is Eclipse Temurin where one
  exists, then Azul Zulu, then Amazon Corretto. A build that also comes for macOS on ARM64 goes
  before one that does not: a Mac runs the other through Rosetta, where javac 8 took three times as
  long on a small file. So versions 8 and 16 are Azul Zulu, though Eclipse Temurin has both. None of
  the three has version 9, 10, 12 or 14 for that system, and those are Azul Zulu builds for x86-64
  there.
- **It is a check that is asked for,** with a recipe of its own and a CI job of its own, because it
  needs a JDK of each version it checks.
- **Its recorded answers are not committed.** The tables are already committed, with Unicode's data
  files, and the check compares against them.

On a Corretto build of JDK 8 and on Temurin 27 the three methods gave different answers for U+08A1
and U+180E, which is the kind of difference the check exists to find.

### Recipes and the CI job

| Recipe              | What it does                                                                                                       | Needs                                               |
| ------------------- | ------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------- |
| `just corpus`       | Runs the fetch tool's tests that need `git`, then fetches the corpus into the ignored folder                       | `git`, the network                                  |
| `just javac`        | Compiles the program, runs it on the hand-written inputs, and compares with the recorded files, then with Ferrocup | A pinned JDK of each version                        |
| `just javac-corpus` | Runs the comparison on the corpus, then makes the broken files and runs it on them                                 | The pinned JDK of each compared version, the corpus |
| `just identifiers`  | Runs the check of the identifier tables                                                                            | A pinned JDK of each version                        |
| `just doc-comments` | Runs the comparison of the documentation comment parsers with the JDK, which their design document describes       | A pinned JDK of each version, the corpus            |

`just record-javac` writes the recorded files. The recipes find each JDK in the environment, where
GitHub's Java setup action leaves it: `JAVA_HOME_21_X64` or `JAVA_HOME_21_ARM64` has the folder of
the JDK for Java 21.

The CI job for the comparison with javac runs on Linux alone. It runs on a pull request that changes
the lexer, the parser, the tree, the comparing code, the program that drives javac, the list of the
corpus or a pinned JDK, on every push to `main`, and when it is started by hand. The check of the
identifier tables has a job of its own, which runs on a pull request that changes the tables, the
tool that makes them, its Java program or a pinned JDK, on every push to `main`, and when it is
started by hand. The comparison of the documentation comment parsers has a job of its own too, which
their design document gives.

**Why Linux alone:** both sides are functions of a file's bytes and a version. The default tests
already run the comparison against the recorded answers on all three platforms.

**Why no schedule:** the JDKs and the corpus are pinned, so the answer changes only when the
repository does.

## How it is checked

This document carries property 3 of the architecture document, and it is the run over the corpus
that property 1 asks for.

| Check                                                                                                    | Against                                           | Kind                    |
| -------------------------------------------------------------------------------------------------------- | ------------------------------------------------- | ----------------------- |
| Ferrocup on each hand-written input: accepted or rejected, tokens, tree                                  | javac's recorded answers                          | Default test            |
| Each listed difference applies on its own input, and only there                                          | javac's recorded answers                          | Default test            |
| The mapping's table of token kinds covers every kind of the lexer                                        | The compiler: a missing kind does not build       | Default test            |
| The rule for making a broken file: one token changed, the same file from the same path                   | Inputs written for it                             | Default test            |
| Accepted or rejected, on every hand-written input, corpus file and broken file, at each compared version | The pinned JDK of that version                    | Check that is asked for |
| The recorded answers are what javac gives                                                                | The pinned JDK of each version                    | Check that is asked for |
| The JDK that answers for a version is the pinned build of that version                                   | The `J` record of each run                        | Check that is asked for |
| Property 3 on every corpus file at six versions                                                          | The pinned JDK of each version                    | Check that is asked for |
| The documentation comment of each declaration, on every hand-written input and corpus file               | The `D` records of the pinned JDK of each version | Check that is asked for |
| Property 3 on every broken file at six versions                                                          | The pinned JDK of each version                    | Check that is asked for |
| Property 1 on every corpus file and every broken file, also those javac gives no answer for              | The file's bytes                                  | Check that is asked for |
| Each identifier table                                                                                    | A pinned JDK of its version                       | Check that is asked for |
| The fetch tool's reading of the list                                                                     | Lists written for the test                        | Default test            |
| The fetch tool: a commit is fetched once, bytes are kept, a folder in another state stops it             | Repositories its tests make on disk, with `git`   | Check that is asked for |

The check that is asked for prints, for each version: how many inputs matched, how many were left
out and why, how often each listed difference applied, and each input that failed with the first
record where the two sides part. A run that compared no input fails, so a renamed test cannot pass
the check by running nothing.

The comparing code is itself a place where a mistake hides a real difference. A change to it, to the
program or to the list of known differences is a high-risk change, as the maintainer decided, with
the second review that one gets.

## What was consulted

- Ferrocup's product document, architecture document, roadmap and provenance rules.
- The Java Language Specification, sections 3.1, 3.3 and 3.8, for the Unicode version, what a
  Unicode escape is and what an identifier character is.
- The behavior of Eclipse Temurin 27.0.1.1+4, which was run for this document. Its source was not
  read.
  - `java --describe-module jdk.compiler` gave the packages the module exports.
  - `javap` on the classes of `com.sun.tools.javac.parser` that hold the scanner, its tokens and its
    comments gave their signatures.
  - A probe written for this document was compiled with and without `--add-exports`. Without it the
    compiler said the three packages are not visible, and with `--release` it refused the option.
    Run without it, the probe failed with an `IllegalAccessError`.
  - The probe parsed small files written for this document at `--release` 7, 8, 11, 17, 21, 25, 27
    and 28 and printed javac's errors, tokens, comments and trees. Every observation in the tables
    above comes from those runs.
  - The probe was run on chains of 10,000, 20,000 and 40,000 operands and on 10,000 nested
    parentheses, with the default stack and with `-Xss1g`.
- The same JDK, run again through its public compiler interface alone, by a second probe written for
  this document, at `--release` 27. It printed javac's tree for a chain of `else if`, of calls and
  selections, of array accesses and of operators. For each declaration with a documentation comment
  it printed the comment's text and the positions that the interface gives for the comment's tree.
- The behavior of the javac of seven JDKs, each run as itself for this document: Corretto 1.8.0_502,
  17.0.17, 21.0.11 and 25.0.1, and Temurin 11.0.32, 23.0.2 and 27.0.1.1. Their source was not read.
  - `javap` gave the signatures of the scanner's factory, of a token and of a comment on each, and
    those of the positions of a tree and of a diagnostic on JDK 8, 23 and 27.
  - A probe written in the Java of version 8 was compiled by each JDK's own `javac`. It printed the
    kind and the range of each token, and the style of each comment, of small files written for this
    document.
  - A third probe, also in the Java of version 8, printed the comments that the scanner gives with
    each token, the end of the file included. Each of the seven ran it on 24 files that end in a
    comment, written for this document.
  - The probe that asks for a comment's range as JDK 27 gives it was compiled on JDK 11, 17, 21, 23,
    24, 25 and 26 as well, and each refused it.
- The behavior of a Corretto build of JDK 8, version 1.8.0_502, on which the three methods of
  `Character` were called for U+08A1 and U+180E.
- The javac of each version from 8 to 27, a build of Eclipse Temurin or Azul Zulu, run as itself on
  files on a disk: the first hand-written inputs, and files that end in a comment.
- The behavior of git 2.54.0 on two repositories made on disk for this document.

## Open questions

None.
