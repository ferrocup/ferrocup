# Design: the documentation comment parsers

This document covers `ferrocup_java_doc`, the crate that reads the inside of a documentation
comment: the traditional form, written between `/**` and `*/`, and the Markdown form of JEP 467,
written on lines that start with `///`. It also covers how both parsers are compared with the JDK.
The crate is built in [milestone 2, Java syntax](../roadmap.md#2-java-syntax). Where it disagrees
with [the product document](../product.md) or [the architecture document](../architecture.md), they
are right and this one changes.

## What it is for

To Java's grammar a documentation comment is one token. To a person it has structure: a description,
tags such as `@param`, inline tags such as `{@link}`, HTML, and in the Markdown form headings, lists
and code blocks. A tool that changes a comment must know that structure, or it will join a code
block into a paragraph, break a tag across lines, or miss a type that only a comment names.

`ferrocup_java_doc` turns the text of one comment into a tree that says what each byte of it is.
Nothing reads that tree in milestone 2. The formatter is the first reader, when it reflows
documentation comments, and rules of the linter may follow.

The crate does not decide which comments are documentation, or which declaration a comment belongs
to. The design document for where a comment belongs covers that.

## Already decided

| Decision                                                                                                                                                                                                                                                                                                                                              | Recorded in                                                                            |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- |
| `ferrocup_java_doc` reads the inside of documentation comments. It may depend only on the crates above it in the table of crates                                                                                                                                                                                                                      | The architecture document                                                              |
| Both parsers are Ferrocup's own, the one for Markdown comments included. Neither is a dependency                                                                                                                                                                                                                                                      | The roadmap                                                                            |
| The parser for traditional comments is written from what the JDK gives, and is compared with the JDK by running it                                                                                                                                                                                                                                    | The roadmap                                                                            |
| The parser for Markdown comments starts from CommonMark and takes on the JDK's adjustments to it, which are learned by running the JDK. It is compared with the JDK by running it                                                                                                                                                                     | The roadmap                                                                            |
| Property 1: the tree of a documentation comment gives back the comment's text, byte for byte. It is checked by property tests, by fuzzing and by a run over the corpus                                                                                                                                                                                | The architecture document                                                              |
| Property 2: no input makes Ferrocup crash or hang                                                                                                                                                                                                                                                                                                     | The architecture document                                                              |
| Each parser has a fuzz target, built on `libfuzzer-sys`, run by `cargo-fuzz`, in the workspace for nightly Rust under `tools/`. A target arrives with the parser it covers, runs for 30 seconds while it is changed and 3 minutes before it is done                                                                                                   | The architecture document                                                              |
| A position is a `u32` byte offset into UTF-8 text. Library crates never panic, print or exit. There is no `unsafe` code                                                                                                                                                                                                                               | The architecture document                                                              |
| A line terminator written as a Unicode escape ends a line where the lexer translates escapes, and the escape stays in the file's text                                                                                                                                                                                                                 | The architecture document                                                              |
| The JDK is run and never read. It is pinned, and a comparison with it is a check that is asked for and not a default test                                                                                                                                                                                                                             | The architecture document                                                              |
| The names and signatures of a JDK's classes may be learned from what `javap` prints, classes the JDK does not export included, so that a check can call them when it runs the JDK. Never `javap -c`, or any other output that shows the code of a method                                                                                              | The provenance rules                                                                   |
| The comparison runs each compared version's own JDK, pinned as the comparison with javac pins it, and no JDK is told to act as an older version. A Markdown comment is compared on the JDKs that read one, which are those from 23                                                                                                                    | Decided by the maintainer; recorded here                                               |
| A run of `///` lines is a documentation comment from Java 23. In a file read as an older version it is not one, and this crate is never given it, as the JDK of that version reads it                                                                                                                                                                 | Decided by the maintainer; recorded in the design document for where a comment belongs |
| `/**/` is an empty `/* */` comment and not a documentation comment, so this crate is never given it                                                                                                                                                                                                                                                   | Decided by the maintainer; recorded in the design document for the lexer               |
| The crate holds its tree in storage, a builder and kinds of its own, a small copy of the form of the syntax tree. It does not use the storage or the builder of `ferrocup_java_syntax`                                                                                                                                                                | Decided by the maintainer; recorded here                                               |
| The Markdown parser starts from version 0.31.2 of the CommonMark specification, which the JDK's documentation of documentation comments links to. That was read for JDK 25, and is confirmed for each pinned JDK that reads Markdown comments when the parser is written. If a later JDK names another version, each place it differs is written down | Decided by the maintainer; recorded here                                               |
| The limit on nesting inside one comment is 32. The deepest comment of the corpus and what a level costs were measured, and neither says it must change                                                                                                                                                                                                | Decided by the maintainer; recorded here                                               |
| The parsing of documentation comments has a benchmark of its own, which milestone 2 builds                                                                                                                                                                                                                                                            | The architecture document, and the roadmap                                             |
| The small Java programs that run a JDK for a check live in `tools/`                                                                                                                                                                                                                                                                                   | The architecture document                                                              |
| Snapshot tests use `expect-test`, and property tests use `proptest`                                                                                                                                                                                                                                                                                   | The roadmap                                                                            |
| The milestone is done when both parsers are compared with the JDK on the corpus, and on hand-written comments for a form the corpus lacks, and each difference is written down                                                                                                                                                                        | The roadmap                                                                            |
| A problem in a documentation comment is shown to a person by a rule of the linter, as a finding. The formatter shows none, and leaves a comment it cannot understand as it is written. Until the linter exists, nothing shows a problem                                                                                                               | Decided by the maintainer; recorded here                                               |
| Each parser takes the Java version the file is read at, and reads a comment as the JDK of that version does: which tags it knows, and each other reading that changed between JDKs                                                                                                                                                                    | Decided by the maintainer; recorded here                                               |

## Decisions

### What the crate takes and gives

Two functions, one for each form. Each takes the text of the whole file and says where the comment
is in it, with the range type of `ferrocup_text`.

```rust
pub fn parse_traditional(
    text: &Arc<SourceText>,
    comment: TextRange,
    version: JavaVersion,
) -> Result<DocComment, DocError>;
pub fn parse_markdown(
    text: &Arc<SourceText>,
    lines: &[TextRange],
    version: JavaVersion,
) -> Result<DocComment, DocError>;
```

- **`comment`** is the range of one comment token, from its `/**` to its `*/`.
- **`lines`** are the ranges of the `///` comment tokens of one run, in the order of the file. The
  comment is everything from the start of the first to the end of the last, so the line terminators
  and the white space between two lines are part of it.
- **Every offset in the result is an offset into `text`.** A reader can use one in an edit or a
  message without adding anything.
- **`text`** is the text of the file as the other crates hold it, shared, since the tree keeps it.
  The maintainer decided it.
- **A range the function cannot use is the only error that a caller can cause:** one that is outside
  the text, splits a character, is not from a `/**` to its `*/`, or, for the Markdown form, lines
  that are out of order or have anything but a line terminator and white space between them. It is
  returned as a value and never a panic. `DocError` has one more value, for a tree that the builder
  refuses. That is a mistake in Ferrocup, and no text is known to cause it. The maintainer decided
  the second value.
- **Any text is parsed.** A comment that is malformed inside gives a tree with pieces marked as
  erroneous, and a list of problems. It never gives an error.
- **`version`** is the Java version the file is read at. The maintainer decided that each parser
  reads a comment as the JDK of that version does, as the parser for Java itself reads a file. Which
  tags a parser knows, and the few other readings that changed between JDKs, follow the version.
  "How the parsers are compared with the JDK" lists what was seen to change.
- **The crate does not decide what is documentation.** Whether a run of `///` lines is documentation
  at the file's version, and which lines make one run, are decided where comments are classified.

**Why text and ranges, and not a token of the syntax tree:** the parsers can then be tested and
fuzzed on a comment alone, and the crate needs nothing of the tree to do its work.

### One lossless tree for both forms

A `DocComment` is a tree in the same form as the syntax tree of a file: nodes and pieces in arrays,
named by index, never changed after they are built, and walked without recursion. A piece is a run
of bytes with a kind, as a token is in the syntax tree.

- **Every byte of the comment is in exactly one piece.** The opening and closing marks, the white
  space and asterisks at the start of a line, each `///`, each line terminator and each white space
  are pieces like any other. The text of the pieces, in order, is the comment.
- **The builder refuses a tree that does not cover every byte,** as the builder of the syntax tree
  does, so property 1 holds by how a tree is made and not only by its tests. A parser gives each
  piece with its start and its end, so a byte that it passes over is found out. A tree is refused as
  well when a node is empty, when one is left open and when its nodes do not nest.
- **The tree holds the text of the file,** shared and not copied, as the syntax tree does, so a node
  and a piece can give their own text.
- **A function checks a finished tree from the outside,** for the tests and the fuzz targets. It
  adds what the builder does not look at: that no piece cuts a Unicode escape.
- **A piece never splits a character or a Unicode escape.**
- **Decoration and content are told apart by kind.** A reader that reflows a comment must know which
  bytes are the comment's own words and which are the frame around them.

The kinds of piece:

| Piece        | What it covers                                                                                                                                                                                                                           |
| ------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Open`       | `/**`, with any asterisks that follow it at once, but for the one that belongs to the closing `*/`                                                                                                                                       |
| `Close`      | `*/`, with any asterisks before it                                                                                                                                                                                                       |
| `LineMarker` | The `///` of one line                                                                                                                                                                                                                    |
| `Margin`     | What the form takes off the start of a line: white space and asterisks in a traditional comment, white space before `///` and the indentation that all lines share after it in a Markdown comment, and from Java 25 in a traditional one |
| `LineBreak`  | One line terminator: a line feed, a carriage return, the two together, or one written as a Unicode escape                                                                                                                                |
| `Whitespace` | White space inside the content                                                                                                                                                                                                           |
| `Text`       | Words of the comment                                                                                                                                                                                                                     |
| `Name`       | The name of a tag, an HTML element, an attribute or an entity, and an identifier in a reference or after `@param`                                                                                                                        |
| `Mark`       | A mark of the comment's own syntax, such as `{@`, `}`, `<`, `</`, `>`, `=`, a quote, `#`, a backtick fence or a list marker. Its text says which                                                                                         |

The kinds of node:

| Node                                                                                                                                                    | Form        | What it is                                                                                                                   |
| ------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `Comment`                                                                                                                                               | Both        | The root: the description, then the block tags                                                                               |
| `Description`                                                                                                                                           | Both        | The main description, and the description of a tag                                                                           |
| `BlockTag`                                                                                                                                              | Both        | From its `@` to the start of the next block tag or the end of the content: its name, what the tag takes, and its description |
| `InlineTag`                                                                                                                                             | Both        | From `{@` to its `}`: its name and what the tag takes                                                                        |
| `Reference`                                                                                                                                             | Both        | A reference to a program element: an optional module, a type's name, and after `#` a member with its parameter types         |
| `Snippet`                                                                                                                                               | Both        | The body of a `{@snippet}`, after its colon                                                                                  |
| `Attribute`                                                                                                                                             | Both        | An attribute of an HTML start tag or of a `{@snippet}`: its name, and its value if it has one                                |
| `HtmlStartTag`, `HtmlEndTag`, `HtmlComment`, `Entity`                                                                                                   | Traditional | HTML in the content. A start tag holds `Attribute` nodes. Elements are not matched: a start and an end are separate nodes    |
| `HtmlDoctype`                                                                                                                                           | Traditional | A `<!doctype>`, for which the JDK has a node of its own from JDK 10. The maintainer decided it                               |
| `Escape`                                                                                                                                                | Both        | `@@`, `@*` and `@/`, in the places where the JDK reads them as an escape                                                     |
| `Paragraph`, `Heading`, `BlockQuote`, `List`, `ListItem`, `CodeBlock`, `HtmlBlock`, `ThematicBreak`, `Table`, `TableRow`, `TableCell`, `LinkDefinition` | Markdown    | The blocks of CommonMark, and the pipe table                                                                                 |
| `CodeSpan`, `Emphasis`, `Strong`, `Link`, `Image`, `Autolink`, `HtmlInline`, `HardBreak`, `Entity`, `BackslashEscape`                                   | Markdown    | The inlines of CommonMark. A `Link` whose label is a reference to a program element holds a `Reference`                      |
| `Erroneous`                                                                                                                                             | Both        | Bytes that could not be read as what they started as. Its pieces are kept as text                                            |

What a tag takes is read by its name: a name for `@param`; a `Reference` for `@throws`,
`@exception`, `@provides`, `@uses`, `{@link}`, `{@linkplain}` and `{@value}`; a reference, a quoted
string or HTML for `@see`; text that is not read further for `{@code}` and `{@literal}`; a term for
`{@index}`. A tag whose name the parsers do not know is kept, with its content as a description. It
is not a problem: custom tags are allowed.

**Why one tree for both forms:** a reader that wants the block tags, or every type a comment names,
asks the same question of either form. Only the description's content differs.

**Why elements are not matched:** HTML in comments is often unbalanced, and the JDK's own tree keeps
a start and an end apart. Whether HTML is balanced is a question for a rule.

**Why a reference has parts:** a reader must be able to list every type a comment names, with the
range of each name.

**How the pieces of a traditional comment are held,** as the maintainer decided:

- **What a tag takes that is no node of its own is pieces of the tag:** the text of `{@code}`, of
  `{@literal}` and of a tag with an unknown name, the term of `{@index}`, the name after
  `{@systemProperty}`, the format of `{@value}`, the address of `@spec` and the string of `@see`.
- **A block tag that is wrong is one `Erroneous` node** beside the block tags, to the start of the
  next one. An inline tag that is wrong is one from its `{@` to the place where it goes wrong, and
  what follows is read on as content, as the JDK has it.
- **A tag whose label is not closed is an `InlineTag` with no `}`.** It holds the label as an
  `Erroneous` node, and the names and references before it stay whole.
- **White space at the end of a description is after it,** in the block tag or in the comment.
- **The letters in the name of a tag, an element, an attribute or an entity are those of Unicode as
  Rust has them,** in the Basic Multilingual Plane. The JDK was seen to take none outside it there.
  Which characters are letters differs between the versions of Java, and nothing here follows that.
  To the JDK of every version a mark that goes on with a letter, such as a combining accent, is part
  of such a name too. Here it ends the name.
- **A name of Java has the characters that it may have in code,** at the file's version (Java
  Language Specification, section 3.8), and the parsers ask the lexer for them. That is an
  identifier in a reference, or after `@param` or `@serialField`, in either form of comment. A
  keyword in a reference may have characters in it that a name ignores, as in code. The JDK of every
  version from 8 to 27 was asked about each character that Unicode has assigned, and reads a
  reference so. After `@param` and `@serialField` it ends a name before a character from outside the
  Basic Multilingual Plane, and Ferrocup does too: `@param 𝒳` has no name, and is erroneous. After
  `@see` a reference that starts with such a character is erroneous too, as in `@see 𝒳` and
  `@see 𝒳.B`. One that has it further on is read, as in `@see a𝒳` and `@see #𝒳`. The maintainer
  decided that names of Java follow the version, though the letters of the other names do not.

The crate holds its tree in storage, a builder and kinds of its own: a small copy of the form of the
syntax tree, and not the storage and the builder of `ferrocup_java_syntax`. The maintainer decided
it.

**Why:** the builder of the syntax tree is made from the lexer's output for a whole file, takes the
file's kinds, and refuses a tree whose root is not a compilation unit. A Markdown comment is also a
run of lines with other bytes between them, and not one stretch of text. Reuse would widen that
builder for a second set of kinds, a second source of pieces and another root, to save code that is
short. The price of the copy is that the rule that every byte is covered is written twice, so each
builder has its own test of it.

### Unicode escapes are translated, and positions are as written

Java translates Unicode escapes before anything else reads a file, and a comment is not exempt (Java
Language Specification, section 3.3). So an escape can open a tag, close one or end a line. JDK 27
was seen to read a closing brace written as an escape as the end of `{@code}`, and to give the tag a
range that covers the escape as written.

- **The parsers read the translated characters.** They take them from the lexer's translation of
  Unicode escapes, so the rules are the lexer's and are written once.
- **Every range is of the file as written.** A translated character has the range of its escape.
- **A malformed escape stays as written,** as text. The lexer has already reported it.

### Problems are values, and nothing shows them yet

A `DocComment` carries a list of problems, each a kind and a range: an inline tag that is not
closed, an `@` with no tag name, a tag with no argument where one is needed, a tag that holds what
it does not take, a tag in braces that is a block tag or the reverse, malformed HTML, a malformed
entity, a malformed reference, and nesting deeper than the limit. What the JDK takes is no problem:
a `{@link}` with nothing in it, and from 16 the name of a block tag in braces, which is that of an
unknown tag. The maintainer decided the two about a tag that holds the wrong thing or is in the
wrong form.

A problem's range is never empty, as each is about something that is written: a tag that ends before
its label has begun is a problem at its `{@`. What is wrong is listed once.

A problem in a comment is not a syntax error of the file, and it does not stop the file from being
formatted. What a reader does with an `Erroneous` node is that reader's decision. The tree lets it
leave the node's bytes as they are written. Nothing prints a problem in milestone 2. From milestone
7 a rule of the linter reports each as a finding, so that it can be turned off, suppressed, shown in
an editor and counted in the exit code like any other. The formatter never prints one.

**Why:** the product document makes a syntax error a reason to leave a file alone. A comment with a
stray brace must not stop a file from being formatted.

### Traditional comments

The parser is written from what the JDK of each version was seen to give. The input that shows a
rule is kept as a test.

It reads the content once, left to right:

1. **The frame.** `Open`, then for each line its `Margin`, then `Close`. What is left is the
   content.
2. **Block tags.** An `@` that is the first character of a line's content starts a block tag and
   ends what came before, unless it is inside an inline tag.
3. **Inline content.** Inline tags, HTML start tags, end tags and comments, entities and escapes are
   read where they are well formed. A `<`, `&` or `{@` that begins nothing well formed is text or an
   `Erroneous` node, as the JDK has it.
4. **Inline tags nest.** A tag runs to the `}` that matches its `{@`, counting braces.

Where an `@` is the first of its line is not only a question of white space. The JDK of each version
was also seen to start a block tag at an `@` after an HTML element, an HTML comment or a doctype
that a line ends in, whatever else is before it on its own line, and after an inline tag whose `}`
is the first of its line, unless the tag has a label, which a `{@link}` has also when nothing is in
it. The parser follows it: what a tag takes, and what is in the value of an attribute, decide it as
the hand-written comments show.

These were seen on JDK 27, and each becomes a recorded case:

| Input                                                                                          | What the JDK's tree gives                                                                                                                          |
| ---------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| More asterisks after `/**`, before `*/` and at the start of a line                             | None of them is content                                                                                                                            |
| `{@code x` with no `}`                                                                         | One erroneous node from the `{` to the end of the content                                                                                          |
| `@ notag`, and `@param` with nothing after it                                                  | An erroneous node for each                                                                                                                         |
| A line inside `<pre>` whose content starts with `@`                                            | A block tag                                                                                                                                        |
| `<a href="x" class=y disabled>`                                                                | A start element with three attributes: quoted, unquoted and with no value                                                                          |
| `{@summary sum {@code in}}`                                                                    | An inline tag inside an inline tag                                                                                                                 |
| `@see "a string"`, `@see <a href="u">label</a>`, `@see String#valueOf(char[], int, int) label` | Text; HTML; a reference to the `)` and then a label                                                                                                |
| `{@@`, `@*` at the start of a line, `@/` after `*`, and `@@` in the middle of a line           | An escape node for each of the first three, and text for the last                                                                                  |
| `/** */`                                                                                       | A tree with no start and no end                                                                                                                    |
| `/**/`                                                                                         | A documentation comment whose content is `/`. Ferrocup reads it as an empty `/* */` comment, so this parser is never given it: a listed difference |

### Markdown comments are read in two layers

The JDK does not hand a whole comment to a Markdown parser. Running it showed two layers, and
Ferrocup's parser has the same two, so that each can be compared with what the JDK gives for it.

**Layer 1: the JDK's layer.** It takes the frame off each line, and splits the content into Markdown
text and tags. This is what the JDK's public interface gives for a Markdown comment: a sequence of
nodes of the kind `MARKDOWN`, each holding raw text, with block tags and inline tags between them.
Nothing of Markdown's own structure is in that tree: a heading, a list, emphasis, a table, HTML and
an entity all stay raw text.

**Layer 2: CommonMark.** The description, and the description of each block tag, is read as a
Markdown document, with each inline tag standing as one inline that Markdown does not look inside.
It gives the blocks and inlines in the table of nodes above. Pipe tables are read as well: `javadoc`
27 was seen to render one as a table.

Layer 1 is one scan, left to right, that must know when it is inside a code span or a code block,
because a tag is not a tag there. Its rules are the JDK's and not CommonMark's, so each is learned
by running the JDK. These were seen on JDK 27, and each becomes a recorded case:

| Input                                                                | What the JDK's tree gives                                                           |
| -------------------------------------------------------------------- | ----------------------------------------------------------------------------------- |
| `{@code x}` in a paragraph                                           | An inline tag                                                                       |
| `{@code x}` in a code span, also one fenced by two backticks         | Raw text                                                                            |
| `{@code x}` and a line starting with `@param` in a fenced code block | Raw text                                                                            |
| `{@code x}` in a code block indented by four spaces                  | Raw text                                                                            |
| `{@code x}` after a backslash                                        | Raw text                                                                            |
| A line starting with `@param` inside an HTML block                   | A block tag                                                                         |
| `- @param` as the content of a list item                             | A block tag                                                                         |
| `> @param` in a block quote                                          | Raw text                                                                            |
| `@param` in the middle of a line                                     | Raw text                                                                            |
| An inline tag that starts on one line and ends on the next           | One inline tag                                                                      |
| `{@code x` with no `}`, then a blank line and a line with `@param`   | One erroneous node to the end of the content                                        |
| The label of `{@link String label}`, and the description of `@param` | A `MARKDOWN` node                                                                   |
| Lines indented by six, two and three spaces after `///`              | Raw text indented by four, none and one: the indentation all lines share is removed |
| `//// text`                                                          | A comment whose content starts with `/`                                             |
| `[String]` and `[the length][String#length()]`                       | A link to a program element, with a reference, when the JDK is run as below         |
| `[text](http://example.com)`                                         | Raw text                                                                            |

The JDK gave the same tree for a Markdown comment at `--release` 8, 21 and 27.

**Which lines are code, and which backticks pair,** is all that layer 1 knows of Markdown. JDK 24 to
27 were seen to decide it so, and `tools/doc-comments/comments` has comments for each rule:

- **Indented code** is a line indented by four columns or more, when no paragraph is open. A blank
  line, a heading, its underline, a thematic break, a `>` alone, a code block, and the start of a
  block tag's description end one. In a list the columns are counted from the content of the
  innermost item that the line is indented as far as. A tab goes to the next multiple of four. A
  block tag does not close the items before it.
- **A fenced code block** starts at a line with three or more backticks or tildes, and there is no
  backtick after a fence of backticks. It ends at a line that starts with as many of the mark,
  however far that is indented and whatever is after them, which is read as text and may be a tag.
  It also ends at the first line to the left of the item it is in, and otherwise with the content.
- **A fence right after a `>`,** with no white space between, starts code too. That ends at the
  first line with fewer `>`, and at no fence. After a `>` and a space there is no fence.
- **An item of a list** has a space or a tab after its marker, and may have nothing else: `+ ` is an
  item, and `+` is text. All the white space after the marker counts for the column that the content
  is at. An item may start in an item on the same line, and there the JDK looks no further. When
  that one has nothing in it, a paragraph is open after it, unless the white space after its marker
  takes at least as many columns as the first marker does with its own. A tab after a marker goes to
  the next multiple of four on the line. When it takes more than one column, only a tag is found
  after it: a fence there starts no code.
- **A code span** ends at the next run of as many backticks. When there is none, a run of one fewer
  is looked for, and so on. The search goes no further than the paragraph, and stops at a fence of
  backticks of another length. After a run on the line of a heading, or after the fence that closes
  a code block, it goes on into the paragraph that starts on the next line. So a backtick in a
  heading and one in the text under it hide the tags between them. When the next line is to the left
  of the content of the item that the run is in, the search stops before it.
- **Indented code after a run** on such a line stops the first search too. The JDK then looks from
  the same place again, for one backtick fewer or for the next run on the line, but as if it was
  where the last search ended. So the second search goes past the code, to the line that ends the
  paragraph after it, and a third starts as after that line. How the last one ended decides what the
  code is read as. It is text when that was in a paragraph, or at an item or a quote. It stays code
  when that was at its own start, at its end, at a blank line, a heading, an underline or a break.
  So after one run of a single backtick it is always code. After one run of two it is text when a
  paragraph follows it that ends with the comment, and code when a blank line is after that
  paragraph. What the JDK does with other code than that of the two cases here is not followed, as
  the list of such readings below says. The rule was seen to hold in these, both for code that has
  no backticks and no block tag after the marker of an item:
  - After one run, when no line of the code starts with a `>` or a fence or has an item with nothing
    in it. After the code is the end, a blank line, a heading, a break, or a paragraph or quote that
    has no backticks and no fence and that no item ends.
  - After several runs, when the end, a blank line, a heading or a break is after the code.
- **A backslash** hides the two characters after it, also the end of a line. The JDK counts UTF-16
  code units, so a character from outside the Basic Multilingual Plane is hidden alone, and a
  surrogate with no partner counts as one.
- **A block tag** may follow the markers of list items. A `Mark` holds each marker, outside every
  node. When the tag before is erroneous, the markers are part of that, as the JDK has it.
- **The indentation of a first line is content** when the description starts on a line of its own:
  at the start of the comment, after the name of a tag that takes only a description, and after a
  reference. So `@return` and then a line indented by four columns gives code. After any other thing
  that a tag takes, the white space is not content.
- **The escapes** `@@`, `@*`, `@/` and `{@@` are read as in a traditional comment.

**Layer 2 follows version 0.31.2 of the CommonMark specification.** These are the places where it
leaves a choice, where Markdown meets a tag, or where the JDK adds something. Each was seen on
JDK 27. The maintainer accepted each:

- **A tag is one character to it,** U+FFFC. That is a symbol, so `*{@code x}*` is emphasis and
  `a*{@code x}*b` is not (section 6.2). The label of an inline tag is a document of its own, and so
  is the description of each block tag: a definition counts for the description that it is in.
- **A link needs a label that is defined, or that is a reference to a program element** and has no
  definition. `[text][A#b(int\[\])]` and `[A]` are links, and the `Reference` is a node in the link.
  White space may be between any two parts of such a reference, which it may not in `{@link}`, but
  not before a `#` at the start, nor after a `)` or a `/` at the end, nor between a `/` and a `#`.
  Brackets have a backslash before them, and those are `Mark` pieces in the reference. What is in a
  reference has no nodes of Markdown: the name in `[_a_]` is `_a_`, and there is no emphasis, though
  `javadoc` prints the text of the link with some. An image takes a reference too, though `javadoc`
  has no use for that and prints it as text, with its emphasis: `![_a_]` comes out as
  `![<em>a</em>]`. It takes none when an address or a defined label is right after it, as `javadoc`
  has a link there: in `![t][A](d)` the link is `[A](d)`, and `![t]` is text. It does take it when
  that label is itself followed by a reference, as in `![t][A][x][B]` with `[x]` defined: there
  `[x][B]` is the link. A link that is a reference may be in another link that has an address or a
  definition, as `javadoc` has it: in `[a [B] c](d)` both are links. The specification has no link
  in a link (section 6.3). It may not be in another link to a program element, but an image with a
  reference may: `[![A] b][C]` is a link.
- **A table** is read as the JDK's parser does. The specification has none. Its header is a
  paragraph of one line with a `|`, which may come after definitions, and the line under it has at
  least as many columns, and a `|` too. That line may be indented by any width. White space after
  the last `|` of the header is one more column, unless the header starts with a `|`. Every line
  after that is a row up to a blank line, a line with only a `|`, or one that starts another block
  and has no `|`. A row has no more cells than the header, and what is after them is in no cell. The
  line under the header is `Mark` in the table, and in no row.
- **A list may start right after a definition** with an empty item or any number, which it may not
  after a paragraph (section 5.2).
- **An entity** is anything of the form `&name;`, whether HTML has that name or not. The names would
  be a table of their own, and the text is the same.
- **No address without `<` and `>` is a link, and `~~` is text,** since the JDK's parser reads
  neither.
- **Punctuation is what Unicode's categories say** (section 2.1), in the newest version of Unicode's
  data that a pinned JDK has. The table of it is made with that of the characters of a name.
- **What layer 1 reads as code is not always a code block here,** and the other way round. Layer 1
  follows the JDK's search for tags, and layer 2 the JDK's parser, which are two pieces of code
  there too.

The marks of a block are `Mark` pieces, wherever they are: the `>` of a later line is one inside a
code span that goes over it. White space around a block is in none of its nodes, but for the lines
between two blocks in one container.

**A Markdown comment is read as from Java 24 on, whatever the version of the file is.** JDK 23 ends
the description before an indented code block at the end of a comment, and all of the block is lost
there. No byte may be lost, and before 23 there is nothing to follow.

**Why two layers:** the first is where the JDK departs from CommonMark, and it is the part the JDK
shows exactly. A parser built as one pass over CommonMark, with tags fitted in afterwards, could
only be compared with the JDK as a whole, and a difference would be hard to place.

**Why a tag is opaque to layer 2:** the JDK reads a tag before Markdown and a tag's own content by
the tag's rules. Emphasis must not pair across a tag's braces.

### Nothing recurses without a bound, and work is linear

Inline tags, type arguments in a reference, and Markdown's blocks and inlines nest at most a fixed
number of levels in one comment. Content nested deeper is kept as text inside an `Erroneous` node,
with a problem. For an inline tag that node is its `{@`, and what follows is read as the text around
it. A reference with deeper type arguments is erroneous as a whole. Quotes, items of lists,
emphasis, links and images are counted together, for each description on its own. The one that is a
level too deep is an `Erroneous` node, and all in it is text but for its tags. Parentheses in the
address of a link nest at most 32 deep too, as they do in the JDK. The limit is 32, as the
maintainer decided. The measurement does not ask for another: the deepest comment of the corpus, one
project with 7,019 of them, nests one level, and a build without optimization reads each kind of
nesting at the limit on a stack of 64 KiB. The comparison fails when a comment of the corpus nests
more than 16 levels.

A parser's work grows linearly with the length of the comment. What is in the value of an attribute
is not read as it is outside one, so a comment can be written in which every `<` makes the parser
read to the end and go back. After 64 steps of such work for each character, the `<` of every start
tag is erroneous at once, also of one that is well formed. The JDK has no such limit, and a comment
needs many such elements to reach it. The maintainer decided this limit. The places where a careless
parser does more are known: a run of unclosed tags, a search for a closing quote or backtick string
that is repeated from each opener, the many attributes of one element, each of which asks whether a
line has ended in the element, a long run of emphasis marks, and brackets nested in brackets. Each
has a test that doubles the input and counts the parser's steps.

**Why a limit of its own:** a reader calls these parsers from wherever it is, not from the thread
with a large stack that the Java parser runs on. Bounded nesting is what keeps any recursion in the
crate safe there. So the test of nesting at the limit runs on a thread started with a small stack.
Its size is a constant of the test, 256 KiB.

### How the parsers are compared with the JDK

A small Java program, `tools/doc-comments/DocAnswers.java`, one source file with no dependency and
no build tool, reads Java files on a pinned JDK and prints the tree of each documentation comment
that the JDK gives one for. It is written in the Java of version 8, so that each JDK compiles the
one source. A trial for this document compiled and ran such a program on JDK 1.8.0_502, 11.0.32,
17.0.17, 21.0.11, 23.0.2, 25.0.1 and 27.0.1.1. JDK 27 warned that the form of the position call that
all seven have is to be removed, so a later JDK may need a second small file for it. For this it
uses the JDK's public interface alone: it parses each file, and for each declaration asks for the
tree of its documentation comment and for the position of each node in it. Running the JDK showed
that this needs the parse and no later step.

As in the comparison with javac, the program reads and decodes each file itself, turns every
position into a byte offset, and prints plain text with one record on a line. A record is a node of
the JDK's tree: its depth, its range and the name of its kind.

**The hand-written comments** are in Java files in `tools/doc-comments/comments`, each with the
answers of the JDKs beside it, as the comparison with javac has them. A file is read by the JDK of
each of the six versions, and by that of any other version its answers name.

**The comparison runs at the six versions of the comparison with javac, each on its own JDK,** as
the maintainer decided. No JDK is told to act as an older version. Before Java 23 a run of `///`
lines is no documentation comment on either side, so the Markdown parser is compared at 25 and 27
alone, but for the hand-written comments of a reading that changes between two JDKs, which are
compared at the version on each side. Some Markdown comments are compared at 24 too, the first
version whose reading is followed. A file that javac's parser rejects at a version is left out there
and counted, and so is one that Ferrocup refuses before it is lexed.

**The JDK's reading of a comment changes with the JDK.** The hand-written comments were read by the
JDK of every version from 8 to 27, and each change below was seen at the version it names. What the
last row says of a Markdown comment was seen on JDK 23, 24, 25 and 27 alone:

| From | What the JDK's tree gives from there on, and what it gave before                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 9    | A tag of its own kind for `{@index}`, `@hidden`, `@provides` and `@uses`, which were unknown tags. A `-` can be in the name of a tag or of an attribute, and a `:` in that of a tag: a tag's name ended before one, and an element with such an attribute was erroneous. White space before the text of `{@code}` and `{@literal}`, after the first space, is part of the text. JDK 8 left it out                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| 10   | A tag of its own kind for `{@summary}`. A node for `<!doctype>`, which was an erroneous `<` and text. A reference to a type named `var` is erroneous. The next such names are `yield` from 13, `record` from 14, and `sealed` and `permits` from 15. Each is still a name of a member, of a parameter or in a longer name                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| 12   | A tag of its own kind for `{@systemProperty}`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| 15   | Text for a `>` that closes nothing, which was an erroneous node. A module in a reference, such as `a/b.C`, which was erroneous. An `@` at the start of a line inside a tag that holds raw text, such as `{@code}` or an unknown tag, is text there. It ended the tag, which was erroneous                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| 16   | A tag for `{@return}`, and an unknown tag for the name of any other block tag in braces, which were erroneous. A text node for the white space between two elements in a tag's label, which was left out. An asterisk right after the name of a tag is text of the tag, and was in no node. The quote that starts the value of an attribute ends the start of its line, so an `@` after the element is text. It started a block tag when a line had ended in the element, and an `@` in the value then made the element erroneous                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| 17   | An inline tag inside the label of a `{@link}`, `{@linkplain}`, `{@index}` or `{@summary}`, which was text. A `{@` that starts no tag is erroneous there and the next `}` closes the label's tag, where it was text and its braces were counted                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| 18   | A tag of its own kind for `{@snippet}`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| 20   | A tag of its own kind for `@spec`. A reference with `##` and an anchor, which was erroneous. A format before the reference of `{@value}`, which was erroneous. A name without a `#` in `{@value}` is that of a member, so it is one name, after a module or alone, and may be `var`: `{@value A.B}`, `{@value A[]}`, `{@value A<B>}` and `{@value int}` are erroneous. It was a reference to a type, which may be each of these and not `var`. Text for `<![CDATA[` to `]]>`, and an erroneous node that starts with `<!` rather than with `<` alone. A member in `@throws` is erroneous, where it was a reference. So is one in `@exception`, `@provides`, `@uses` and `@serialField`                                                                                                                                                                                                                                                                                                                |
| 21   | Escapes for `{@@`, and for `@@` and `@*` at the start of a line and `@/` after `*`, which were erroneous nodes and text. An `@` at the start of a line inside a label does not end the tag, and one after a `{` in the quoted string of `@see` does not end that. An `@` right after the name of a block tag is text of it, and started another. What a tag took before a line's `@` did the same, as in `@param a @b`. An `@` after other text on a later line of a label ended the tag too, unless an element, an entity, a tag or a brace came between. Braces inside a word that a tag takes are counted, as in `{@index a{b}}`, where the first `}` ended the tag. White space after the last end of a line, before the `*/`, is part of a tag that is not closed. Asterisks and white space alone on the line of the `*/` are margin, as in a last line of `* * */`. All but the first asterisks were text. White space alone on an earlier line with no asterisk is margin too. It was content |
| 22   | A reference in `{@inheritDoc}`, which was erroneous                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| 23   | The `{` of a `{@@` in the label of a tag counts as a brace. It was an erroneous `{@`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| 24   | An `@` at the start of a line inside the quoted value of an attribute is part of the value. It started a block tag. In a Markdown comment that ends in an indented code block, an inline tag in that block is raw text, where JDK 23 ended the description before the block                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| 25   | The white space that every line starts with, after its margin, is no content when nothing else is on the line of the `/**`. A line of white space alone does not count. It was content. The tree has it in each line's `Margin`. The line of the `/**` takes part when it starts with white space of Unicode, such as an em space, after its blanks, and when an asterisk is before its white space                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |

One reading follows the build and not the version. `{@link A#b(@C int)}`, with an annotation in the
parameter, is a reference on the pinned JDKs of 8, 9, 10, 12, 14 and 16, and erroneous on those of
11, 13, 15 and every version from 17.

The maintainer decided that Ferrocup's parser follows the JDK of the file's version in each of
these. So each row becomes a table in the parser, of the reading and the version it starts at, and a
hand-written comment for the row is compared at the version before the change and at its own.

One consequence reaches the formatter. In a file read as Java 17, `{@snippet}` is an unknown inline
tag, and its body is that tag's text. The maintainer decided that the formatter copies the text of
an unknown inline tag as written, which the design document for the formatter's style records.

**The JDK's positions are not all right,** and an older JDK gives fewer:

- **No end:** before JDK 14 an end element, an entity, an HTML comment and an attribute, before 18
  an attribute with no value and `@hidden`, and on every JDK a `<!doctype>` and an attribute whose
  value is empty. A node that ends with such a node has no end either.
- **A wrong range:** from 14 to 17 an attribute with a quoted value ends one character short. On
  every JDK a `<!doctype>` starts after that word. Before 9 the text of a label that starts with a
  `{` starts after it. Before 16 a node that starts or ends at a Unicode escape does so inside the
  escape, and one that ends before a carriage return and a line feed has the carriage return in it.
  Text that starts with the two starts after the carriage return. From 21 a node still ends inside
  an escape that is right before the end of a line or the `*/`, and the next one starts there. From
  16 to 20 that is so before the `*/` alone. From 16 the white space between some elements in a
  description is an empty range.

A start or an end that the JDK gives is compared, one that it does not give is left out of the
comparison, and one that it gives wrongly is a listed difference.

**Which comments are compared.** The JDK gives a tree only for a comment it has attached to a
declaration. It was seen to give one for a package, a class, a local class, a method, a field and an
enum constant, and none for a local variable or for a comment that no declaration follows. A comment
of Ferrocup's is paired with the JDK's tree whose content starts inside it. A comment with no pair
is not compared with the JDK: its round trip is still checked, and it is counted.

**What of a comment is compared.**

- **Traditional comments: every node of the JDK's tree,** by kind, range and depth: block tags and
  inline tags of each kind, references, identifiers, HTML start and end elements, attributes, HTML
  comments, entities, escapes, erroneous nodes, and text.
- **Markdown comments, layer 1: every node of the JDK's tree,** by kind, range and depth: the runs
  of Markdown text, and the tags with their parts.
- **Markdown comments, links to program elements:** what each reference that the JDK makes from a
  Markdown link refers to, in order. White space is not compared. The JDK gives such a link no
  place, and whether it calls the link plain is not in Ferrocup's tree. The maintainer accepted
  this.
- **Markdown comments, layer 2** is not in the JDK's public tree. The next section says how it is
  compared.

**How the two are put in the same terms.** Ferrocup's tree is turned into the JDK's records, in the
JDK's order, by code on Ferrocup's side, in the tests of `ferrocup_java_doc`. Nothing is changed on
the JDK's side but this:

- **Text that the JDK cuts is joined.** The JDK splits the description at the end of its first
  sentence: `First. Second` gave two text nodes with the space between them in neither. Where one
  sentence ends follows rules that a caller of the JDK can change, and no reader of Ferrocup's tree
  needs it. So text nodes that follow one another with only white space and margins between them are
  one record, from the start of the first to the end of the last.
- **A comment with nothing in it is left out.** The JDK's tree of it has no nodes under its root.

**On a JDK from 23, the program is run twice on each file.** Run with the JDK's usual modules, the
JDK was seen to turn a Markdown link to a program element into a link node that has no start, and to
end the comment one character early when such a link is last. Run with
`--limit-modules jdk.compiler`, it gave a tree in which every node has a start and an end, and the
link stays raw text. So the second way gives the records that are compared node for node, and the
first way gives only the references made from Markdown links.

**The same three settings as the comparison with javac.** Hand-written comments have the JDK's
answers recorded beside them, and the default tests compare Ferrocup with the recorded answers
without a JVM. The check that is asked for runs the program on the pinned JDK of each version, fails
when a recorded answer is no longer what that JDK gives, and then compares every documentation
comment of the corpus. It prints how many comments matched, how many had no pair, how many left a
problem, how often each known difference applied, and how deep the deepest comment nests, which the
limit on nesting is set from. A snapshot holds these counts, so that a comment the JDK gives no tree
for any more is seen.

**The check has a recipe and a CI job of its own.** The recipe, `just doc-comments`, compiles the
program, runs it on the hand-written comments and compares with the recorded answers, and then runs
the comparison on the corpus. It needs the pinned JDK of every version from 8 to 27, since some
comments have answers at a version between two of the six, and the fetched corpus. The CI job runs
on Linux alone. It runs on a pull request that changes `ferrocup_java_doc`, a crate it uses, the
comparing code, the programs, the list of known differences, the list of the corpus or a pinned JDK,
on every push to `main`, and when it is started by hand. The code that says which comments are
documentation is no part of it: the comparison with javac checks that.

**These differences from the JDK are listed** for traditional comments. The maintainer accepted each
entry. In the first five Ferrocup reads something else:

| Difference              | What the JDK does, and why Ferrocup does not                                                                                                                                                                                             |
| ----------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `LostAfterAnInlineTag`  | After an inline tag written as a block tag, such as `@code` at the start of a line, its tree has nothing of the rest of the comment. Ferrocup makes that tag erroneous, with a problem, and reads the tags after it: no byte may be lost |
| `LostAfterASerialField` | The same after a `}` that follows the type of a `@serialField`                                                                                                                                                                           |
| `AnnotatedParameter`    | Some builds before 17 take an annotation in a reference's parameters. Ferrocup refuses it at every version, as every build from 17 does                                                                                                  |
| `MemberOfNoClass`       | It takes a name after a primitive type or an array type, as in `A#b(int.c)`. Neither has member types (Java Language Specification, section 4.3). The comparison with javac has a difference of the same name                            |
| `CommentInAReference`   | Before 15 it reads `//` and `/*` in a reference as the start of a comment. A comment of Java is not found inside another                                                                                                                 |

The rest are places. The JDK gives a place that is not where the node is written, or leaves bytes
out of every node, and Ferrocup's tree has each byte where it is: `QuotedAttributeEnd`,
`DoctypeStart`, `EmptySpace`, `SpaceAfterTheFirstSentence`, `TextAfterAnEscapedTag`,
`SpaceInALabel`, `AsteriskAtTheStart`, `AsteriskAfterANode`, `BraceAtTheStart`, `BraceAtTheEnd`,
`SpaceBeforeTheEnd`, `InsideAUnicodeEscape`, `CarriageReturn`, `CodeInPre` and `LineAfterCodeInPre`.
The list in the tests says what each is. `CodeInPre` was found in the corpus, and the maintainer
accepted it. From 25 the JDK ends a `{@code}` before its `}` when it is the first thing in a `<pre>`
and a line ends right after its name or after one space there, as in `<pre>{@code`. So the `}` is in
no node, and neither is white space between the two. `LineAfterCodeInPre` is the same reading of a
`<code>` that is the first thing in a `<pre>`, as in `<pre><code>` at the end of a line: from 25 the
end of that line, with the margin after it, is in no node when a `</pre>` follows.

**Some readings of the JDK are not followed and not listed.** The maintainer accepted each. They
were seen when Ferrocup was compared with the JDK on comments made at random from the parts of tags.
In one run of 15,000 comments, each at six of 16 versions, 22 of the 89,686 comparisons parted, each
time in one of these. Those from the one about elements in a label on were found in other comments.
The list may not be complete. No hand-written comment has one, and one in the corpus would be found:

- Before 21, when a `<!--`, a `<!doctype` or the quote of an attribute is not closed in the label of
  a tag, and the search for its end passes the end of a line, the next `@` of the label ends the
  tag.
- At 21 and 22, a `@/` in a label is text after an `@` that starts a line of the label.
- White space and asterisks at the end of a tag that is not closed are sometimes in its last node
  and sometimes not.
- After an erroneous tag that ends with an asterisk, a `/` that follows an `@` starts a node of its
  own.
- Before 16, an asterisk that starts the text after the first sentence is in no node, and neither is
  one that starts a line of a `<!doctype`.
- Before 21, an `{@` in the term of an `{@index}` changes which `}` ends the tag.
- From 25, elements in the label of a tag are sometimes left out, and text beside them too. That was
  seen when the tag is in a `<pre>`, as in `<pre>{@link A <i>b</i>}</pre>`, and when the label has a
  `<pre>` that is not closed, as in `{@return a <pre>}` with text after it.
- White space of Unicode, such as an em space, is text to Ferrocup, except in the indentation
  from 25. The JDK leaves it out of the text that starts with it in some tags, and takes it as the
  end of a name in some.
- A form feed is white space to Ferrocup at every version. The JDK of 8 to 20 takes one after the
  name of a tag as part of the name, that of 21 and 22 finds a block tag after one in the middle of
  a line, and that of 23 to 27 finds none after one at the start of a line, unless that is part of
  the white space that every line starts with, from 25. From 23 one after the name of a tag is text
  of the tag. In a Markdown comment the JDK's parser has it as text at the start of a line and after
  a `#` or a `-`.
- Text that the JDK takes in a reference or a tag, and that is erroneous to Ferrocup: `@param < T>`,
  `@throws } b`, `{@link A#b(int...[])}`, `{@link var<X>}` and other names like `var` from the
  version that refuses them alone, `{@value m/A//}` from 15, and at 8 half of a surrogate pair in a
  name.
- A Unicode escape at the end of a line in rarer places: from 21 an escaped full stop that ends the
  first sentence, and a tag, an element or an entity that ends in an escape, with a `<p>` on a later
  line, and at every version an escaped blank before a `<p>`.
- At 21 and 22, `@@` and `@*` anywhere in a later line of a label are escapes.
- After a snippet with no body, as in `{@snippet` and then `:@since a` on the next line, the `@` is
  text to the JDK.
- From 9 to 15, text that starts with two backslashes starts after the first. At 9 a backslash at
  the end of a line hides a block tag on the next.

**One more difference is listed for Markdown comments,** and `LostAfterAnInlineTag` applies to them
too. The maintainer accepted it:

- `SpaceAroundMarkdown`: the JDK's text after the name of a tag may start with the end of the line
  and the `///` of the next one. After empty lines at the start of a comment, the text and the
  comment start too early. Text may end with the white space before a block tag, or before that in
  front of an inline tag. A text of white space alone may be on one side only. The rule takes no
  other place: where the JDK starts earlier, Ferrocup's text starts with the content of a line, the
  start and the end of a tag have to agree, and so has every byte that is not white space. The JDK
  has more forms of such places than these, so a corpus with Markdown comments may ask for a wider
  rule.

**These readings of a Markdown comment are not followed and not listed.** The maintainer accepted
each. In two runs of 1,500 comments that were made at random from the parts of tags and of Markdown,
none of the 2,917 that JDK 27 could read parted from it, where white space around text is not
counted. In two of 800 with lines that no person would write, 23 of 1,559 did. A second generator,
of whole comments with nested lists, fences, tables and tags, gave 146 of 3,854. The list may not be
complete. No hand-written comment has one:

- After a run of backticks that starts no code span, the JDK goes on as if the line that ended the
  search was read, and is then wrong about some of the lines up to there and after it: a tag may be
  raw text, or a fence may start no code. Ferrocup does the same for the lines that were seen to
  matter, but not for all of them. In the three lines ```## The `` mark and `x` ```,
  `### The `` mark` and ``@param p `x` ``, the JDK reads the block tag, and Ferrocup has raw text.
- Indented code right after the line of a heading, or of a fence that closes a code block, when a
  run of backticks on that line is not paired with another of the same length there. The code and
  what is after it were seen to be read as the JDK reads them in the two cases under "Indented code
  after a run" above. In all others, a tag of the JDK may be raw text to Ferrocup, or raw text a
  tag. After ```# ` b `` ```, the JDK reads the tag in ``    a ` {@code x}`` when a blank line is
  next. After `# `` `, it reads the one in `    > {@code x}` when a line of `>` alone is next. After
  `# ``` `, it has raw text for `    a ``` {@code x}`, but reads the tags in a fenced code block
  that is next. Ferrocup has raw text for all three.
- In an item in an item whose markers take as many columns, as in `- - @param a`, the JDK reads no
  tag, and Ferrocup does not either. The JDK reads none for some markers of unequal width too, as in
  `1. 10. @return a` and `100. - @return a`, where Ferrocup has a tag. What else the JDK makes of
  such a line, and of the lines after it, is not followed.
- A fence in an item in a quote, as in `>- ``` `, is closed to the JDK by the next line of the
  quote.
- A line of `>` alone, and after it four spaces and another `>`, is code to the JDK in some places.
- The JDK leaves out the marker of an item, but for a `-`, when only white space is after it and the
  description ends there. Ferrocup keeps it: no byte may be lost.
- A `@spec` with no title is erroneous to the JDK when the next tag is in an item of a list.
  Ferrocup reads the tag.
- Indented code after a line of backticks that ends a code span is code to the JDK, as after
  `a ```a` and a line of three backticks. Ferrocup reads a tag there.
- A U+FFFC that is written in the comment, as in `[A##` with one after it, is a character of the
  reference to the JDK. Ferrocup takes it for a tag, and has no link.
- One empty line at the end of the comment is in the JDK's text and not in Ferrocup's when it is
  after an unclosed fence, or after a line that ends in a backslash and one more character, as in
  `a \b`. After two such lines at the end the first is in it too, when a backslash is before them.
- After a paragraph whose last line ends in a Unicode escape, the JDK's text ends inside the escape
  and the rest is a text of its own, when another block follows. After a tag that ends so, the next
  text starts inside it. The place of a block that ends in a surrogate pair written as two escapes,
  or in an escape inside a tag, is cut inside them. The JDK's text also starts early before a line
  that ends in an escape, after an empty line at the start of the comment and after the name of a
  tag.
- A vertical tab that ends a link definition, as in `[a]: b` with one after it, is white space to
  the JDK. Ferrocup has a paragraph there, which the next line goes on. The formatter leaves a
  comment with a vertical tab as it is, and the check does not take one that is laid out otherwise.
- The JDK stops with an exception on some comments, such as one that ends in a backslash or a `{`,
  and does not come to an end on some, such as `- - -   - abc - `. Ferrocup reads them.

**Known differences** are listed as they are for javac, and a change to the comparing code, to its
program or to this list is a high-risk change in the same way, as the maintainer decided: each with
an identifier, a hand-written comment that shows it, the reason, and a rule that recognizes it from
what the two sides say. A new entry needs the maintainer's yes.

**Why the public tree and not `javadoc`'s HTML:** the tree has a position for each node, so a
difference names the bytes it is about. HTML has none, and comparing it would need a renderer on
Ferrocup's side that nothing else uses.

### Layer 2 is compared with the JDK's own Markdown parser

This comparison uses a part of the JDK that is not public, and the maintainer approved that. The
provenance rules allow that: a check may call classes that a JDK does not export, and learn their
names and signatures from `javap`.

From JDK 23, which is where Markdown comments start, the JDK holds a CommonMark parser in the module
`jdk.internal.md`, which exports its packages to the JDK's own tools alone. Run through
`--add-exports` on text written for this document, it gave a tree of blocks and inlines, pipe tables
included, each with the line, column and length of its source.

The nodes of a description are those of the run with `--limit-modules jdk.compiler`, where a link
stays raw text. That run must not load `jdk.internal.md`: with the module added to it, the JDK gave
the same tree as with its usual modules. So a second program, `MarkdownAnswers.java`, reads what the
two runs printed, in a third run with the JDK's usual modules. It takes each description's text from
the file, at the places of its nodes. It leaves out the margin of each line, translates Unicode
escapes, and has U+FFFC where a tag stands. Where the JDK starts a node before the content of its
line, or inside a Unicode escape, the text starts at the first content after that. It hands that
text to the JDK's parser, and prints each node with its kind and its place in the file.

Ferrocup's side turns its layer 2 into the same records, and compares every block and inline by
kind, depth and range. This is left out:

- White space at the ends of a node, a cell with nothing in it, and the place of a hard break, which
  that parser gives none.
- Text, and with it what an escape or an entity stands for. That parser has no node for either.
- A link that refers to a program element, and what the parser reads in it. It knows nothing of
  program elements, so what is around such a link may be read otherwise too. The references are
  compared as said above.
- The level of a heading, and the kind and the first number of a list.
- Whether a link is an address between `<` and `>`, and which bytes are marks. A snapshot of
  Ferrocup's own nodes and marks holds both.
- The Markdown of a comment that `LostAfterAnInlineTag` applies to.

What Ferrocup knows of that parser comes from the names and signatures `javap` prints and from
running it, never from its source. `javap` is never run with `-c`, or with any other option that
shows the code of a method.

What this compares is CommonMark as the JDK's parser reads it, set up by the program. It is not
`javadoc` from end to end: how `javadoc` sets that parser up, and what it puts where a tag stands,
is not visible from outside. When the comparison was built, a hand-written comment for each kind of
block and inline was also run through `javadoc` 27 itself, and its HTML had each as this says. So
were links around a link to a program element.

**Two differences are listed,** both places. The maintainer accepted both:

- `ContainerOfALazyLine`: when the last line of a paragraph has not the marks of a quote, a list or
  an item around it (section 5.1), and is as long as what is before that container on its first
  line, the parser ends the container a line early, as in `> - a` with `bb` under it. Its paragraph
  has the line, and so has a container that the line is longer or shorter for. The rule takes one
  such line, with no white space at its end. The JDK does the same in more places, which fail the
  comparison.
- `PlaceAfterAPipe`: a place in a cell is a character too early for each `\|` before it. Where that
  is in the middle of a character outside the Basic Multilingual Plane, the comparison fails.

**These readings of the JDK's parser are not followed and not listed.** The maintainer accepted
each. Ferrocup follows the specification in each but the last two, and each fails the comparison, so
that one in the corpus would be found. They were seen in some 140,000 comments made at random from
the parts of Markdown, of which fewer than 1 in 200 parted. The list may not be complete:

- It has a hard break too many after a line that ended in one, when a later line of the paragraph
  ends in a mark or an inline, as in two spaces after `a`, then `*b*`, then `c` (section 6.7).
- A fence of backticks with a `~` right after it, and one of tildes with a backtick there, is text
  to it (section 4.5).
- A line of `=` and then `-` under a paragraph is an underline to it, as `=-` (section 4.3).
- `a <!A>`, `a <!A1 b>` and `a <??>` are text to it, and so is a block that starts with `<!a`
  (sections 4.6 and 6.6).
- An address with an unclosed `(` is one to it in a definition, as in `[a]: b(`, and so is one with
  white space or a title after it in a link, as in `[a]((b "c")` (section 6.3).
- It takes a second definition on the line of the first, as in `[a]: b [c]: d` (section 4.7).
- When the line after a definition starts like a title and is none, it has that line in the place of
  the definition, and in none of what follows (section 4.7).
- The last line of a quote, with nothing but white space after its `>`, is in the place of an item
  or of code in the quote.
- `[A]: x\]` at the end of a comment gives a link to `A`.
- In `[__a_] [_a__]` it has emphasis from the first link to the second. `javadoc` has two links, as
  Ferrocup does.
- After a `{@@` at the end of a line the JDK loses the end of the line, so the lines after it may be
  read otherwise: a fence there starts no code.
- A tag may be in what is after a `##`, as in `[A##{@code b}]`. Ferrocup departs from the JDK on
  purpose: it has no tag in a reference.

**These readings of `javadoc` 27 are not followed either.** The JDK's parser alone knows nothing of
program elements, and it reads the first four as Ferrocup does, so the comparison does not see them.
They were found by comparing Ferrocup's links with the HTML that `javadoc` writes. In each, `[x]`
has a definition, and `A`, `B` and `C` are program elements. Ferrocup follows the specification in
these four, and the maintainer accepted each:

- `[x][1[A]]`: `[x]` is text to `javadoc`, and a link to Ferrocup, as no label is after it.
- `[[B]][x][A]`: `javadoc` has the outer brackets of `[[B]]` as text, and then `[x][A]` as a link to
  `A`. Ferrocup has `[[B]][x]` as a link with one to `B` in it, and then the link `[A]`.
- `[![1][x]][A]`: `javadoc` prints `![1][x]` as it is written in the link to `A`. Ferrocup has an
  image there.
- `[x][1][A]`, where `[1]` is neither defined nor a program element: `javadoc` has a link for `[x]`,
  and then the link `[1][A]`. Ferrocup has `[x]` as text.

These differ too, and the maintainer accepted each:

- `[![t][A](d)][C]`: `javadoc` has the link `[A](d)` in a link to `C`. Ferrocup has `[A](d)`, and
  then `[C]` as a link of its own.
- `[![t][A][x][q q]][C]`, where `[q q]` is no label of a link: `javadoc` has one link to `C`, with
  the rest as text in it. Ferrocup has the link `[A][x]`, and then the link `[C]`.
- `![t][A][x][x][B]`, with two defined labels and then a reference: `javadoc` has the links
  `[A][x]`, `[x]` and `[B]`. Ferrocup has `[A][x]`, and then `[x][B]`.

| Alternative                                 | What it costs                                                                                                                                         |
| ------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| Compare with the HTML that `javadoc` writes | Public, and the whole of `javadoc`. Needs a renderer to HTML in Ferrocup's tests, rules for what `javadoc` changes on the way, and gives no positions |
| Do not compare layer 2 with the JDK         | Nothing to build. Layer 2 then rests on tests written from the CommonMark specification alone, and the roadmap's comparison covers layer 1 only       |

### Fuzzing and property tests

Each parser has a fuzz target. A target reads its input as text, frames it as a comment of its form,
parses it and checks what the crate promises:

- the pieces, in order, are the comment, byte for byte;
- no piece is empty, splits a character or splits a Unicode escape;
- a node's children are inside it, in order, and do not overlap;
- each problem's range is inside the comment, and is not empty;
- parsing the same text again gives the same tree.

A time limit on one input makes work that is not linear a finding. An input that finds a bug is
reduced and kept as a default test.

The property tests build comments from parts that matter, such as tag openers, braces, backticks,
angle brackets, line terminators of each kind and Unicode escapes, and check the same promises.

### What it needs from other crates

- **`ferrocup_text`:** offsets and ranges.
- **`ferrocup_java_version`:** the Java version, which each parser takes.
- **`ferrocup_java_lexer`:** the translation of Unicode escapes over a range of text, with the range
  of each translated character, and its notion of a line terminator. The design document for the
  lexer offers the translation as one public function, for this crate. Also whether a character may
  start a name or go on with one at a Java version, and the text of a name for comparing.
- **`ferrocup_java_syntax`:** nothing to parse a comment. A reader asks it which tokens are a
  declaration's documentation comment and which `///` lines make one run, and hands their ranges
  here.

## How it is checked

The crate carries properties 1 and 2 of the architecture document for documentation comments, and
the part of property 3 that compares its parsers with the JDK.

| Check                                                                                     | Against                                    | Kind                                  |
| ----------------------------------------------------------------------------------------- | ------------------------------------------ | ------------------------------------- |
| Every byte of a comment is in exactly one piece of its tree, for each parser              | Generated comments                         | Default property test                 |
| The builder refuses a tree that does not cover every byte                                 | Trees built wrongly on purpose             | Default test                          |
| Each rule above, on a hand-written comment                                                | The JDK's recorded answers                 | Default test                          |
| Work is linear: the parser's steps on an input and on the input doubled                   | A count kept by the parser in tests        | Default test                          |
| Nesting at the limit, and one level deeper, on a thread started with a small stack        | Generated comments                         | Default test                          |
| The promises above on any input, for each parser                                          | The fuzz target                            | 30 seconds, and 3 minutes before done |
| The recorded answers are what the JDK gives                                               | The pinned JDK of each version             | Check that is asked for               |
| Every documentation comment of the corpus: its round trip, and its tree against the JDK's | The pinned JDK of each version, the corpus | Check that is asked for               |
| The benchmark of both parsers, as the design document for the benchmarks describes it     | Earlier numbers, read by a person          | Check that is asked for               |

The corpus has no Markdown comment yet, since the form is newer than most Java code. Until it has
one, the Markdown parser is checked against the JDK on hand-written comments only. The check prints
the number of Markdown comments it compared, so that this is seen. Which project gives the corpus
Markdown comments is part of an open question of the design document for the comparison with javac,
which owns the corpus.

## What was consulted

- Ferrocup's product document, architecture document, roadmap and provenance rules.
- The Java Language Specification, section 3.3, for Unicode escapes in a comment.
- The behavior of Eclipse Temurin 27.0.1.1+4, which was run for this document. Its source was not
  read.
  - `java --describe-module` on `jdk.compiler`, `jdk.javadoc` and `jdk.internal.md` gave what each
    exports.
  - `javap` gave the signatures of the public types for documentation comment trees and their
    positions in `com.sun.source.doctree` and `com.sun.source.util`, and of the parser, node and
    source span types in `jdk.internal.md`.
  - A probe written for this document, on the public interface alone, parsed small Java files
    written for this document and printed, for each declaration, the tree of its documentation
    comment with the kind and position of each node. It was run with the usual modules, with
    `--limit-modules jdk.compiler`, and at `--release` 8, 21 and 27. Every observation in the tables
    above comes from those runs.
  - A second probe ran the Markdown parser of `jdk.internal.md`, through `--add-exports`, on a
    Markdown text written for this document and printed each node with its source spans.
  - `javadoc` was run on one file written for this document, and the HTML it wrote for a block
    quote, a numbered list, a pipe table, a heading and an HTML block was read.

- The behavior of seven JDKs, each run as itself for this document: Corretto 1.8.0_502, 17.0.17,
  21.0.11 and 25.0.1, and Temurin 11.0.32, 23.0.2 and 27.0.1.1. Their source was not read. One
  probe, written in the Java of version 8 on the public interface alone, was compiled by each JDK's
  own `javac`. It printed the tree of each documentation comment of one file written for this
  document, and the seven outputs were compared.
- The behavior of JDK 23, 24, 25 and 27 on Markdown comments written or made at random for the
  parser, read on the public interface alone.
- The behavior of the JDK of every version from 8 to 27, the builds that `tools/jdks.txt` names,
  each run as itself on the hand-written comments. Their source was not read.
- The behavior of Temurin 23.0.2, Corretto 25.0.1 and Temurin 27.0.1.1, each run for this document
  by two more probes on three files written for it. The first, on the public interface alone and
  with `--limit-modules jdk.compiler`, wrote the Markdown text of each description with the place of
  each character. The second, with the usual modules and `--add-exports`, parsed those texts with
  the parser of `jdk.internal.md`. It gave 96 source spans on each JDK, and each was the file's own
  text. JDK 23.0.2 read an inline tag inside an indented code block as a tag, where the other two
  left it as Markdown text. On JDK 25.0.1 and 27.0.1.1 the first probe was also run with
  `--add-modules jdk.internal.md` beside the limit, and gave what it gives with the usual modules.

Three texts were not read in full for this document: the JDK's Documentation Comment Specification,
JEP 467 and the CommonMark specification. The JDK 25 pages of the first, and of the guide to
Markdown documentation comments, both link to version 0.31.2 of the CommonMark specification, and
neither names a version in its own words. The parser of traditional comments is written from what
the JDKs were seen to give, and not from the first text: a hand-written comment holds each of its
rules in place of a citation. The maintainer decided it. The parser of Markdown comments is written
from the other two, and each rule cites its section.

## Open questions

None.
