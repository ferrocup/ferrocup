# Design: the lexer

This document covers `ferrocup_java_lexer`: how the text of a Java file becomes tokens, for every
Java version Ferrocup reads. It also covers the tables of identifier characters and the tool in
`tools/` that makes them, and the lexer's fuzz target. Milestone 2, Java syntax, of
[the roadmap](../roadmap.md#2-java-syntax) builds it. Where it disagrees with
[the product document](../product.md) or [the architecture document](../architecture.md), they are
right and this one changes.

## What it is for

The lexer is the first thing that reads a file as Java, and everything after it believes it. A token
with the wrong kind or the wrong end makes a tree that looks right and is not, so the formatter
would then move the wrong bytes.

It has three jobs:

- **Cut the text into tokens that cover it.** Every byte is in exactly one token, whatever the file
  holds, so the tree built on the tokens can give the file back.
- **Read the text as Java reads it.** Unicode escapes are translated before tokens are formed, so a
  keyword, a quote or a line terminator written as an escape acts as itself.
- **Read it as the file's Java version reads it.** Which characters a name may hold depends on the
  version.

It does not parse, and it does not decide where a comment belongs or what is inside a documentation
comment.

## Already decided

| Decision                                                                                                                                                                                                                                                                                                                                                                                                                                     | Recorded in                                                                              |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| `ferrocup_java_lexer` turns Java source text into tokens. It may depend on `ferrocup_text`, `ferrocup_java_version` and `ferrocup_diagnostics`                                                                                                                                                                                                                                                                                               | [The architecture document](../architecture.md#the-crates)                               |
| Ferrocup reads Java 8 through the newest release that is generally available. A file is read as one version. Something newer than that version is an error that names the version it needs. Preview features are not supported                                                                                                                                                                                                               | [The product document](../product.md#java)                                               |
| The lexer gives every token of every supported version, translates Unicode escapes, and gives whitespace and comments as tokens of their own                                                                                                                                                                                                                                                                                                 | [The roadmap](../roadmap.md#2-java-syntax)                                               |
| Every byte of a file is in exactly one token                                                                                                                                                                                                                                                                                                                                                                                                 | [The architecture document](../architecture.md#rules-that-hold-everywhere)               |
| A position is a `u32` byte offset into UTF-8 text. A file that is not UTF-8, starts with a byte-order mark or is too large is refused before it is read as Java                                                                                                                                                                                                                                                                              | [The architecture document](../architecture.md#rules-that-hold-everywhere)               |
| A line feed, a carriage return, and a carriage return followed by a line feed each end a line, and one file may hold more than one of them                                                                                                                                                                                                                                                                                                   | [The product document](../product.md#files)                                              |
| A line terminator written as a Unicode escape ends a line where the lexer translates escapes, as sections 3.3 and 3.4 of the Java Language Specification say. It stays an escape in the text, and it does not start a new line for a line number                                                                                                                                                                                             | [The architecture document](../architecture.md#rules-that-hold-everywhere)               |
| Identifier characters come from Unicode's data files. The table for a Java version is made from the Unicode version that the JDK of that version ships with, which section 3.1 of that version's Java Language Specification gives                                                                                                                                                                                                           | [The architecture document](../architecture.md#rules-that-hold-everywhere)               |
| A tool written in Rust, in the workspace for stable Rust under `tools/`, makes the tables. The data files and the tables are committed, with Unicode's license text beside them. The tool downloads a data file only when an option asks it to                                                                                                                                                                                               | [The architecture document](../architecture.md#rules-that-hold-everywhere)               |
| The data file committed for each Unicode version is `UnicodeData.txt`, the file that Unicode's smaller file of general categories is made from. What the files add to the repository is measured and written down when they are added                                                                                                                                                                                                        | Decided by the maintainer; recorded here                                                 |
| No crate for fast byte search is a dependency. [The first benchmarks](../benchmarks.md) show no need: the lexer gains 3 parts in a hundred on the corpus with one                                                                                                                                                                                                                                                                            | Decided by the maintainer; recorded here                                                 |
| Each identifier table is checked against a JDK of its version, as a check that is asked for. A small Java program lists the identifier characters that a JDK reports, and the table for that version must match. Each older JDK the check needs is pinned as the newest is                                                                                                                                                                   | Decided by the maintainer; recorded in the design document for the comparison with javac |
| The check of the identifier tables runs on a JDK of every Java version from 8 to the newest. The build of each version is pinned, and is chosen by its vendor and by the systems which it is for. In CI, a JDK is installed by GitHub's Java setup action, and a developer supplies the pinned JDKs however they see fit. A check that is asked for runs in a CI job of its own that has what it needs, and by hand with a recipe of its own | Decided by the maintainer; recorded in the design document for the comparison with javac |
| A name is read by the Unicode version of the file's Java version, and the comparison runs the javac of that version on its own JDK. A hand-written input for each compared version confirms that the two agree on a name                                                                                                                                                                                                                     | Decided by the maintainer; recorded in the design document for the comparison with javac |
| Property 3: the parser accepts what javac's parser accepts and rejects what it rejects, and where both accept, their tokens agree                                                                                                                                                                                                                                                                                                            | [The architecture document](../architecture.md#how-correctness-is-shown)                 |
| Only javac's parser is meant by property 3: an error that javac finds after parsing is not compared                                                                                                                                                                                                                                                                                                                                          | Decided by the maintainer; recorded here                                                 |
| Where javac and the Java Language Specification differ, Ferrocup follows javac, unless a design document decides a case the other way. Each case is raised with the maintainer when it is found, and written down with the section it departs from                                                                                                                                                                                           | [The architecture document](../architecture.md#how-correctness-is-shown)                 |
| `/**/` is an empty `/* */` comment, and not a documentation comment, though javac reads it as one                                                                                                                                                                                                                                                                                                                                            | Decided by the maintainer; recorded here                                                 |
| A run of `///` lines is a documentation comment from Java 23, and in a file read as an older version each `///` line is a `//` comment like any other                                                                                                                                                                                                                                                                                        | Decided by the maintainer; recorded in the design document for where a comment belongs   |
| Fuzz targets are built on `libfuzzer-sys` and run by `cargo-fuzz`, on a pinned nightly toolchain, in the workspace for nightly Rust under `tools/`. A target arrives with the first change of what it covers                                                                                                                                                                                                                                 | [The architecture document](../architecture.md#how-fuzzing-is-done)                      |
| No `unsafe` code. A library crate never panics, prints or exits, and returns typed errors. A debug assertion is the one exception: it may check what a crate already promises, because a release build leaves it out, and a test or fuzzing build keeps it                                                                                                                                                                                   | [The architecture document](../architecture.md#rules-that-hold-everywhere)               |
| An outside tool is run, never read. A specification is cited by section, and its grammar text is never copied                                                                                                                                                                                                                                                                                                                                | [The provenance rules](../agents/provenance.md#what-you-may-use)                         |
| Snapshot tests use `expect-test`, and property tests use `proptest`                                                                                                                                                                                                                                                                                                                                                                          | [The roadmap](../roadmap.md#1-groundwork)                                                |
| The value of a character, a string and a text block is worked out in this crate, beside the values of numbers, when the first reader needs it                                                                                                                                                                                                                                                                                                | Decided by the maintainer; recorded here                                                 |
| Unicode's license text reaches `ferr licenses` as a committed file. It is committed beside the data files, and the tool that writes the license notices reads it from there                                                                                                                                                                                                                                                                  | Decided by the maintainer; recorded here                                                 |
| The tool that makes the identifier tables downloads a data file by running `curl`, and only when `--download` asks                                                                                                                                                                                                                                                                                                                           | Decided by the maintainer; recorded here                                                 |
| `_` is a contextual keyword, like any other. The lexer gives it as an `Identifier` at every version and reports nothing about it. The parser applies what each version says                                                                                                                                                                                                                                                                  | Decided by the maintainer; recorded here and in the design document for the syntax tree  |
| A SUB character at the end of a file is accepted by the lexer, as the byte and as a Unicode escape. The parser reports the escaped one where the javac of the file's version refuses it                                                                                                                                                                                                                                                      | Decided by the maintainer; recorded here and in the design document for the parser       |
| Ferrocup at a Java version does what the javac of that version does, and not what a newer javac does when `--release`, `--source` or `--target` names that version. Where the two are known to differ, the version's own javac is followed and the difference is written down                                                                                                                                                                | The architecture document                                                                |

## Decisions

In this document, "javac was seen to" means the fact was learned by running javac while this
document was written. "What was consulted" names the versions. Each such fact becomes a test of the
comparison with javac, so that a later javac that changes it is noticed.

### The lexer gives tokens and errors, and never fails

```rust
pub fn lex(text: &SourceText, version: JavaVersion) -> Lexed;

pub struct Lexed { pub tokens: Vec<Token>, pub errors: Vec<LexError> }
pub struct Token { pub kind: TokenKind, pub range: TextRange }
pub struct LexError { pub kind: LexErrorKind, pub range: TextRange }
```

`SourceText` and `TextRange` are `ferrocup_text`'s, and `JavaVersion` is `ferrocup_java_version`'s.
A `SourceText` has already passed the check of a file, so the lexer never sees text that is too
large for a `u32`.

- **The tokens cover the text,** in order, with no gap and no overlap. No token is empty but the
  last, which is the end of the file: an empty token at the length of the text.
- **Any text gives tokens.** What is wrong is an error beside the tokens, in order of where each
  starts. A file with any error has a syntax error.
- **A wrong token keeps the kind it was meant to be.** A string with no closing quote is still a
  string, with an error. Only text that starts no token at all gets the kind `ErrorToken`.
- **An error is a kind and a range.** `LexErrorKind` is an enum with one variant for each thing that
  can be wrong, and a text for each that says what is wrong. How a lexer's error becomes one of the
  syntax errors a person sees is for the design document for the parser, which reports both.

**Why:** a lexer that stopped at the first mistake could not put every byte in a token, and property
1 is promised for every file, broken ones included. Keeping the kind of a broken literal lets the
parser go on as if it were whole, so one mistake gives one error. The end-of-file token gives the
parser a token to look at wherever it is, and gives a comment at the very end of a file a token to
stand before.

### The kinds of token

`TokenKind` is an enum generated from the grammar description of `ferrocup_java_syntax`, by the
generator that the design document for the syntax tree describes. Each `token` item of the
description is one kind, and the line of documentation above the item cites the section of the Java
Language Specification the kind comes from. The generated file is `src/generated/token_kinds.rs` in
this crate. It is committed and never edited by hand, and the generator's check fails when it is out
of date.

| Group      | Kinds                                                                                                                                                                          | Section  |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------- |
| Whitespace | `Whitespace`: a run of spaces, tabs and form feeds. `LineTerminator`: one line terminator                                                                                      | 3.4, 3.6 |
| Comments   | `LineComment`, `DocLineComment`, `BlockComment`, `DocComment`                                                                                                                  | 3.7      |
| Names      | `Identifier`                                                                                                                                                                   | 3.8      |
| Keywords   | One kind for each of the 50 reserved words, `const` and `goto` included, named for the word with `Kw` after it, as `ClassKw` is. `_` is not one of them: it is an `Identifier` | 3.9      |
| Literals   | `True`, `False`, `Null`, `IntLiteral`, `LongLiteral`, `FloatLiteral`, `DoubleLiteral`, `CharLiteral`, `StringLiteral`, `TextBlock`                                             | 3.10     |
| Separators | One kind for each of the twelve                                                                                                                                                | 3.11     |
| Operators  | One kind for each, apart from the four that start with two `>`                                                                                                                 | 3.12     |
| Other      | `ErrorToken`: text that starts no token. `Eof`: the end of the file                                                                                                            |          |

A number's kind says its type: an integer with an `l` or `L` at its end is a `LongLiteral`, and a
floating-point number with an `f` or `F` is a `FloatLiteral`.

The same file holds what else the description says of a token: the fixed text of a kind that has
one, the table from a word to the reserved word it spells, and the list of the words that are
keywords only in some places, which "Names and keywords" below uses.

**Why:** the maintainer decided that the kinds are generated, so that the name of each token is
written once. The lexer sits above `ferrocup_java_syntax` in the table of crates, and so cannot use
the kinds that crate holds. Nothing stops the generator from writing a file into each crate, and the
lexer still depends on no crate below it in that table. The kinds of token of `SyntaxKind` are
generated from the same items, and are matched to these by a `match` with no catch-all arm. A list
written by hand in this crate was considered. It loses because every token would be named twice,
with a rule in the description to say which name of one list is which name of the other.

### What depends on the Java version, and what does not

| What                                    | At every version           | What the version changes                                                                                           |
| --------------------------------------- | -------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| The characters of a name                |                            | The table of the file's version is used                                                                            |
| A text block                            | Read as one `TextBlock`    | Before Java 15, an error that names Java 15 (JEP 378)                                                              |
| The escape sequence `\s` in a literal   | Read as an escape sequence | Before Java 15, an error that names Java 15 (JEP 378)                                                              |
| `_`                                     | `Identifier`               | Nothing here. The parser gives it the kind of the keyword from Java 9, and applies what each version says about it |
| A comment that starts with `///`        | `DocLineComment`           | Nothing here. Whether it is documentation is decided where comments are classified (JEP 467)                       |
| A word that is a keyword in some places | `Identifier`               | Nothing here. The parser gives it its kind, and knows the version each needs                                       |
| Everything else                         | The same                   |                                                                                                                    |

The error for a newer construct is `LexErrorKind::NeedsVersion`, which holds the construct and the
version. The lexer knows two such constructs, a text block and the escape sequence `\s`. They are
two and not one, so the parser, which reports a construct once in a file as its design document
says, reports each of them once.

`_` is a name at Java 8 and a keyword from Java 9. The maintainer decided that it is handled as a
word that is a keyword only in some places: the lexer gives it as an `Identifier` at every version,
and the parser applies what each version says. javac's scanner gives `_` a kind of its own at every
version, so the comparison with javac has a rule for it.

**Why:** [the product document](../product.md#java) asks for an error that names the version, and an
error that says "unclosed string" for a text block in a Java 11 project would not tell a person what
to change. Reading the newer form at an older version takes nothing away from that version: no file
that is correct before Java 15 starts a token with three double quotes, because two literals never
stand side by side, and none uses `\s`, which was no escape sequence. javac was seen to do the same,
and to name text blocks in its error for both. Kinds that do not change with the version keep the
parser's rule for each construct in one place.

### Unicode escapes are translated by one reader, and tokens keep their bytes

Section 3.3 has the text translated before tokens are formed. Ferrocup does not make a translated
copy. The lexer reads the text through one cursor, which gives one **unit** at a time: a character,
the bytes it was written as, and whether it was written as an escape. Every decision the lexer makes
is about units. Every range it gives is in bytes of the file. So a token's text is always the file's
own bytes, escapes included, and a token never ends inside an escape.

A unit is one of:

- a character written as itself;
- a character written as an escape: a backslash, one or more `u`, and four hexadecimal digits;
- a character outside the Basic Multilingual Plane written as two escapes, a high surrogate and then
  a low one, which make one unit;
- a surrogate written as an escape with no partner. It is not a character. A string, a character
  literal or a comment may hold one, as javac was seen to accept, and anywhere else it starts no
  token. The javac of JDK 8 alone accepts a file that ends in an escaped high surrogate.

What an escape makes is never read again as the start of another escape.

The cursor is private. The crate offers its work once more, as one public function: given a text and
a range of it, it gives the units of that range in order, each with the range of bytes it was
written as. `ferrocup_java_doc` uses it to read the inside of a documentation comment, as its design
document asks, and `ferrocup_java_format` to find where a line ends in text that it copies, so the
rule for escapes is still written once. Nothing else outside this crate needs it.

**Why:** one reader means the rule for escapes is written once. A copy of the text with escapes
translated was considered. It loses because every range would then have to be mapped back to the
file, and a wrong mapping is exactly the kind of mistake that looks right.

### Which backslash starts an escape

A backslash written in the file starts a Unicode escape when a `u` follows it and one of these
holds:

- the unit before it was written as a Unicode escape; or
- the run of backslashes directly before it has even length, counting a backslash written as an
  escape as one of the run.

The cursor keeps two facts to decide this: whether the last unit was an escape, and whether the run
of backslashes that ends at the last unit is odd or even.

This is what javac was seen to do. In the table, `B` is a backslash written in the file, `E` is a
backslash written as an escape, and `A` is the letter A written as an escape: a backslash, `u` and
`0041`. Each row is the inside of a string literal.

| Written          | What javac read                                                         |
| ---------------- | ----------------------------------------------------------------------- |
| `B A`            | Two backslashes and the characters `u0041`: the second starts no escape |
| `B B A`          | Two backslashes and `A`                                                 |
| `E E`            | Two backslashes: the second escape is read                              |
| `E A`            | A backslash and `A`: the escape is read, though one backslash is before |
| `E B A`          | Two backslashes and `A`                                                 |
| `E E B A`        | Four backslashes and `u0041`                                            |
| `B E`            | Two backslashes and `u005c`                                             |
| `B E A`          | Two backslashes, `u005c` and `A`                                        |
| `E` then `u0041` | A backslash and `u0041`: what an escape makes starts no escape          |

**Why:** property 3 is agreement with javac, and the javac of each of seven JDKs, from 8 to 27, gave
these nine answers. Section 3.3 is the specification of this rule. In the editions for Java 17 and
later its wording is the rule above, and it gives all nine. The editions for Java 8 and 11 word it
another way: a backslash is eligible when the number of backslashes that contiguously precede it is
even. They do not say what a backslash that came from an escape counts as. Read on the text of the
file, that wording gives eight of the nine rows. For `E B A` it has the last backslash start no
escape, which would leave three backslashes and `u0041`. The javac of JDK 8 and of JDK 11 read two
backslashes and `A` there, as the later wording has it. So at Java 8 and 11 Ferrocup follows javac
and not the older wording, as the architecture document decides where the two differ. It is written
down as a difference from the wording of section 3.3 in those two editions.

Three cases beyond the table are differences from javac. In each, some versions of javac count the
run in another way, and Ferrocup reads it as the table and the later wording have it, at every
version. Every text of up to four pieces, from a list of ten such as `B`, `E`, an escape and a
surrogate, was read by the javac of each JDK from 8 to 27, inside a string and inside a comment.
Outside the three cases, each javac accepted and refused the same texts as Ferrocup, and gave each
string the same value.

| Backslashes written in the file, right after           | The javac that differs                        | How it counts them            |
| ------------------------------------------------------ | --------------------------------------------- | ----------------------------- |
| A high surrogate written as an escape, with no partner | JDK 16 to 27                                  | It leaves out the first       |
| A `*` in a `/*` comment, that of its opening included  | JDK 8 to 15                                   | It leaves out the first       |
| A backslash written as an escape                       | JDK 8 to 15 in a comment, and JDK 16 anywhere | It leaves out the escaped one |

In the third case those versions of javac do what the older wording says, so there Ferrocup departs
from both. Following them would take one rule for comments and another for strings, at some versions
only, for a text that is hardly ever written.

A case beyond these where javac surprises is brought to the maintainer and becomes a listed
difference or a rule here.

### A malformed escape is reported once, and then read as written

An eligible backslash and `u` that four hexadecimal digits do not follow is an error, as javac was
seen to report, in a comment as much as anywhere else. The digits are those of ASCII, as section 3.3
has them. The javac of JDK 16 to 27 also takes a digit of another script, such as a fullwidth one,
and that of JDK 8 to 15 refuses it. The lexer reports it once, over the backslash, the `u`s and the
digits that were there. It then reads those characters as themselves, and the backslash is marked so
that it is not reported again. Outside a literal or a comment that backslash starts no token, so it
is an `ErrorToken`.

**Why:** the bytes must be in some token, and reading them as written needs no special rule for
which token that is.

### A line terminator is a token of its own, however it is written

`LineTerminator` is one line feed, one carriage return, or a carriage return followed by a line
feed, after escapes are translated. So a carriage return and the line feed after it are one token
whether each is written as itself or as an escape, in any mix. javac was seen to treat each mix as
one line terminator inside a text block. Nothing else ends a line: a form feed is whitespace, a
vertical tab starts no token, and U+0085, U+2028 and U+2029 are ordinary characters, which javac was
seen to keep inside a `//` comment.

A `LineTerminator` token is **written out** when it holds a carriage return or a line feed as a byte
of the file, and **escaped** when it holds none, so that each of its characters is written as an
escape. A token that mixes the two, such as a carriage return as a byte and the line feed after it
as an escape, is written out. A written-out token holds exactly one line ending of the file's bytes,
as `ferrocup_text` counts them, and an escaped token holds none.

A line terminator written as an escape does everything a line terminator does:

- it ends a `//` comment, so the text after it on the same line of the file is code;
- inside a string or a character literal it is the same error as a real one;
- inside a text block it ends a line of the block, and it can be the line terminator that must
  follow the opening quotes.

javac was seen to do each of these.

A reader that asks "is there a line break here, as Java sees it" looks for a `LineTerminator` token.
A reader that asks "which line of the file is this" asks `ferrocup_text`, whose index of lines
counts only the bytes of the file. Between two tokens, the two answers differ at an escaped
`LineTerminator` token, and only there: the token is one, and the line number does not move. At a
written-out token the line number moves by one.

**Why:** this is the architecture document's rule, put where a reader can see which half is whose.
One token per line terminator lets the formatter and the placing of comments count blank lines by
counting the tokens that are written out.

### Whitespace, and a Ctrl-Z at the end

`Whitespace` is a run of spaces, tabs and form feeds (section 3.6), and never includes a line
terminator.

Section 3.5 lets a file end with the ASCII SUB character, Ctrl-Z. One SUB byte that is the last byte
of the file, at a place where a token would start, is a `Whitespace` token. A SUB anywhere else is
not: inside a name it is one of the characters a name ignores, and elsewhere it starts no token. So
is a SUB written as an escape, when the escape is the last thing in the file. The lexer reports
neither, as the maintainer decided. The parser reports the escaped one at the versions whose javac
refuses it, as its design document says.

**Why:** every javac that was run accepts the byte at the end. They part on the escape. javac
27.0.1.1 refuses it, at its own version and with `--release 8`. The javac of 1.8.0_502, 17.0.17,
21.0.11, 23.0.2, 24.0.2, 25.0.1 and 26.0.1 accepted it, each run as itself. Ferrocup at a Java
version does what the javac of that version does, as the architecture document says, so what javac
27 does with `--release 8` does not decide Java 8. The lexer's answer is the same at every version,
and the parser, which applies what a version says, holds the difference.

The javac of JDK 16 to 26 stops reading at a SUB wherever a token would start, and accepts the file
whatever comes after it, a whole class included. The javac of JDK 8 to 15 and of 27 refuses a file
with anything after the SUB, a line feed included. Ferrocup reports such a SUB at every version, as
section 3.5 has it, because the text after it would be dropped without a word. This is a difference
from javac.

### Comments

- **`LineComment`** runs from `//` up to, and not including, the next line terminator, or to the end
  of the file. **`DocLineComment`** is the same, starting with `///`. Each line is its own token.
- **`BlockComment`** runs from `/*` to the first `*/`. **`DocComment`** is the same, starting with
  `/**`. The comment `/**/` is a `BlockComment`: its second star is part of its end, as the grammar
  of section 3.7 has it. javac 27 was seen to read it as a documentation comment, so this is a
  listed difference from javac. Comments do not nest.
- **A block comment with no end** runs to the end of the file, with an error.

Escapes are translated inside a comment as everywhere else, so a comment's end may be written with
them, as javac was seen to accept.

The kinds say only how a comment is written. Whether a `///` comment is documentation at the file's
version, how several lines make one comment, and which declaration a comment documents are decided
where comments are classified.

**Why:** the four kinds cost nothing here and save every reader from looking at the first bytes of a
comment's text.

### Names and keywords

A name starts with a character of the class start and goes on through characters of the classes
start, part and ignorable, by the table of the file's version (section 3.8).

A name's **text for comparing** is its text with escapes translated and the ignorable characters of
the Basic Multilingual Plane removed. An ignorable character outside that plane, such as U+E0001, is
part of the name like a letter. The crate gives it as a function. The lexer takes a name for a
reserved word, or for `true`, `false` or `null`, when its text for comparing is that word. So a
keyword may be written with escapes, and with ignorable characters inside it. Two names are the same
name when their texts for comparing are equal.

The words that are keywords only in some places, such as `record`, `var`, `yield`, `sealed`,
`permits` and `when`, are `Identifier` tokens. So is `_`, which is a keyword from Java 9. The crate
gives a function from a name's text for comparing to the contextual keyword it spells, and the
parser decides where one is a keyword. The list of those words is generated from the `contextual`
items of the grammar description, with the kinds of token. `non-sealed` is an identifier, a `-` and
an identifier, which the parser reads as one modifier when no byte stands between them. They stay
three tokens in the tree.

**Why:** javac was seen, at versions 8 and 27, to read `class` with a zero-width space inside it as
the keyword, to treat two names that differ only by such a character as one name, and to refuse the
character at the start of a name. Following it is what property 3 asks, and what the architecture
document decides where javac and the specification differ. Reading such a word as a name was
considered, on the ground that section 3.9 spells each keyword in ASCII. It loses because it would
make Ferrocup reject a file javac accepts, for no gain to anyone. It is written down as a difference
from the wording of section 3.9.

`Character.isIdentifierIgnorable`, by which section 3.8 says what two names have in common, does not
stop at the Basic Multilingual Plane. javac does: the javac of each JDK from 8 to 27 took `class`
with U+E0001 inside it for a name, and two names that differ by that character for two names. The
text for comparing follows javac here for the same reason.

### Literals

Numbers follow sections 3.10.1 and 3.10.2. A number is one token as far as its digits, underscores,
radix prefix, fraction, exponent and suffix run. What is wrong inside it is an error on that one
token: no digits after `0x` or `0b`, an underscore that is not between two digits, an `8` or a `9`
in an octal number, a digit above `1` in a binary number, an exponent with no digits, or a
hexadecimal fraction with no `p` exponent. javac's parser was seen to reject one example of each.

A character literal (3.10.4) holds one unit or one escape sequence. With none, with more than one,
with a line terminator, or with a character outside the Basic Multilingual Plane, it is one
`CharLiteral` with an error. A string literal (3.10.5) ends at its closing quote. The escape
sequences are those of section 3.10.7, and any other backslash in a literal is an error. An octal
escape takes at most three digits, and three only when the first is `0` to `3`.

The javac of JDK 16 to 24 accepts a character literal of one character outside the Basic
Multilingual Plane, and keeps only its high surrogate. The javac of JDK 8 to 15 and of 25 to 27
refuses it, as section 3.10.4 does, and Ferrocup refuses it at every version. This is a difference
from javac.

The javac of JDK 13 and 14 refuses an empty string literal whose opening quote is written as a
Unicode escape. That of every other JDK from 8 to 27 accepts it, as section 3.3 has it, and Ferrocup
accepts it at every version. This is a difference from javac too.

A text block (3.10.6) opens with three double quotes, then any whitespace, then a line terminator,
and closes at the next three double quotes that no backslash hides. Text between the opening quotes
and the end of their line is an error, and the block is still one token. Inside a text block, and
only there, a backslash before a line terminator is an escape sequence.

**The lexer does not work out what a literal means,** with one exception. javac's parser was seen to
reject a number that is out of range for its type: an `int` or `long` that is too large, a
floating-point number that is too large, and one that is not zero and rounds to zero. It accepts
`2147483648` only after a unary minus. So the crate has functions that give the value of an integer
or floating-point literal from its text, correctly rounded, and the parser, which sees the minus,
reports the range. The value of a character, a string or a text block is not needed to accept or
reject a file. It is worked out in this crate, beside the values of numbers, when the first reader
needs it.

The javac of JDK 8 refuses some decimal floating-point numbers as too large by their exponent alone:
`0.000000000000000000001e326`, whose value is 1e305, is one. That of each JDK from 9 to 27 accepts
them and gives the right value, and Ferrocup does at every version. This is a difference from javac.

**Why:** the range of a number is part of what javac's parser rejects, so property 3 needs it in
this milestone. The functions sit here because they read a token's text by the lexer's own rules.

### Operators, and `>`

Separators and operators follow sections 3.11 and 3.12, the longest match first, with one departure:
the lexer never joins a `>` to what follows it. `>` and `>=` are the only tokens that start with
`>`. So `>>`, `>>>`, `>>=` and `>>>=` come out as two or three tokens with no byte between them, and
the parser reads them as one operator where it reads an expression. They stay separate tokens in the
tree, as the design document for the syntax tree says.

**Why:** section 3.5 already makes an exception to the longest match for `>` where type arguments
close, which a lexer cannot see. Never joining means the parser never splits a token, so the tree's
tokens stay the lexer's, one for one, as the design document for the syntax tree needs. The
comparison with javac puts the two sides in the same terms before it compares tokens, as its design
document says.

### Where a wrong token ends

The comparison with javac compares tokens only in files both accept, so these ends are chosen for a
clear error and for work that stays linear, and not to match javac's recovery.

| What is wrong                              | Where the token ends                                                                               |
| ------------------------------------------ | -------------------------------------------------------------------------------------------------- |
| A string with no closing quote             | Before the line terminator, or at the end of the file                                              |
| A character literal that is not closed     | At the next `'` on the line if there is one, and otherwise after its first unit or escape sequence |
| A block comment or a text block not closed | At the end of the file                                                                             |
| Characters that start no token             | After the run of such characters: one `ErrorToken` for the run                                     |

**Why:** a string cannot hold a line terminator, so its line is the most it can be, and ending there
keeps one mistake from changing how the rest of the file is read. A comment and a text block can
span lines, so nothing but the end of the file is a better guess.

### The tables of identifier characters

Section 3.8 defines a Java letter and a Java letter-or-digit by `Character.isJavaIdentifierStart`
and `Character.isJavaIdentifierPart`. Each code point has one of four classes at each Java version:

- **start:** general category Lu, Ll, Lt, Lm, Lo, Nl, Sc or Pc;
- **part:** general category Nd, Mn or Mc;
- **ignorable:** U+0000 to U+0008, U+000E to U+001B, U+007F to U+009F, and general category Cf;
- **none.**

A start may also continue a name, and so may a part or an ignorable. These are the rules that the
documentation of `Character` gives for the three methods. They were checked while this document was
written: on JDK 17, 21, 25, 26 and 27, the classes worked out from the JDK's own general categories
by these rules equal what the three methods answer, for every code point. On JDK 8 and 11 they
differ at some code points (5,802 and 5), because those JDKs report a general category from a later
Unicode version for some characters and do not let it reach names. That is why the tables are made
from the data files of the right Unicode version and not from what a JDK says a category is.

All versions share one table: a sorted list of ranges of code points, each with the index of a row,
and a row gives the class at each Java version from 8 to the newest. A lookup answers an ASCII
character from a fixed array and anything else by a binary search. The table is a generated file,
`src/generated/identifier_tables.rs`, with Unicode's license text in a file beside it. That file is
only a file: the crate's code does not include it, and the crate gives no constant for it. A
compile-time assertion fails when the table has no column for a version `ferrocup_java_version`
lists, so a new Java version cannot be added without its Unicode data.

The table is private. The crate answers two questions from it, each with a public function that
takes a character and a Java version: whether a name may start with the character, and whether it
may go on with it, as a start, a part or an ignorable. The lexer reads a name with the same two.
`ferrocup_java_doc` reads the names in a documentation comment with them, as its design document
says.

**Why:** one table with a column for each version is small, because few code points change class
between versions, and it makes "what changed between two versions" something a test can print. A
table for each Unicode version was considered and is the same data, stored many times.

### The tool that makes the tables

The tool is a crate in the workspace for stable Rust under `tools/`, with no dependencies. Beside it
are:

- **a list of versions:** for each Java version, the Unicode version its names follow, with where
  that is stated, and any code points that version takes from a later Unicode version;
- **the data files:** `UnicodeData.txt` of each Unicode version the list names, each in a folder
  named for its version, and the license text they are under. It is one text for all of them, the
  Unicode License V3: Unicode's page on copyright puts every version's data files under it.

Run with no option, the tool reads the list and the committed data files, and writes the table and
the copy of the license text beside it. Run with `--check`, it writes nothing, and fails when what
it would write differs from what is committed. The one command that runs every default check runs
that. Run with `--download <version>`, it fetches that version's `UnicodeData.txt` from Unicode's
own site, and does nothing else. It never fetches otherwise. It fetches by running `curl`, as the
maintainer decided.

The list comes from the documentation of `Character` for each Java version, which names its Unicode
version, as section 3.1 points to. Read for every version from 8 to 27, it gives eleven Unicode
versions:

| Java versions | Unicode version |
| ------------- | --------------- |
| 8             | 6.2             |
| 9, 10         | 8.0             |
| 11            | 10.0            |
| 12            | 11.0            |
| 13, 14        | 12.1            |
| 15 to 18      | 13.0            |
| 19            | 14.0            |
| 20, 21        | 15.0            |
| 22, 23        | 15.1            |
| 24, 25        | 16.0            |
| 26, 27        | 17.0            |

No version takes a code point from a later Unicode version into a name. Three take some for other
uses:

- **Java 8** takes the Currency Symbols block from Unicode 10.0, U+9FCD to U+9FEF from 11.0, the
  block CJK Unified Ideographs Extension E from 8.0, and U+32FF from 12.1. Its documentation says
  names follow 6.2 alone. A JDK 8 agrees: its methods for names differ from its own general
  categories at 5,802 code points, which are U+20BB to U+20BF, U+9FCD to U+9FEF and U+2B820 to
  U+2CEA1.
- **Java 11** takes U+9FEB to U+9FEF from 11.0 and U+32FF from 12.1. Its documentation says names
  follow 10.0 alone, and a JDK 11 differs at those five code points and no other.
- **Java 12** takes U+32FF, and its documentation says nothing about names. Every JDK tried gives
  that code point the category of a symbol that cannot be in a name, so the answer is the same
  either way.

The table is read from documentation. The table of characters that comes of it was compared once
with the three methods of a JDK of each version from 8 to 27, which "What was consulted" lists, and
agreed for every code point. The check against a JDK of every version is what holds each row.

The eleven data files add 20 MB to a checkout, and about 0.3 MB to what a clone fetches, because Git
packs each as its difference from another. The table is 36 KB.

**Why:** a tool that fetches only when told to cannot bring a new file in by accident, and a default
check that never touches the network can then check that the table matches the data. Running `curl`
keeps an HTTP client out of the dependencies. No checksum is kept: a committed file is fixed by Git,
and the check against a JDK below compares the whole result with an independent source.

### Each table is checked against a JDK of its version

The design document for the comparison with javac is the home of this check, and describes it. A
Java source file in `tools/` lists the identifier characters of the JDK that runs it. For every code
point it asks the three methods, and it prints each run of code points with the same three answers
as one line. It is written in the Java of version 8, so that every JDK from 8 on compiles and runs
it. The check, which is asked for, runs the program on a pinned JDK of a version and compares the
lines with the column of the table for that Java version. They must match for every code point.

**Why:** the table is made from Unicode's data by rules read from documentation. The JDK is the
thing section 3.8 actually names, so it is the judge of both the data and the rules.

### Fast paths, and a debug build that lexes twice

Reading one unit at a time through the cursor is the definition of the lexer. For speed, the lexer
also has fast paths that look at bytes directly where no escape can be involved: a run of ASCII
whitespace, the ASCII characters of a name or a number, the inside of a comment or a string up to
the next byte that could matter, and an operator matched from its bytes. A fast path stops at every
backslash and every byte that is not ASCII, and hands back to the cursor.

In a build with debug assertions, `lex` runs twice, once with the fast paths and once with every
unit read through the cursor, and asserts that the two results are equal. Every test of every crate
that lexes runs with debug assertions on, and so does the fuzz target.

**Why:** a fast path is a second copy of a rule, and two copies can disagree. The disagreement would
be on unusual input, such as an escape in the middle of an operator, where no hand-written test
looks. Running both wherever tests run turns every test in the repository into a test of the fast
paths. The assertion fails only on a mistake in Ferrocup and is absent from a release build. It
checks what the crate already promises, that the fast paths give what the cursor gives, so it is the
debug assertion that the architecture document allows a library crate.

### The lexer's work is linear

The lexer reads forward. The few places that look ahead, such as the search for a closing `'` on a
line, remember how far a failed search went, so no byte is searched twice for the same reason. A
count of the units the cursor decodes and of the bytes a fast path reads, kept only in tests, is
compared with the length of the text on inputs built to provoke repeated searches.

**Why:** property 2 forbids a hang, and a lexer that is quadratic on a long line of quotes hangs in
practice.

### The fuzz target

There is one target, `lex`, in the workspace for nightly Rust under `tools/`. The first byte of the
input picks the Java version and one of two ways to read the rest:

- **as bytes,** which become a `SourceText` if they pass the check of a file, and are dropped if
  they do not;
- **as a list of fragments:** each byte picks a fragment of Java from a fixed list, such as a
  keyword, a quote, a backslash, part of a number, or a line terminator, and one bit says whether
  the fragment is written as Unicode escapes.

The target lexes the text and calls the crate's check of a result: the tokens cover the text, each
boundary is between two characters and not inside an escape, the errors are in order and inside the
text, and every `ErrorToken` has an error. The target is built with debug assertions on, so the fast
paths are compared at the same time. `cargo-fuzz` builds a target that way unless it is told not to,
and its option `--debug-assertions`, which `just fuzz` gives, says so. A `debug_assert!` that fails
was seen to stop a run.

**Why:** random bytes rarely form an escaped quote inside a text block. The fragments reach those
states in seconds. One target with two ways of reading keeps one set of times to run, as the
architecture document sets them for a target.

## How it is checked

The lexer carries property 1 for tokens, its share of property 2, and the token half of property 3,
of [the architecture document](../architecture.md#how-correctness-is-shown).

| Check                                                                                                                       | Against                          | When                 |
| --------------------------------------------------------------------------------------------------------------------------- | -------------------------------- | -------------------- |
| Snapshot tests: for each rule above, a small input and its tokens and errors, with the section it comes from                | Expected output reviewed by hand | Default              |
| A property test: for any text and any version, every byte is in exactly one token, and the crate's check of a result passes | The invariants                   | Default              |
| The fast paths against the cursor, in every test                                                                            | Each other                       | Default, debug build |
| The count of decoded units and of bytes a fast path reads, on inputs built to provoke repeated searches                     | A fixed multiple of the length   | Default              |
| The table: its ranges are sorted and do not overlap, the ASCII array agrees with it at every version, and `--check` passes  | The committed data files         | Default              |
| The tool: its reading of a data file, on small data written for the test                                                    | Expected output                  | Default              |
| The fuzz target, for 30 seconds while the lexer is written or changed and for 3 minutes before it is called done            | The invariants                   | Asked for            |
| Each table against a JDK of its version                                                                                     | The JDK                          | Asked for            |
| The comparison with javac on inputs written for it, as its design document describes                                        | javac's recorded answers         | Default              |
| The comparison with javac itself, and on the corpus                                                                         | javac                            | Asked for            |

A test that needs a Unicode escape never holds one in its source. A helper builds it from a
backslash and the digits, as the pitfall in [AGENTS.md](../../AGENTS.md#pitfalls) asks.

## What was consulted

- [The product document](../product.md), [the architecture document](../architecture.md),
  [the roadmap](../roadmap.md) and [the provenance rules](../agents/provenance.md).
- The Java Language Specification, sections 3.1 to 3.12, cited by number. The numbers are those of
  the editions for Java 15 and later, where text blocks are section 3.10.6 and escape sequences are
  section 3.10.7. The editions for Java 8 to 14 have no section for text blocks, and escape
  sequences are section 3.10.6 there. Each cited section was read in the edition for Java 25, by its
  title and by the sentence this document leans on, and every number is right. The titles of
  sections 3.10.6 and 3.10.7 were also read in the editions for Java 8, 14, 15 and 17. Section 3.3
  was read in the editions for Java 8, 11, 15, 16, 17, 21, 25 and 27: those up to 16 have the older
  wording, and those from 17 have the later one.
- JEP 378, for the version of text blocks and of the escape sequences that came with them, and JEP
  467, for the version of `///` comments.
- **javac, run on small files written for this document.** The cases of "Which backslash starts an
  escape" were run on the javac of JDK 8 (Corretto 8.502.07.1), JDK 17 (Corretto 17.0.17.10.1) and
  JDK 27 (Temurin 27.0.1.1+4). They were run again with the letter n in place of A, so that each row
  is a string that javac accepts or one error, on the javac of seven JDKs, each as itself: Corretto
  1.8.0_502, 17.0.17, 21.0.11 and 25.0.1, and Temurin 11.0.32, 23.0.2 and 27.0.1.1. All seven gave
  the table's answers. The other facts marked "javac was seen to" were run on JDK 27, with
  `--release 8` as well for keywords, names and Ctrl-Z, and on JDK 8 for those three. Whether
  javac's parser alone rejects a file was asked through its public compiler interface, by parsing
  without the later steps.
- **The javac of each JDK from 8 to 27,** each as itself, for the texts of four pieces that "Which
  backslash starts an escape" speaks of, and for what "Names and keywords" and "Literals" say of a
  range of JDKs. The builds were Temurin 8.0.514, 11.0.32, 17.0.21.1, 18.0.2.1, 19.0.2, 20.0.2,
  21.0.13.1, 22.0.2, 23.0.2, 24.0.2, 25.0.5.1, 26.0.2.1 and 27.0.1.1, and Zulu 9.0.7.1, 10.3.5.0,
  12.3.11.0, 13.54.17.0, 14.29.23.0, 15.46.17.0 and 16.32.15.0.
- The published documentation of `java.lang.Character` for each Java version from 8 to 27, for the
  Unicode version it names and the code points it takes from a later one.
- **`java.lang.Character`, run on JDK 8, 11, 17, 21, 25, 26 and 27,** for the rules of the three
  classes. For the comparison with the table, the three methods were run on the twenty JDKs that the
  item on javac above names, for every code point that is not a surrogate.

No source of javac or of the JDK was read.

## Open questions

None.
