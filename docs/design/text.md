# Design: text

This document covers `ferrocup_text`, the crate that holds positions in a file's text and what is
worked out from them: offsets and ranges, source text, the index of lines, the column units, and
text edits. [Milestone 1 of the roadmap](../roadmap.md#1-groundwork) builds it. Where it disagrees
with [the product document](../product.md) or [the architecture document](../architecture.md), they
are right and this one changes.

## What it is for

Every part of Ferrocup points into a file the same way, and `ferrocup_text` is where that way is
written once. It answers four questions:

- **Where?** A position is a byte offset, and a stretch of text is a range of two offsets.
- **Is this text one Ferrocup reads?** Bytes become source text only after three checks: the size,
  the byte-order mark and UTF-8.
- **Which line and column is that?** The answer is given in the unit the asker needs, and a line and
  column is turned back into an offset.
- **What does the text become?** A list of edits is applied to a text and gives the new text.

It is the lowest crate, and depends on no other crate of Ferrocup's. It knows nothing of Java, of
paths or of files: it is handed bytes or a string. So it never looks for a Unicode escape, and never
touches the file system.

## Already decided

| Decision                                                                                                                                                                                                                                        | Recorded in                                                                        |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| A position is a `u32` byte offset into UTF-8 text. Other units are worked out at the edges                                                                                                                                                      | [The architecture document](../architecture.md#rules-that-hold-everywhere)         |
| A file that isn't UTF-8, starts with a byte-order mark, or has more bytes than a `u32` can count is refused                                                                                                                                     | [The product document](../product.md#files), and the architecture document         |
| A line feed, a carriage return, and a carriage return followed by a line feed each end a line, and one file may hold more than one of them                                                                                                      | The product document, and the architecture document                                |
| A line number counts the line endings in the file's bytes. A line terminator written as a Unicode escape does not start a new line for a line number, though it ends a line for the lexer                                                       | The product document, and the architecture document                                |
| A column has no single unit, and `ferrocup_text` gives each unit                                                                                                                                                                                | The architecture document                                                          |
| The marker under a line of source is placed by display cells of the line as it is printed: each tab has become four spaces, and each character that a terminal would obey or not show something visible                                         | The architecture document                                                          |
| The width of a character comes from the `unicode-width` crate, with its default features off, and the widths of a line's characters are added up                                                                                                | The architecture document                                                          |
| A line and column that a terminal or editor can open counts UTF-16 code units from 1, with a tab as one                                                                                                                                         | The architecture document                                                          |
| An editor is answered in the unit its protocol asks for                                                                                                                                                                                         | The architecture document                                                          |
| Every change to a file is an edit to its text                                                                                                                                                                                                   | The architecture document                                                          |
| The formatter writes the line ending the configuration names, and never works out which one a file uses                                                                                                                                         | [The product document](../product.md#the-formatter)                                |
| Library crates never panic, print or exit, and there is no `unsafe` code                                                                                                                                                                        | The architecture document                                                          |
| Property tests use `proptest`                                                                                                                                                                                                                   | [The roadmap](../roadmap.md#1-groundwork)                                          |
| No library that searches bytes quickly is a dependency for building the index of lines. One is weighed only if the benchmarks of milestone 2 show that building the index costs enough to be worth one, and is then the maintainer's to approve | Decided by the maintainer; recorded here                                           |
| The language server is answered in two units: bytes, which the editor protocol calls `utf-8`, and UTF-16 code units. A unit of whole characters, the protocol's `utf-32`, is not offered                                                        | Decided by the maintainer; recorded in the design document for the language server |

## Decisions

### An offset and a range are small types that are checked when they are made

```rust
pub struct Offset(u32);
pub struct TextRange { start: Offset, end: Offset }
```

An `Offset` is a count of bytes from the start of a text. A `TextRange` runs from `start` up to, but
not including, `end`, and `start` is never after `end`: making a range from two offsets in the wrong
order gives `None`. An empty range is a place, which is where an insertion goes. An offset made from
a `usize` gives `None` when the number does not fit in a `u32`, and adding to an offset is checked
in the same way.

**Why:** a named type stops a byte offset from being passed where a column or a UTF-16 offset is
meant, which is the mistake this crate exists to prevent. Checking at the one place a value is made
means no later code has to ask whether a range is the right way round. A plain `u32` and a plain
`Range<u32>` were considered. They lose because nothing would tell an offset from any other number,
and because `Range` does not keep its start before its end.

### Source text is made in one place, which applies the three checks

`SourceText` is a text that Ferrocup may read, with the index of its lines. Nothing else in Ferrocup
turns a file's bytes into text. Making one from bytes checks, in this order:

1. **The size.** More than `u32::MAX` bytes is refused, with the size. It is checked first because
   it costs nothing and nothing after it can name a place in a larger file.
2. **The byte-order mark.** Bytes that start with `EF BB BF` are refused.
3. **UTF-8.** Bytes that are not valid UTF-8 are refused, with the offset of the first byte that is
   not, and the line of that byte and its column in bytes, both counted in the valid text before it.

Each refusal is a variant of one typed error. This crate does not word the message a person sees,
and does not know the file's path. Neither does the crate that read the file: it passes the error
on. The engine turns the refusal of a Java file's text into a diagnostic, as its design document
says, so the words are the same whether the bytes came from a file, from standard input or from an
editor. The refusal of a `ferrocup.toml` is worded by `ferrocup_config`, as its design document
says.

The bytes are taken by value, so that valid UTF-8 becomes the text without a copy.

**Why:** the three checks are the product document's promise about files, and a promise kept in one
place cannot be kept in two different ways. A byte-order mark that is not at the start is an
ordinary character, U+FEFF, and is not refused.

### Text that is already a string gets the same checks

An editor hands over a document's text as a string, not as a file's bytes. Making a `SourceText`
from a string applies the checks that can still fail: the size, and a U+FEFF as the first character,
which is what a byte-order mark is once the bytes are decoded.

**Why:** property 6 of [the architecture document](../architecture.md#how-correctness-is-shown) asks
for the same result from the command line and from an editor. If the two ways in differed, a file
refused on the command line could be formatted in the editor. Whether an editor passes a byte-order
mark on at all is not this crate's to know. VS Code does not: it removes the mark from the text it
hands over and writes it back on a save, as the design document for the VS Code extension records.
The maintainer decided that the server formats the text it is handed and does not check what the
editor did to the file first, as the design document for the language server records.

### The index of lines holds where each line starts

The index is a list of offsets, one for the start of each line, and the first is always 0. It is
built once, when the source text is made, by one pass over the bytes:

- a line feed ends a line;
- a carriage return ends a line, unless a line feed follows it, in which case the pair ends one
  line;
- nothing else ends a line. A form feed, a vertical tab, U+0085, U+2028 and U+2029 do not, and
  neither does a line terminator written as a Unicode escape, which this crate cannot see.

So a text always has at least one line, and a text that ends with a line ending has an empty last
line. Each line ending is taken on its own, so a file may mix all three. The line of an offset is
found by a binary search of the list.

The index is a type of its own, `LineIndex`, and it can be made from any string of at most
`u32::MAX` bytes, not only from source text. `SourceText` holds one, made by the same code.

These are the line terminators of section 3.4 of the Java Language Specification, counted in the
bytes of the file and not after Unicode escapes are translated (section 3.3). javac numbers lines
the same way, in its messages and in the line numbers of a class file: see "What was consulted". The
Language Server Protocol counts the same three as the end of a line.

**Why:** every diagnostic and every request from an editor asks for a line, so finding one must be
cheap, and a list of line starts is the least that makes it a binary search. The index holds nothing
about columns: see the decision on columns below.

### No function says which line ending a file uses

`SourceText` has no "the line ending of this file". The index and the text together give where each
line ends and how long its ending is, and no more.

**Why:** the product document says the formatter never works out which line ending a file uses, and
a file may hold several. A function that named one would have to guess, and something would come to
depend on the guess.

### Lines and columns count from 0 inside Ferrocup, and from 1 only as they are written out

```rust
pub struct LineColumn { pub line: u32, pub column: u32 }
```

Both numbers count from 0. A line or a column that a person sees counts from 1, and the 1 is added
at the moment the number is written, as a `u64`.

**Why:** an editor's protocol counts from 0 and a person counts from 1, so one of them has to
convert, and a stored number that might be either is a mistake waiting to happen. The `u64` matters
at the edge of the size limit: a text of `u32::MAX` line feeds has one more line than a `u32` can
count, so the number of its last line fits a `u32` only when it counts from 0. For the same reason
the index gives the number of the last line, not a count of lines.

### A column is counted in a unit the caller names

```rust
pub enum ColumnUnit { Utf8, Utf16 }

impl SourceText {
    pub fn line_column(&self, at: Offset, unit: ColumnUnit) -> Result<LineColumn, PositionError>;
    pub fn offset(&self, at: LineColumn, unit: ColumnUnit) -> Result<Offset, PositionError>;
    pub fn line_range(&self, line: u32) -> Result<TextRange, PositionError>;
}
```

`Utf8` counts bytes and `Utf16` counts UTF-16 code units, each from the start of the line. A tab
counts as the one character it is. `line_range` gives the text of a line without its line ending.

The line and column that a terminal or an editor can open is `line_column` with `Utf16`, with 1
added to each number as it is written.

A column is counted when it is asked for, by walking the one line from its start. The index keeps no
table of columns.

`LineIndex` has the same three functions, each with the string it was made from as one more
argument. The functions of `SourceText` call them, so there is one piece of code and the two cannot
count differently.

**Why over any string:** a caller may hold text that `SourceText` refuses and still need its lines.
The language server holds a document that starts with a byte-order mark, because that is the
editor's text, and must apply the editor's next change to it at a line and a column. The refusal
says that Ferrocup does not read the text as Java or as configuration. It does not make the text's
lines uncountable.

**Why:** a unit that must be named cannot be assumed. Walking the line is enough because lines are
short and a column is asked for far less often than a line. A table of every character outside ASCII
would make each answer faster on a very long line, at the cost of memory for every file. It is not
built until a measurement asks for it.

A unit is added to `ColumnUnit` by the design document that needs it.

### The length of a line for the formatter is a count of code points

The formatter needs one more measure, the width of text it is about to write. The design document
for the formatter's style records the unit the maintainer decided: Unicode code points. This crate
offers that count as one function over a string. A tab counts as one, and so does a wide character
or a combining mark.

It is not a `ColumnUnit`. The formatter never asks for a line and a column in it, so no position is
converted to or from it.

**Why here:** the architecture document puts each unit in this crate, and a count that the formatter
and its checks share should have one definition. If the unit ever changes, this function counts the
new one, and nothing else here changes.

### What is not a place is a typed error, never a nearby place

Asking for a line and column, or for an offset, gives a typed error when:

- the offset is past the end of the text;
- the offset is inside a character that takes more than one byte;
- the offset is between the carriage return and the line feed of one line ending;
- the line is past the last line;
- the column is past the end of its line, or, in UTF-16, between the two halves of a surrogate pair.

The error for a column past the end of its line carries the offset of the end of that line, so a
caller whose protocol says such a column means the end of the line can use it without asking again.

A column in bytes that is inside a character is refused too, as one between two halves of a
surrogate pair is, and both errors carry the offset where that character starts.

**Why:** an offset that is not a place is a bug in whoever made it, and an answer that is only
nearly right would hide the bug in a wrong line number. The one case where an outside party may send
such a value is an editor, and the choice of what to do then belongs to the design document for the
language server, which has what it needs in the error.

The middle of a carriage return and line feed is refused because no line and column names it: the
end of the line is before the pair, and the start of the next line is after it. An edit may still
start or end there, as the decision on edits says. So an edit that must be sent as lines and columns
must not split the pair, which is for the design documents of the formatter and the language server
to arrange.

### The printed form of a line is made here, and the cell column is counted from it

The third column unit, display cells, counts a line as it is printed and not as it is stored. The
design document for diagnostics decides what the printed form is: which characters are replaced, and
by what. This crate holds the one function that makes it. For each character of a line, in order,
the function gives:

- how many bytes the character takes in the source;
- the text that is printed in its place;
- how many display cells that text takes.

The cells are counted by three rules, in this order:

1. A tab is printed as four spaces, and takes four cells.
2. A character that the printed form replaces takes one cell for each character of its replacement,
   which is ASCII.
3. Any other character is printed as it is, and takes the width that `unicode-width` gives that one
   character.

The cell column of an offset is the sum of the cells of the characters before it on its line. The
width of a stretch of a line is the sum of the cells of its characters, so a character that takes no
cell, such as a combining mark, adds nothing, and a wide character adds two.

The same function makes the printed form of text that is not a line of source, such as a path or a
message. It is told so, and then replaces a tab as it replaces any other control character.

**Why here:** the marker is only under the right characters if the same code prints the line and
counts its cells. If one crate replaced characters and another counted them, a change to one would
move every marker. The architecture document also puts each column unit in this crate.

**Why per character:** the architecture document says the widths are added up. A terminal may draw a
sequence of characters, such as an emoji made of several joined by U+200D, in fewer cells than the
sum. The marker is then too far right by the difference. That is accepted: what a terminal does with
such a sequence differs from one terminal to the next, and no table would be right for all of them.

`unicode-width` gives no width for a control character. Every control character is either a tab or
is replaced, so rule 3 never meets one. With version 0.2.3 and the default features off, the crate
gives a width for every other character: see "What was consulted". A test over every `char` keeps
that true for the version Ferrocup pins. If a later version gives no width for some other character,
that test fails, and the answer is decided then; the function does not guess.

### An edit replaces one range, and a list of edits is applied at once

```rust
pub struct TextEdit { range: TextRange, replacement: String }

pub fn apply_edits(text: &str, edits: &[TextEdit]) -> Result<String, EditError>;
```

An edit with an empty range inserts, and one with an empty replacement deletes. Every edit in a list
names a range of the text as it is before any of them is applied. The list may be in any order, and
the result does not depend on the order.

The list is refused, with a typed error that names the edits, when:

- two edits change the same bytes;
- one edit inserts inside the range that another replaces;
- two edits insert at the same place, because their order would decide the result;
- an edit's range ends past the end of the text;
- an edit's range starts or ends inside a character.

Two edits that only meet, one ending where the other starts, do not overlap. Where an insertion
meets a replacement, the inserted text goes after a replacement that ends there and before one that
starts there.

An edit may start or end between the carriage return and the line feed of a line ending. The text
stays valid UTF-8, and an edit that removes only the carriage return is how a line ending is
changed.

The list is sorted once, and the result is built in one pass into a new string. The text between two
edits is copied from the text that was read, which is never changed, so no offset is worked out a
second time and the work is linear in the size of the text and of the edits.

The result is a string. It becomes source text through the same checks as any other, so a result
that has grown past the size limit is refused there.

**Why:** the formatter, a rule's fix and the language server each describe a change as ranges of the
text they read. Applying the list at once, against that one text, means no edit has to know where an
earlier one moved things. That works only when no two edits claim the same text, so an overlap is an
error and never a guess. Applying edits one at a time, each to the result of the one before, was
considered. It loses because every position after the first edit would be an offset into a text that
no tree was parsed from, which the architecture document rules out. Changing the text in place, from
the last edit to the first, was also considered. It needs no offset worked out twice either, and
loses because each edit moves all the text after it.

Choosing which fixes of a round may be applied together is not decided here. The architecture
document gives that rule, and it belongs to the crates that build the list.

### Dependencies

`unicode-width`, with its default features off, for the width of a character. `proptest`, for tests
only. Both are already approved. The crate uses nothing else: the pass that finds line endings is a
plain loop over the bytes.

## How it is checked

This crate carries part of two of the architecture document's properties. For property 2, no input
makes it panic: every function that can fail returns a typed error. For property 6, nothing in it
depends on the platform, the clock or the number of threads.

Every check below is a default test. None needs a network, a JVM or a fetched file.

- **Unit tests** beside the code, for each decision above: each line ending and each mix of them, a
  text with no line ending, an empty text, a text that ends with a line ending, each refusal when
  bytes are read, each kind of place that is refused, and each way a list of edits is refused. One
  test holds a line terminator written as a Unicode escape and shows that it starts no new line.
  That file is built with the backslash made in code, so the escape cannot arrive decoded.
- **Property tests,** on generated text that mixes the three line endings with characters of one to
  four bytes, among them characters outside the Basic Multilingual Plane and the characters the
  printed form replaces:
  - every place in a text gives a line and column that gives the same offset back, in each unit;
  - the index agrees with a second, plain count written in the test, so a mistake shared by both
    directions still shows;
  - every offset that is not a place is refused, and none panics;
  - a list of edits gives the same result in any order, and applying it and then the edits that undo
    it gives the first text back;
  - any list of edits, overlapping or not, gives a result or a typed error;
  - the cells of a line are the sum of the cells of its characters, and the printed form holds no
    character that should have been replaced.
- **A test over every `char`** that the width rule gives each one a number.

A property test does not save a failing case to a file. A case that finds a bug is written again by
hand as a unit test.

The size limit cannot be tested with a real text of four gibibytes. The check is a comparison of a
length with a constant, and is tested through a function that takes the length.

## What was consulted

- [The product document](../product.md), [the architecture document](../architecture.md) and
  [the roadmap](../roadmap.md).
- The Java Language Specification, sections 3.3 (Unicode escapes) and 3.4 (line terminators).
- The Language Server Protocol specification, version 3.17, on text documents and positions: the
  three line endings it counts, and a position as a line and a count of code units, both from 0.
- javac, run on files written for this question, from two JDKs: `javac 1.8.0_502`, from Corretto,
  and `javac 27.0.1.0.2`, from Temurin. One file had a line comment that held a line feed written as
  a Unicode escape, with code after it on the same line of the file. javac read that code as code,
  and reported it on the line of the file it was on. A second file mixed a carriage return and line
  feed, a line feed and a lone carriage return: javac counted each as one line. A third compiled,
  and the line numbers in its class file, as `javap` printed them, counted the same way. Both JDKs
  agreed.
- `unicode-width` 0.2.2 and 0.2.3, run with their default features off over every `char`: both gave
  no width for exactly the 65 control characters, and a width of 0, 1, 2 or 3 for every other. The
  crate was run and not read.

## Open questions

| Question                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | Decided in          | Recommendation                                                                                                                                                                                                |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Is a column on a very long line found without walking the line from its start each time? "A column is counted in a unit the caller names" leaves a table for that until a measurement asks for it, and one now does. In a development build, the text form of 1,000 diagnostics on one line of 5 MB took 12 seconds, and under a millisecond when the same text was in short lines. Syntax errors are limited to 100 for a file, and a linter's findings are not limited | Milestone 7, Linter | Measure again with the linter's findings. If it is still slow, first have the text form walk a line once for all the diagnostics on it, which costs no memory, and build the table only if that is not enough |
