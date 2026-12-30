# Design: diagnostics

This document covers `ferrocup_diagnostics`, the crate that holds the one form for every error and
finding, and turns it into the text a person reads.
[Milestone 1 of the roadmap](../roadmap.md#1-groundwork) builds it. Where it disagrees with
[the product document](../product.md) or [the architecture document](../architecture.md), they are
right and this one changes.

## What it is for

Many parts of Ferrocup find problems: the reader of files, the parser, the reader of
`ferrocup.toml`, the command line, and later the rules. If each wrote its own message in its own
shape, the command line and an editor would show the same problem differently, and a script could
rely on none of them.

So there is one form, a diagnostic, and two halves to this crate:

- **The data.** Whoever finds a problem builds a diagnostic from what it knows: how serious it is,
  what is wrong, and where in the text.
- **The text form.** What the command line prints for a diagnostic: one line that a script or an
  editor can read, an excerpt of the source with a marker under the part meant, and notes.

The crate returns text and never prints it. It reads no file, no folder and no clock.

## Already decided

| Decision                                                                                                                                                                                                                                                                                                                                                 | Recorded in                                                                        |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------- |
| There is one form for every error and finding, and this crate holds it and how it is shown. It may depend only on the crates above it, `ferrocup_text` and `ferrocup_java_version`                                                                                                                                                                       | [The architecture document](../architecture.md#the-crates)                         |
| Positions are byte offsets, and other units are worked out at the edges                                                                                                                                                                                                                                                                                  | [The architecture document](../architecture.md#rules-that-hold-everywhere)         |
| The marker under a line of source is placed by display cells of the line as it is printed. Each tab becomes four spaces, and each character that a terminal would obey or not show becomes something visible: a control or bidirectional character, the line and paragraph separators U+2028 and U+2029, and the zero-width characters U+200B and U+FEFF | The architecture document                                                          |
| A character's width comes from `unicode-width`, with its default features off, and the widths are added up                                                                                                                                                                                                                                               | The architecture document                                                          |
| A line and column that a terminal or editor can open counts UTF-16 code units from 1, with a tab as one                                                                                                                                                                                                                                                  | The architecture document                                                          |
| A line number counts the line endings in the file's bytes                                                                                                                                                                                                                                                                                                | [The product document](../product.md#files)                                        |
| What is reported for one file stays together, and the order files are reported in is not fixed                                                                                                                                                                                                                                                           | The architecture document                                                          |
| There is a limit on how many syntax errors are shown for one file. Past it, a note says how many more there are. The problems of one `ferrocup.toml` have the same limit. A finding of the linter has none. The limit is 100. For syntax errors `ferrocup_engine` makes the cut, and `to_text` writes the note from the number it is given               | Decided by the maintainer; recorded here                                           |
| A result is the same from the command line and an editor, on every platform, at any number of threads                                                                                                                                                                                                                                                    | The architecture document, property 6                                              |
| Library crates never panic, print or exit. They return typed errors                                                                                                                                                                                                                                                                                      | The architecture document                                                          |
| Snapshot tests use `expect-test`                                                                                                                                                                                                                                                                                                                         | [The roadmap](../roadmap.md#1-groundwork)                                          |
| The language server sends a diagnostic with its severity, its range in the unit agreed with the editor, its message, its code, and `ferrocup` as the source. In milestone 5 it sends only the problems of `ferrocup.toml`                                                                                                                                | Decided by the maintainer; recorded in the design document for the language server |
| Text that is written to a terminal is colored where color helps a person, such as to mark an error. The color is added by the layer that writes, and not in this crate's plain text                                                                                                                                                                      | Decided by the maintainer; recorded in the design document for the command line    |
| A finding's header is `path:line:column: severity[rule-name]: message`. The rule's name comes after the severity, in brackets, and before the message. The path, the line and the column stay first                                                                                                                                                      | Decided by the maintainer; recorded here                                           |
| A diagnostic has one marked range. A second, such as the place a name was first declared, is added only when a rule needs one                                                                                                                                                                                                                            | Decided by the maintainer; recorded here                                           |
| A finding adds nothing to the text form beyond the rule's name. Its level is the word for the severity, and a fix is picked in an editor or applied by the option of `ferr lint`                                                                                                                                                                         | Decided by the maintainer; recorded here                                           |
| An excerpt of a line of source is printed without the spaces and tabs at the line's end. The marker is still placed by cells, so a marker under them shows where they are                                                                                                                                                                                | Decided by the maintainer; recorded here                                           |
| The table of replaced characters is the whole list. No second Unicode data file is committed to find every character that shows nothing                                                                                                                                                                                                                  | Decided by the maintainer; recorded here                                           |

## Decisions

### A diagnostic is data about one text

```rust
pub struct Diagnostic {
    /* private */
}

impl Diagnostic {
    pub fn error(message: impl Into<String>) -> Diagnostic;
    pub fn warning(message: impl Into<String>) -> Diagnostic;
    pub fn at(self, range: TextRange) -> Diagnostic;
    /// Shown after every other one of its subject.
    pub fn shown_last(self) -> Diagnostic;
    pub fn with_help(self, text: impl Into<String>) -> Diagnostic;
    pub fn with_note(self, text: impl Into<String>) -> Diagnostic;
    /// The code of a problem that is no finding.
    pub fn with_code(self, code: &'static str) -> Diagnostic;
    /// Makes this a finding of the linter, whose code is the rule's name.
    pub fn as_finding(self, rule: &'static str) -> Diagnostic;
}
```

A diagnostic holds a severity, a message, an optional range, a list of notes and an optional code.
The code is a short fixed name for the kind of problem, which an editor is sent with the diagnostic.
For a finding it is the rule's name. A diagnostic also records whether it is a finding of the
linter, because the text form shows the code of a finding and of nothing else. And it records
whether it is to be shown last, which is for one that says how many more there are. The range is a
`TextRange` of `ferrocup_text`: byte offsets into the text the problem was found in. A diagnostic
with no range is about its subject as a whole. Its fields are private, and it is read through
getters, so the form can grow.

A diagnostic holds no line number, no column and no copy of the source. Those are worked out from
the range and the text when the diagnostic is shown.

**Why:** the architecture document keeps positions as byte offsets until the edge, and the edges
differ. The command line needs a line, a UTF-16 column and a cell column. An editor needs a start
and an end in its own unit, which a stored line, column and width could not give for a range that
spans lines. A range answers both. Holding no copy of the source also keeps a diagnostic small: a
file with thousands of problems on one long line would otherwise hold that line thousands of times.

### What a diagnostic is about is given when it is shown

A diagnostic does not hold a path. The caller that shows a group of diagnostics says what they are
about:

```rust
pub enum Subject<'a> {
    /// No file: a mistake in the arguments, or a failure of Ferrocup's own.
    Nothing,
    /// A file whose text is not at hand, such as one that could not be read as text.
    File { path: &'a str },
    /// A file and its text.
    Text { path: &'a str, text: &'a SourceText },
}

/// `left_out` is how many more syntax errors the file has than `diagnostics` holds.
pub fn to_text(
    subject: Subject<'_>,
    diagnostics: &[Diagnostic],
    left_out: u32,
) -> Result<Shown, ShowError>;

/// The plain text, and where its colored parts are.
pub struct Shown {
    pub text: String,
    pub parts: Vec<(Range<usize>, Part)>
}
pub enum Part { Severity(Severity), Marks(Severity) }
```

The path is text that the caller has already made ready to show. This crate does not decide what a
path looks like. It shows the path it is given, after the replacements described below.

**Why:** the crates that find most problems take text and return values. The parser and the reader
of `ferrocup.toml` never learn the path of what they read, so they could not fill a path in. The
architecture document also keeps what is reported for one file together, so the diagnostics of a
file always reach the edge as one group, with the one path and the one text they share.

### Two severities

A diagnostic is an `Error` or a `Warning`. An error sorts before a warning.

**Why:** the header's word for the severity is read by scripts and by the problem matchers of
editors, so the words are fixed now: `error` and `warning`. The levels a rule's finding can have,
and how they map to these two words, are decided with the linter.

### Notes are help or note

A note is a line after the diagnostic. A `help` note says what the person can do. A `note` says more
about what is wrong. Notes are shown in the order they were added.

### The order within one file

`sort` puts the diagnostics of one subject into the one order they are shown in, and `to_text` shows
them in that order whatever order it is given:

1. one that is marked to be shown last, after all others;
2. a diagnostic with no range, before any with one;
3. by where the range starts;
4. by where the range ends, the shorter first;
5. by severity, errors first;
6. by the code, one with none first, and of two with the same code the finding last;
7. by the message;
8. by the notes.

Two diagnostics that sort as equal are equal. Both are still shown: removing a repeat is for whoever
made them.

A finding comes after another diagnostic with the same code because without that the two would sort
as equal and not be equal.

**Why:** the text for one file must be the same bytes on every run, and the order problems are found
in can differ. An order that depends only on what each diagnostic says cannot. The crate sorts so
that no caller can forget to. No order across files is defined, because the product document does
not fix one.

### The text form

Every diagnostic starts with a header of one line. The header has one of four shapes:

```text
path:line:column: severity: message
path: severity: message
severity: message
path:line:column: severity[rule-name]: message
```

- The first is for a diagnostic with a range. The line and column are those of the start of the
  range. Both count from 1, and the column counts UTF-16 code units, with a tab as one.
- The second is for a diagnostic with no range whose subject is a file.
- The third is for a subject that is no file.
- The fourth is for a finding of the linter: the first shape, with the rule's name in brackets after
  the severity. No other code is shown in the text form.

A finding with no range has the second or the third shape, with the rule's name in brackets after
the severity as in the fourth.

A diagnostic with a range then shows the line of source its range starts on, and a marker:

```text
src/Main.java:3:14: error: expected `;`
  |
3 |     int x = 1
  |              ^
```

- **The gutter** is as wide as the line number.
- **The line** is printed in its printed form, which the decisions after this one describe.
- **The marker** is a row of `^`, one for each display cell of the marked text, and at least one. It
  starts under the first cell of the marked text.
- **An empty range** gets one `^` at its place. At the end of a line, that is one cell past the last
  character, as above.
- **A range that goes on past its first line** is marked to the end of that line. Later lines are
  not shown.
- **An empty line** is printed as its number and the bar, with no space after the bar.

Notes follow, each on a line that starts under the gutter:

```text
src/Greeting.java:7:13: warning: an example message
  |
7 |     String s = "日本";
  |                ^^^^^^
  = help: an example of a help note
```

That line of the file starts with a tab. The tab counts as one in the header's column, and is
printed as four spaces. The marker is six cells wide: one for each quotation mark, and two for each
of the two characters between them.

- A note without an excerpt is indented as if the line number had one digit.
- A line feed in a note starts a new line of the note, indented under the note's text. A carriage
  return does the same, and so does the pair. Empty lines are left out. So is a line of nothing but
  spaces, because it would be printed as an empty one.
- Two diagnostics are separated by one empty line, and none holds an empty line.
- Every line ends with a line feed, on every platform. No line of the text form ends with a space or
  a tab: not a header, a gutter, a marker or a note, and not an excerpt. A line of source is printed
  without the spaces and tabs at its end, as the maintainer decided. The marker is still placed by
  cells, so a marker under them still shows where they are.

The messages in these examples are made up. A message is worded by the crate that reports it.

**Why:** a header of one line in this shape is what the problem matchers of editors and plain
scripts already read, and a terminal that opens `path:line:column` can open it. A form that puts the
message first and the place on a second line was considered. It reads well, and loses because a tool
that reads one line at a time would get the message without the place.

### A character that can't be shown as it is becomes its code point in angle brackets

In anything this crate prints, a character from the list in the next decision is replaced by `<U+`,
its code point in upper-case hexadecimal with at least four digits, and `>`. A right-to-left
override, U+202E, in a string literal is printed like this:

```text
src/Login.java:104:24: error: an example message
    |
104 |     String role = "user<U+202E>";
    |                        ^^^^^^^^
```

The replacement is ASCII, so it takes one cell for each of its characters, eight for a code point of
four digits, in every terminal and every font. The marker under a replaced character is as wide as
the replacement. The header's column still counts the character as the one or two UTF-16 code units
it is in the file.

A tab in a line of source is the one exception, and is not on the list: it becomes four spaces, as
the architecture document says.

**Why:** the reader has to learn two things: that a character is there, and which one. A character
that hides, moves the cursor or reorders the line is usually the cause of the problem being
reported, so its code point is what the reader needs.

The other choices lose for these reasons:

- **One stand-in character for all of them,** such as U+FFFD. It takes one cell, which is simple,
  but it hides which character was there. It may also be in the file as itself, and it depends on
  the font.
- **A picture of the control character,** from Unicode's block of control pictures. There is a
  picture for the oldest control characters and none for the rest, among them every bidirectional
  one. It also depends on the font.
- **A backslash escape,** as Java or another language writes one. Inside a line of Java source it
  would read as source. A Unicode escape and the character it stands for are different text in the
  file, and which of the two the file holds is the thing the reader must be able to tell.
- **Caret notation,** such as `^[`. It covers only the oldest control characters, and `^` is the
  marker.

A file can hold the text `<U+202E>` as itself, and the printed line would look the same. That is
accepted. The header's column and the marker's width tell the two apart, and no replacement made of
printable characters can avoid it.

### Which characters are replaced

| Characters                                                                                | Why                                                                                                        |
| ----------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------- |
| U+0000 to U+0008, U+000A to U+001F, and U+007F to U+009F: every control character but tab | A terminal obeys them: they move the cursor, clear the screen, change colors or ring the bell              |
| U+2028 and U+2029, the line and paragraph separators                                      | A terminal or an editor may start a new line at them, which Ferrocup does not, so the marker would be lost |
| U+061C, U+200E, U+200F, U+202A to U+202E, and U+2066 to U+2069                            | They are Unicode's directional formatting characters, and can make code read as something it is not        |
| U+200B, the zero-width space, and U+FEFF, the zero-width no-break space                   | They take no cell and show nothing, so a reader cannot see that they are there                             |

The first row is Unicode's general category of control characters. The third is the list in section
2 of Unicode Standard Annex 9, the bidirectional algorithm.

The second row and the last row go beyond a control or bidirectional character. The maintainer
decided that both are replaced, and the architecture document names them. The line and paragraph
separators are not control characters in Unicode's categories, and they are not directional
formatting characters. The last row is there because an unseen character between two tokens is a
common cause of an error that makes no sense until the character is shown.

Other characters that show nothing are left as they are. The zero-width joiner and non-joiner,
U+200D and U+200C, are needed to show several scripts and many emoji correctly. The rest are rare. A
full list needs Unicode's property Default_Ignorable_Code_Point, which is in
`DerivedCoreProperties.txt`, and milestone 2 commits `UnicodeData.txt` alone. The maintainer decided
that no second data file is committed for it, so the table above is the whole list. The general
category of format characters would not do in the property's place, because it holds signs that are
drawn.

A line feed and a carriage return never occur inside a line of source, because they end it. They are
on the list for text that is not a line of source.

### Text that is not a line of source is replaced in the same way

A path, a message and a note can each hold any character: a file name may hold a line feed, and a
message may quote a token of the file. The same replacement applies to them, with two differences
from a line of source:

- a tab is replaced like any other control character, as `<U+0009>`, because four spaces in a path
  would read as four spaces;
- in a header, a line feed and a carriage return are replaced, so that a header is always one line.
  In a note they start a new line, as described above.

**Why:** a path or a message that could move the cursor or reorder the line could make a diagnostic
read as a different one. One rule for everything printed is easier to hold than one per field.

The code that makes the printed form is in `ferrocup_text`, because that crate counts the cells and
the two must not drift apart. This document decides what the form is.

### A long line is cut around the marker

An excerpt shows at most 120 display cells of a line. A longer line is cut, and `…` stands for what
is left out at each end that is cut. The `…` counts as one of the 120 cells.

- The part shown holds the start of the marked text.
- Up to 80 cells of marked text are kept. What is left of the 120 is shared between the text before
  and the text after. A side that needs less than its share gives the rest to the other.
- A cut never falls inside a character or inside a replacement such as `<U+202E>`.
- The marker stops where the line is cut.
- At most 480 characters are shown of each of the three parts: the text before, the marked text, and
  the text after. A part with more is cut as one with too many cells is, however few it has.
- The header's column is still the one in the file.

At the edges:

- The spaces and tabs at the end of a line are not printed, so they do not make it too long, except
  up to the end of the marked text.
- When the two shares can't be equal, the text after gets the one cell more. When the marked text
  itself is cut, only the `…` comes after it.
- A marker one past the end of a line is not counted, so it may be in the 121st cell.
- After a `…` at the start, a character that takes no cell, such as a combining mark, is left out
  with the character it is on.

**Why:** a generated or minified file can hold a line of many thousands of characters. Printing the
whole line under every problem on it buries the marker and can write gigabytes. Three full stops
were considered for the cut, and lose because they are a token of Java, and at the end of a cut line
would read as source.

**Why characters are limited too:** a combining mark takes no cell, so by cells alone a line of a
million of them is printed whole. 480 is four characters for each of the 120 cells, which is more
than the marks of any written language need.

### A note says how many syntax errors are not shown

The maintainer decided what the limit covers and where it is applied.

- **Syntax errors have a limit:** the errors of the lexer and the parser for one file. The later
  ones are often consequences of the first, and a file with one is left as it is anyway.
- **The problems of a `ferrocup.toml` have the same limit.** `ferrocup_config` makes that cut, and
  adds a diagnostic that is marked to be shown last, such as
  `ferrocup.toml: error: 150 more problems are not shown`. So an editor gets it too. Without the
  limit a file could be written that takes seconds to report.
- **A finding of the linter has none.** Each finding is real by itself, and the exit code, the JSON
  form and a fix rest on the whole list.
- **`ferrocup_engine` makes the cut,** where a file with errors becomes a reported file. The parser
  returns every error as a small typed value, ordered by where each starts. The engine words the
  first of them as diagnostics, up to the limit, and its result holds how many it left out. The
  design document for the engine describes it.
- **`to_text` writes the note.** It is given the number left out. When that is not 0, the last line
  of the text is a header with no range, in the second shape above, such as
  `src/Main.java: error: 50 more syntax errors are not shown`. When it is 1, the words are
  `1 more syntax error is not shown`. It comes after every diagnostic, whatever "The order within
  one file" says of a diagnostic with no range. An empty line separates it from the diagnostic
  before it, as it separates two diagnostics.
- **The JSON form has the number as a field,** when that form is designed.

**Why the engine and not `to_text`:** the text form is one output of several. A cut made here would
leave the JSON form whole, and every message would be worded before any was dropped.

**Why not the parser:** its tests, its fuzz target and the comparison with javac want every error,
and an error costs little until it is worded.

The limit is 100, and the note has the words shown above, as the maintainer decided. javac 27.0.1.1
shows 100 errors of a file too, and then a line that says how many there were in all.

### The plain text is the same bytes everywhere, and color is added where it is written

The text form does not look at the terminal, the platform or the environment. It writes no escape
sequence for color.

**Why:** property 6 asks for the same result everywhere, and a text form that is the same bytes can
be held in a snapshot test that runs on every platform.

The maintainer decided that text written to a terminal is colored where that helps, such as to mark
an error. The layer that writes to the terminal adds the color. So that it can, `to_text` gives a
`Shown`: the plain text, and the places in it of the two kinds of part that are colored, the word
for the severity and the marks under an excerpt. With color off, what is written is the plain text
above, byte for byte. The design document for the command line says when color is on.

### What cannot be shown is a typed error

`to_text` returns an error, and no text, when a diagnostic has a range and:

- the subject holds no text; or
- the range does not name a place in the subject's text, as `ferrocup_text` judges a place.

**Why:** either case means a diagnostic was paired with the wrong text, which is a bug in Ferrocup.
Showing the nearest line would point a person at code that has nothing to do with the problem. The
caller reports the error as a failure of Ferrocup's own.

### How a message is worded

- A message starts in lower case and has no full stop at the end.
- It names the thing that is wrong, and puts text from the file or the command line in backticks.
- What the person can do goes in a `help` note, not in the message.
- It uses Ferrocup's own words on every platform, and never the operating system's text for an
  error, which differs between platforms.

**Why:** many crates write messages, and they are read together. The last rule keeps output the same
on every platform.

### Dependencies

`ferrocup_text`, for ranges, source text, lines, columns and the printed form. `expect-test` and
`proptest`, for tests only. All are already approved.

## How it is checked

This crate carries part of two of the architecture document's properties. For property 2, no
diagnostic, text or path makes it panic. For property 6, its text is the same bytes on every
platform.

Every check below is a default test.

- **Snapshot tests,** with `expect-test`, of the text form: each of the four headers, a warning,
  notes of both kinds with and without an excerpt, a note of several lines, a line number that grows
  from one digit to two, a marker at the start, in the middle and one past the end of a line, an
  empty line, a range that spans lines, a tab before and inside the marked text, a wide character
  and a combining mark under the marker, each row of the table of replaced characters in a line of
  source and in a header, a long line cut at the start, in the middle and at the end, a line with
  too many characters that take no cell, and the note for one and for several syntax errors that are
  not shown. A changed snapshot is read in the diff before it is accepted. The same snapshots run on
  Linux, macOS and Windows.
- **Unit tests** of the order, among them that only equal diagnostics sort as equal.
- **Property tests,** with `proptest`, on generated text, ranges, paths and messages:
  - `to_text` gives the same text whatever order the diagnostics are given in;
  - the text it gives holds no character from the table of replaced characters, apart from the line
    feed that ends each line;
    - every header is one line;
  - no line of the text ends with a space or a tab;
  - an excerpt is never wider than 120 cells, and the cells under the marker are the cells of the
    marked text, cut or not;
  - any range gives text or a typed error;
  - the note on what is not shown is one header after the rest, which it does not change.

## What was consulted

- [The product document](../product.md), [the architecture document](../architecture.md) and
  [the roadmap](../roadmap.md).
- Unicode Standard Annex 9, section 2, for the directional formatting characters.
- `unicode-width` 0.2.2 and 0.2.3, run with their default features off: both gave U+2026, the `…`
  used for a cut, a width of 1, and each of the two characters of the example above a width of 2.
  The crate was run and not read.

## Open questions

| Question                                                                                                                                                                                                                                                                                                                 | Decided in          | Recommendation                                                                                                                               |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| What is the JSON form of a diagnostic, and which unit are its columns in?                                                                                                                                                                                                                                                | Milestone 7, Linter | None yet. It is built from the same data, in the same order                                                                                  |
| How is the time to show many diagnostics on one long line kept from growing with the square of their number? 10,000 on a line of 79 KB took 2.4 seconds to show in a release build, and 40,000 on a line of 349 KB took 27 seconds. A `ferrocup.toml` cannot bring it about, since at most 100 of its problems are shown | Milestone 7, Linter | Find what is worked out again for each diagnostic of a line, and work it out once for the line. Where the time goes has not been looked into |
