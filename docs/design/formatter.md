# Design: the formatter

This document covers `ferrocup_java_format`, the crate that turns a syntax tree and the formatter's
options into text edits, and the checks that show its result can be trusted. One of those checks is
a crate of its own, `ferrocup_java_format_check`, and this document covers that crate too.
[Milestone 4, Formatter](../roadmap.md#4-formatter) builds it. What the style says (each layout
rule, each option's name, values and default, each departure, and why each rewrite is safe) belongs
to the design document for the formatter's style. Which file is formatted, skipped or reported, and
the `ferr fmt` command, belong to the design document for the engine. Where it disagrees with
[the product document](../product.md) or [the architecture document](../architecture.md), they are
right and this one changes.

## What it is for

The formatter answers one question: given a tree with no syntax error and the options, which edits
lay the file out in the style? It answers for a whole file and for ranges of one. It reads no file,
parses nothing and decides nothing about a path, so it gives the same answer in a test, from the
command line and in an editor.

It must be trusted with source code. So most of this document is about how a mistake in a layout
rule is kept from changing a program: what text the formatter is able to write at all, what it
checks about its own work on every run, and what a separate check compares afterwards.

## Already decided

| Decision                                                                                                                                                                                                                                                                                                                                                                                                                          | Recorded in                                                                                     |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| Formatting keeps the program. It changes layout, and beyond layout it applies only safe rewrites, each of which the style lists                                                                                                                                                                                                                                                                                                   | [The product document](../product.md#the-formatter)                                             |
| The options are the seventeen keys of the `formatter` table of `ferrocup.toml` that the product document lists: the width of an indent, the longest line, the line ending, the twelve rewrites that can be turned off, and the texts of the two comments that turn formatting off and on. Two more rewrites, the special escapes in literals and one variable in a declaration, each get a key when the product document names it | [The product document](../product.md#the-formatter)                                             |
| The formatter writes the line ending the configuration names: a line feed, a carriage return followed by a line feed, or a carriage return. It never works out which one a file uses                                                                                                                                                                                                                                              | The product document, and the architecture document                                             |
| A line terminator written as a Unicode escape stays an escape in the file. One that is half escape and half bytes is replaced whole by the configured line ending                                                                                                                                                                                                                                                                 | The product document, and the architecture document                                             |
| A file with a syntax error is reported and left as it is                                                                                                                                                                                                                                                                                                                                                                          | The product document                                                                            |
| The result depends only on the file, the Java version and the configuration                                                                                                                                                                                                                                                                                                                                                       | The product document                                                                            |
| The style is the Google Java Style Guide's, as google-java-format applies it. The output is tested against google-java-format 2.0.0, which is run and never read. Where the guide and the tool disagree, the maintainer is asked                                                                                                                                                                                                  | The product document                                                                            |
| The formatter reads a tree through `ferrocup_java_syntax` alone, never through the parser                                                                                                                                                                                                                                                                                                                                         | [The architecture document](../architecture.md#the-crates)                                      |
| The tree is lossless, immutable and flat. Every change to a file is an edit to its text: the formatter gives text edits and never builds or changes a tree                                                                                                                                                                                                                                                                        | The architecture document                                                                       |
| A position is a `u32` byte offset. No `unsafe` code. A library crate never panics, prints or exits, and returns typed errors. Only `ferrocup_workspace` touches the file system                                                                                                                                                                                                                                                   | The architecture document                                                                       |
| Code that recurses over nested Java runs on a thread with a large stack, and nesting deeper than a fixed limit is an error of the parser. The size of that stack is one constant, and every thread that such code runs on is started with it                                                                                                                                                                                      | The architecture document                                                                       |
| That constant lives in `ferrocup_java_syntax`, so that the formatter, which may not depend on the parser, can name it                                                                                                                                                                                                                                                                                                             | Decided by the maintainer; recorded in the design document for the syntax tree                  |
| A run of operators of one precedence, a chain of `else if`, and a chain of calls and selections are each one node of the tree, so a long chain is not deep                                                                                                                                                                                                                                                                        | The architecture document                                                                       |
| Property 2: no input makes Ferrocup crash or hang. Property 4: formatting a formatted file changes nothing. Property 5: formatting keeps the program and its comments, apart from the safe rewrites the style lists, and it is checked by parsing the result and comparing the two trees, comments included                                                                                                                       | [The architecture document](../architecture.md#how-correctness-is-shown)                        |
| The check of property 5 is a crate of its own, `ferrocup_java_format_check`, and the formatter does not depend on it. It is above `ferrocup_java_format` in the table of crates, so it may depend on `ferrocup_java_syntax`, `ferrocup_java_parser`, `ferrocup_config` and the crates above them                                                                                                                                  | [The architecture document](../architecture.md#the-crates), and the roadmap                     |
| An outside tool is run and never read, pinned to a version, fetched when a check needs it and never committed. Every known difference is written down. Default tests need no network, no JVM and no fetched files                                                                                                                                                                                                                 | The architecture document                                                                       |
| The tests of a tool Ferrocup competes with are never fetched. Expected output made by running such a tool on an input written for Ferrocup may be committed                                                                                                                                                                                                                                                                       | [The provenance rules](../agents/provenance.md)                                                 |
| A fuzz target is built on `libfuzzer-sys`, lives in the workspace for nightly Rust under `tools/`, arrives in the first change of what it covers, and runs for 30 seconds while a feature is written and 3 minutes before it is called done                                                                                                                                                                                       | [The architecture document](../architecture.md#how-fuzzing-is-done)                             |
| Formatting has a benchmark on a fixed set of inputs. Its numbers are written down, and no threshold is set                                                                                                                                                                                                                                                                                                                        | [The architecture document](../architecture.md#how-speed-is-measured)                           |
| The reference tool is fetched when the comparison is asked for, and run on a JDK that it supports, which need not be one that milestone 2 pins, because the tool runs only on the JDKs it supports                                                                                                                                                                                                                                | Decided by the maintainer; recorded here                                                        |
| `kept`, of `ferrocup_java_format_check`, runs in tests only, until what it costs on the corpus is measured with the benchmarks. If it is then turned on, the engine calls it                                                                                                                                                                                                                                                      | Decided by the maintainer; recorded in the design document for the engine                       |
| `TooLarge` is a report on the file, and not a failure of Ferrocup's own                                                                                                                                                                                                                                                                                                                                                           | Decided by the maintainer; recorded in the design document for the engine                       |
| Each difference from the reference tool on the corpus is tied to a listed departure by hand at first, from the differences the comparison prints. It is automated only if the count stays large                                                                                                                                                                                                                                   | Decided by the maintainer; recorded here                                                        |
| The reference tool's version and the SHA-256 of its file are pinned in a committed file. A small tool of Ferrocup's own in `tools/stable` runs `curl` to fetch the file from the project's release page, and checks the hash with the `sha2` crate. The JDK that runs the reference tool is the newest one it supports, found by running it. google-java-format 2.0.0 does not start on Java 17, and ran on Java 21, 25 and 27    | Decided by the maintainer; recorded here, and named in [the roadmap](../roadmap.md#4-formatter) |
| A reflowed documentation comment is read back before it changes a file. The cost is measured on the corpus, and the reading back goes only if that cost is large                                                                                                                                                                                                                                                                  | Decided by the maintainer; recorded here                                                        |

## Decisions

### The crate takes a tree and gives edits

```rust
pub fn format(tree: &Tree, settings: &FormatterSettings) -> Result<Vec<TextEdit>, FormatError>;

pub fn format_ranges(
    tree: &Tree,
    settings: &FormatterSettings,
    ranges: &[TextRange],
) -> Result<Vec<TextEdit>, FormatError>;

pub fn print_tree(tree: &Tree, settings: &FormatterSettings) -> Result<Printed, FormatError>;

pub enum FormatError {
    /// The tree carries the mark of a syntax error. Nothing is formatted.
    SyntaxError,
    /// The result would have more bytes than a `u32` can count.
    TooLarge,
    /// The formatter's own count of what it wrote did not come out. Nothing is formatted.
    Internal(InternalError),
}
```

`print_tree` gives the formatted text with the printer's record, which `format` makes its edits
from. The tests compare that text with the edits applied.

The names of the types of other crates are those crates' to choose. The edits are in order, do not
overlap, and are offsets into the tree's text. An empty list means the file is formatted already: no
edit replaces text with the same text.

`Internal` means Ferrocup itself is wrong, and never the file. The engine gives it as its result for
a failure of Ferrocup's own, as its design document says. `TooLarge` is not such a failure: the
engine reports it for the file, which is left as it is.

The crate depends on `ferrocup_text`, `ferrocup_java_lexer`, `ferrocup_java_syntax`,
`ferrocup_java_doc`, `ferrocup_java_version` and `ferrocup_config`. It needs these things of them:

- **From `ferrocup_java_lexer`:** the reading of Unicode escapes, to find where a line ends in text
  that is copied.
- **From `ferrocup_java_syntax`:** the generated typed views; whitespace, line terminators and
  comments as tokens; where each comment belongs, and which comment is a declaration's documentation
  comment; whether the tree carries the mark of a syntax error; and the Java version the tree was
  read at.
- **From `ferrocup_java_doc`:** the tree of a documentation comment, whose pieces give their places
  in the comment's text. The formatter hands it the Java version the tree was read at, and a comment
  is read as the JDK of that version reads it.
- **From `ferrocup_text`:** ranges, edits, and the width of text in the unit the style counts a line
  in. The design document for the formatter's style records the unit the maintainer decided, Unicode
  code points, and the design document for `ferrocup_text` offers that count.
- **From `ferrocup_config`:** the type that holds the options, described below.

`ferrocup_java_parser` and `ferrocup_java_format_check` are dependencies of the crate's tests only.

**Why:** edits are the one form the architecture document gives every change, and the engine and an
editor both want them. A whole new text would have to be compared with the old to find what changed.
The formatter does not parse because a reader of the tree never depends on the parser, and because
the engine has the tree and its diagnostics already. The formatter refuses a tree that carries the
mark of a syntax error itself, as well as the engine, so that no caller can lay out code that was
not read. The mark does not cover every error of the parser: a construct newer than the Java
version, and an error the parser finds on the finished tree, leave none, as the design document for
the syntax tree says. For those the formatter relies on its caller. The engine decides on the errors
the parser returned, never on the mark alone, and calls the formatter only when there are none.

### The options are defined once, in `ferrocup_config`

`ferrocup_config` owns the `formatter` table. It defines the type that holds the options, reads each
key, reports each mistake with its place, and holds each default, which is what `ferr config`
prints. `ferrocup_java_format` depends on `ferrocup_config` and takes that type:

```rust
// In ferrocup_config. The field names are internal: the keys are the style's to name.
pub struct FormatterSettings {
    pub indent_width: u8,
    pub line_width: u16,
    pub line_ending: LineEnding,
    pub sort_imports: bool,
    pub remove_unused_imports: bool,
    pub reorder_modifiers: bool,
    pub reflow_strings: bool,
    pub format_doc_comments: bool,
    pub remove_redundant_semicolons: bool,
    pub remove_empty_annotation_parentheses: bool,
    pub remove_lambda_parameter_parentheses: bool,
    pub sort_module_directives: bool,
    pub add_braces: bool,
    pub uppercase_long_suffix: bool,
    pub sort_doc_tags: bool,
    pub off_marker: String,
    pub on_marker: String,
}
```

The formatter reads no TOML and never sees the name of a key. It works for every value the type can
hold, so which values a key accepts is decided where the key is read.

**Why:** the architecture document's table puts `ferrocup_config` above this crate, so this crate
may depend on it and not the other way round. With one definition, the keys, the defaults that
`ferr config` prints and the values the formatter reads cannot drift apart.

Two alternatives were considered. The formatter could define its own type, with the engine turning
one into the other. That keeps the formatter free of the configuration crate, but leaves two lists
of options and two sets of defaults to keep equal, since the formatter's tests need defaults too. Or
the list in `ferrocup_config` could be generated from a description kept beside the formatter. That
is more machinery than these keys earn. Two more `bool` fields join the settings, for the special
escapes in literals and for one variable in a declaration, when the product document names their
keys.

### One pass, in five steps

1. **Find the regions** where formatting is turned off, in one walk of the comments.
2. **Plan the rewrites** that are decided from the input alone: which imports stay and in what
   order, and the parsed form of each documentation comment and string that will be reflowed.
3. **Build the document** with the rules, from the root of the tree.
4. **Print** the document to text, deciding where lines break.
5. **Make the edits** from the record the printer kept.

**Why:** every rewrite is decided from the input before anything is laid out, so the document holds
the rewrites and the layout together. A second run on the result plans the same rewrites and builds
the same document, which is what property 4 asks. A formatter that laid out first and rewrote
afterwards would have to lay out again.

### The document is a flat list of elements

The form a layout is described in is the group-and-line model of Wadler's paper "A prettier
printer". A document is one array of elements. A container is a start element and an end element, so
building a document, printing it and dropping it never recurse.

| Element                                    | Prints as                                                                                                            |
| ------------------------------------------ | -------------------------------------------------------------------------------------------------------------------- |
| Token                                      | A token's text, taken from the tree by the token's index                                                             |
| Copied text                                | A span of the tree's text that is placed and not laid out                                                            |
| Made text                                  | Text that is not in the input. It exists only inside a rewrite                                                       |
| Filled text                                | A documentation comment or a string, filled by the printer at the column it lands on                                 |
| Space                                      | One space, or nothing at the start of a line                                                                         |
| Line                                       | A space when its group is flat, a line break when the group is broken                                                |
| Soft line                                  | Nothing when flat, a line break when broken                                                                          |
| Hard line                                  | A line break. The groups around it cannot be flat                                                                    |
| Blank line                                 | A line break and an empty line. The groups around it cannot be flat                                                  |
| Empty line if a group is broken            | A line break. An empty line as well when a group is broken that is before it, or after it with only comments between |
| Group, to its end                          | Its contents, flat if they fit on the rest of the line, otherwise broken                                             |
| Indent, to its end                         | Its contents, with the lines that start inside it indented by one step of its kind                                   |
| Group that breaks with another, to its end | The same as a group, and broken when a group that started before it is. Inside a flat group it is flat               |
| Indent if a group is broken, to its end    | Its contents, with the lines that start inside it at a continuation when a group that started before it is broken    |
| Fill, to its end                           | Items and separators. A separator breaks only when the next item does not fit                                        |
| Rows, to their end                         | Rows of arrays, each in a group, on lines of their own. All of the groups are broken when one does not fit or breaks |
| What hangs from a line, to its end         | The last item of a group, which can go on over more lines while the group is flat                                    |
| Rewrite, to its end                        | Its contents. It names its kind and the span of the input it replaces                                                |

An indent names a kind, such as the inside of a block or the rest of a broken line, and never a
number of columns. The printer turns a kind into columns from the width of an indent, as the style
says.

Line elements that meet are merged: two hard lines print one line break, and a hard line beside a
blank line prints the blank line. So each rule asks for a break where it needs one, without counting
what the rules around it asked for.

A line or a soft line directly in a fill, or in an indent or a rewrite in it, is one of its
separators. The item after a separator reaches to the next one, or to the first break in it that is
always made. What follows the fill counts toward its last item, because it is on that line.

What hangs from the line of a group is there for a lambda that is the only argument of a call. The
group stays flat when it fits up to the end of the lambda's first line, and then the `(` and the
start of the lambda are on one line. That a break which is always made comes after that line breaks
only the groups further out. For a lambda that gives an expression, the group stays flat also when
the lambda fits neither after the `(` nor on a line of its own. The lines after the first are
indented from the line that the lambda starts on, or as the other arguments of the call would be,
but by no more than a continuation from that line. The rule says which.

Further elements are added only when a rule of the style cannot be said with these, and each is
written into this table with the rule that needs it. The group that breaks with another is there for
a clause of a header, which breaks when the clause before it took more than one line. The indent
that depends on a group is there for what follows a name that went to a line of its own. The empty
line that depends on a group is there for a field that does not fit on the line of its annotations.
The printer looks ahead for one whose group comes later, over nothing but comments. The rows are
there for an array of arrays, whose rows are all split when one is. The break between two rows
leaves them flat, and the widest one is known before the first is printed. A comment of several
lines in one splits them, because its last line is not measured before it is printed. One more is
expected: a container that keeps the forced breaks inside it from breaking the groups around it, for
a block that hangs from the end of a line.

**Why:** the model gives the choices the style needs from a few parts: the outermost group breaks
first, a forced break breaks everything around it, and a group is measured with what follows it on
its line. A flat array is how the architecture document builds the tree, for the same reason: deep
nesting cannot overflow the stack in a loop.

### The document can only hold text that is safe to write

Text that is not whitespace reaches the output from three places, and each is limited by the types
the builder accepts.

- **A token** is named by its index, and the printer copies its text from the tree. A rule cannot
  alter it.
- **Copied text** is a span of the tree's text.
- **Made text** can be appended only through a value that the rewrite modules alone can make, and
  only inside the container of a rewrite that makes text.

So outside a rewrite, the tokens of the output are the tokens of the input. The builder also counts.
Every token goes through one helper, which holds the index of the next token it expects. A token
that arrives out of order, twice or not at all sets a mark, and so does a token left over at the
end. Whitespace that the layout replaces is no such token, and a rule that names it sets the mark
too. A rewrite names the shape of the tokens it is for, such as one semicolon, and one that is
started of any others sets the mark. What only the tree can tell is left to the rule and to `kept`:
that a semicolon is redundant, and that what gets braces is one statement. A kind whose tokens are
whole declarations or directives, or the parts of a chain, comes with the change that builds it,
because the count then has to know which tokens move together. Inside a rewrite, the helper allows
what that kind of rewrite allows, and moves to the end of the rewrite's span when the container
ends. A marked document is never printed: `format` returns `Internal`.

**Why:** this is the first of three guards that run on every file. `kept`, the check of property 5,
runs in tests alone. It costs one comparison for each token. It turns the commonest mistakes in a
rule, a token dropped or a child visited twice, into a file that is left as it is, where it would
have been a file with code missing. It is an error and not a debug assertion, because a release
build leaves a debug assertion out, and a release build must not write the file either.

### The printer decides each group once

The printer is one loop over the elements, with a stack of the open containers. A group that holds a
forced break is broken. Any other group is flat when its flat width, plus the width of what follows
it up to the next place a line can break, fits in what is left of the line. Inside a flat group,
every group is flat.

Both widths are worked out while the document is built: each open group adds up what is appended to
it, and one backward pass at the end adds the width that follows. So deciding a group is a lookup,
and printing is linear in the number of elements and the size of the output.

- **Width** is counted in the unit the style names, once for each token. A Unicode escape counts as
  the characters written in the file.
- **Indentation** is written when the first text of a line is written, so the printer never writes
  whitespace before a line ending, but for the one space that the last rule below asks for.
- **Line endings** are the one the options name, for every line break the printer writes.
- **The printer never fails** but for a result that is `TooLarge`. A line goes over the longest line
  when nothing in its groups lets it break.

The printer keeps three rules of its own, whatever the layout rules asked for:

- **Text never follows a line comment on its line.** If a rule appends text after one with no line
  break, the printer writes the line break.
- **Two pieces of text never run together into other tokens.** When two pieces are written side by
  side that were not side by side in the input, and the last character of one and the first of the
  other could be read together, such as two `-`, or a keyword and a name, the printer writes a space
  between them. The test is a small table of characters. Where it cannot tell, as beside a Unicode
  escape, it errs toward the space. Two `>` are not in it: the lexer gives each as a token of its
  own, and two that stand apart in Java only end two lists of type arguments. A space there would
  come from the spacing of the input, and no rule could take it away. Two pieces of whitespace
  written as escapes get a line break between them, if they were apart in the file.
- **Two line terminators never become one.** A carriage return and the line feed after it are one
  terminator, also when either is a Unicode escape (section 3.4 of the Java Language Specification).
  Where the printer would write a line feed right after an escaped carriage return, or an escaped
  line feed right after a carriage return, it writes a space between them. That holds inside copied
  text too, where the space ends or starts a line of a comment or of a text block. In a text block
  it is on a line that is otherwise blank, so the value stays the same (section 3.10.6). Without the
  space, the escape would be half of a line ending the next time, and be replaced with it.

**Why these three:** they are the second guard. A line break or a space between two tokens cannot
change a program, while leaving one out can. Such a mistake would pass the count above, because
every token is still there. In two places whitespace makes a program that is none, and there a rule
has to keep the tokens together. One is a `non-sealed`, which is three tokens: the builder sets the
mark when anything is between them. The other is an operator such as `>>`, whose `>` are tokens of
their own. No token says whether they are one operator, so that mistake is left to `kept`.

### Rules are organized by area of the language

A rule is a function for one kind of node. It reads the node through its typed view and appends the
node's tokens, its children and the whitespace between them. The rules live in modules by area: the
file, with its package declaration, its imports and the declarations of a module; type declarations;
members; annotations and modifiers; types and lists; blocks and local variables; control flow;
`switch` and `try`; operators; calls and chains; and the remaining expressions. What more than one
area lays out, such as a list between brackets or a comment, is in a module they share.

- **The match over the kinds of node is exhaustive.** A kind added to the grammar description does
  not compile until it has a rule or is named in the list of kinds that are copied.
- **A kind that is copied** is written as it stands in the input, as copied text. So the formatter
  gives a whole, safe result for every tree before every rule exists, and the checks below run on
  whole files from the first rule on.
- **A rule keeps no state.** What a rule needs from elsewhere in the file is held by the formatter
  of that file, which is what a rule adds its tokens to. It holds the builder.
- **A rule may judge by spelling.** The formatter has no types, so where the style tells a type from
  a variable by how a name is written, the rule does too, and the style records it.
- **Blank lines.** The tree does not say how many lines lie between two tokens. The formatter counts
  the line terminator tokens there that are written out, as the design document for the lexer
  defines that, leaving out the escaped ones, and the style says where that count is kept.

**Why:** one rule for one kind keeps a rule small enough to check against the style by reading it,
and the layout can be built and checked one area at a time, as the roadmap asks.

### Comments are laid out by the token helper

The helper that appends a token also appends the comments that belong before it and the comments
that trail it, in the order they have in the file. No rule appends a comment. A rule may only ask
for the comments before a token to be placed early, inside an indent the rule has opened.

- **Layout never moves a comment across a token.** A rewrite may, as the table of rewrites below
  says: a comment moves with its import or with its module directive, and the keywords of a run of
  modifiers change places around a comment.
- **Where a comment goes follows where it belongs:** before its construct, after it, or inside its
  brackets, as `ferrocup_java_syntax` classifies it.
- **Whether a comment has a line of its own** is taken from the input: the line endings before and
  after it there become a space, a line break or a blank line, merged with what the rules ask for.
  They are counted in the file's bytes, so only a line terminator token that is written out is among
  them. Those on the two sides of an escape do not add up: the most on one side counts. The printer
  writes the escape at the end of the line before, with the breaks after it, so a file that is
  formatted has them all on one side and is laid out the same again.
- **A line comment ends its line.** The line break after it is owed, and is paid before the next
  text, after any containers that end at the comment. So it breaks the groups that hold the comment,
  and not the ones that end before it.
- **A comment's text is kept.** A block comment that spans lines is copied with its later lines
  moved to its new column. What else the style changes in a comment is a rewrite that the style
  lists.

**Why:** comments are part of what property 5 keeps. With one place that writes them, each comment
is written once, and its order among the tokens is the file's.

### Text that is copied

Some text is placed and not laid out: a block comment that spans lines, a text block, a region where
formatting is off, and a kind of node with no rule. Its first line counts toward the line it starts
on, and its last line sets the column after it. The line breaks in it break the groups around it,
but for those in a comment or a region, which is laid out as if it were on one line. What follows
such text on its line fits only if it would also fit there, because the widths of the groups are
counted so.

- **Line terminators inside copied text become the line ending the options name.** This cannot
  change a program. In a text block, section 3.10.6 of the Java Language Specification turns every
  line terminator into a line feed before the string's value is worked out, and compiling one text
  block with each of the three line endings gave the same class file. Elsewhere, a line terminator
  in copied text lies inside a comment or between two tokens. The ones replaced are those that are
  written out, by the test the design document for the lexer gives: a carriage return or a line feed
  is a byte of the file. An escaped one is kept as it is.
- **A text block's lines are moved only as a rewrite.** Its content and its closing delimiter are
  copied where the style leaves them, because the value of the string depends on their indentation.
  Otherwise the printer writes each line at the indentation of the line that the block starts on,
  which only it knows. That is a rewrite beyond layout, with an entry in the style and an allowance
  in the check of property 5, both below.
- **Whitespace written as a Unicode escape is text, not layout.** A whitespace token that holds a
  Unicode escape, or a line terminator token that is escaped as the design document for the lexer
  defines that, is written where it stands, straight after the text before it, and the layout's own
  whitespace is written around it as if it were not there. Breaks before and after one that starts a
  line are merged, and the first text of a file is at the start of its line. Plain whitespace at
  either end of such a token is layout. It takes part in no decision about layout. An escaped line
  terminator still ends a line comment, as the lexer has read it, and the printer's line break
  follows it. Any other escape after a line comment is written after that break, because it would be
  read as more of the comment. From Java 23 on, `///` lines with an escape between them are copied
  with all that is between them.
- **A Ctrl-Z that ends the file is layout,** also when it is written as an escape. It is ignored
  when it is the last character of a file and is an error anywhere else (section 3.5 of the Java
  Language Specification), and the line ending that the printer writes would come after it.
- **A line terminator that is half escape and half bytes is layout.** The lexer calls such a token
  written out, so it is a line break like any other. Where the printer writes a line break there, it
  writes the line ending the options name, and the escaped half goes with the rest of the token. The
  check of property 5 leaves every written-out line terminator out of its lists, so it allows this.

### A region where formatting is off

The style says which comments turn formatting off and on, and the settings carry the text of each.
The mechanism is this. A region runs from the start of the comment that turns formatting off to the
end of the comment that turns it on, or to the end of the file. When the token helper reaches the
first token of a region, it appends the whole region as one piece of copied text, and until the
region ends, tokens and comments append nothing.

- **The whitespace before the region is the formatter's.** The comment that opens it is placed like
  any other comment, so that a region is indented as its surroundings are.
- **Its line terminators become the line ending the options name,** as those of all copied text do.
  The maintainer decided this, as the style records, and every other byte of the region is kept. As
  in other copied text, a space is written where a carriage return and a line feed of two
  terminators would otherwise be one, which needs a Unicode escape for one of them.
- **No rewrite reaches into a region.** A list of modifiers, a chain of strings or a documentation
  comment that a region touches is not rewritten, and the import section is not rewritten when a
  region or one of its comments lies inside it, or between it and the package declaration. A sort
  could otherwise carry the comment that closes a region above the one that opens it.
- **A region counts as text on one line that is as wide as its first,** as a comment of several
  lines does. Its other lines break no group around it. That first line holds the comment that opens
  the region, and is the same in a second run, wherever the groups around it start.
- **What comes after a region is laid out as after the comment that closes it.** The line breaks
  after that comment stay as they do after any other. A text block at the left margin starts a line
  there, so the break before one counts as one of the file, also when the file does not have it. A
  region that goes to the end of the file holds the whitespace there too, and the printer adds no
  line ending after it.
- **A list that a region touches is not read for its rows.** The columns of what is in the region
  are those of the file, and those of what is outside it are new.

**Why copy and not skip:** the rules around a region still run, so the code after it is laid out as
if the region were one token.

### Each rewrite beyond layout is one module and one allowance, and most have an option

The style lists the rewrites and says why each is safe. This document says how each is carried and
held to what the style allows. Every rewrite has the same four parts, apart from the two that only
change whitespace inside copied text, which the printer makes as it copies:

- **A plan,** made from the input before anything is laid out.
- **A rewrite container** in the document, with its kind and the span it replaces.
- **A reason to leave it out.** When the option is off, or the plan cannot show that the rewrite is
  safe on this input, the construct is laid out from its own tokens like any other code. A reflowed
  documentation comment is left out after it is printed: see "A reflowed documentation comment is
  read back" below.
- **An allowance** in the check of property 5, written from the style's entry and not from the
  rewrite's code.

| Rewrite                                              | In the document                                                                                                                                                                                                                                                                         | Left out when                                                                                                                                                                                                                                                                                                   | What the check allows                                                                                                                                                                  |
| ---------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Sorting imports                                      | The import section is one rewrite. Its import declarations are appended in the new order, each with the comments the style says move with it                                                                                                                                            | A region or one of its comments lies in the section, or something else that goes with no import, as the style says. No other comment stops the sort, but for a documentation comment that would then document something else. At Java 8, an import that is of a member of a type can stop it, as the style says | The same import declarations in any order, and every comment of the section still there once                                                                                           |
| Removing unused imports                              | Each removed import is a rewrite of its own, which appends only the comments in it. It lies in the rewrite of the section when the imports are sorted                                                                                                                                   | The style's entry does not cover the import, a documentation comment would then document something else, or the section is left as written                                                                                                                                                                      | An import that is gone must be one that the check's own reading of the result shows the style lets go                                                                                  |
| Reordering modifiers                                 | A run of keyword modifiers is one rewrite, with its keywords appended in the style's order and each comment among them left in its place                                                                                                                                                | A region touches the list of modifiers, or javac's parser would not read them in each order, as the style says                                                                                                                                                                                                  | Each run as it was or in the style's order, with each comment at the same place among them                                                                                             |
| Reflowing long strings                               | A run of string literals next to each other in a chain of `+`, or one alone, is one rewrite, holding filled text. The printer writes the pieces as made text when one of the literals does not fit                                                                                      | A comment lies between the literals, or a literal holds something the style does not split                                                                                                                                                                                                                      | Neighbouring string literals in a chain of `+` count as one literal, compared element by element                                                                                       |
| Formatting documentation comments                    | The comment is one piece of filled text, also one of several `///` lines                                                                                                                                                                                                                | The comment's parse reports a problem that the style says stops reflow, or the reflowed comment would change the file and does not read back the same                                                                                                                                                           | The comment's content, as the style defines it, is the same                                                                                                                            |
| Removing a redundant semicolon                       | The `;` is one rewrite that appends nothing                                                                                                                                                                                                                                             | The place is one the style keeps, such as an empty statement that is the whole body of an `if`, a loop or a label, or the only statement of a `switch` group, or a documentation comment would then document something else                                                                                     | A `;` that is gone must be one that the check's own reading of the input shows the style lets go                                                                                       |
| Removing an annotation's empty parentheses           | The `(` and the `)` are one rewrite that appends nothing                                                                                                                                                                                                                                | A comment, or an escape of whitespace, lies between them or before the `(`                                                                                                                                                                                                                                      | Empty parentheses that are gone must be ones that the check's own reading of the input shows the style lets go                                                                         |
| Removing the parentheses around one lambda parameter | The `(` and the `)` are one rewrite that appends neither                                                                                                                                                                                                                                | The parameter has a type or a modifier, a comment or an escape of whitespace lies inside the parentheses, or a region touches them                                                                                                                                                                              | The parentheses are gone from around the one name before the arrow of a lambda, with nothing else between them                                                                         |
| Moving the content of a text block                   | The text block is one rewrite, with the same leading whitespace replaced on every line that counts and on the closing delimiter's line, and a `\` appended to the last line of content when the closing delimiter is moved off it, after the whitespace that ended that line is removed | The lines that count do not all start with the whitespace of the one that has the least, or it has a Unicode escape in one of the places that the style names. It has no option                                                                                                                                 | The text block has the same value, worked out as section 3.10.6 of the Java Language Specification gives it                                                                            |
| Writing special escapes                              | The literal is one rewrite that appends its token with other text                                                                                                                                                                                                                       | The literal is a text block. An escape that gives a backslash, the literal's own quote or a space is left as written, and so is every part of an escape sequence                                                                                                                                                | A string literal and a character literal compare by value                                                                                                                              |
| Sorting a module's directives                        | The directives are one rewrite, appended in the guide's order, each with its comments                                                                                                                                                                                                   | A region touches the directives, or an escape of whitespace is in the body                                                                                                                                                                                                                                      | The same directives, each with its comments, in the guide's order                                                                                                                      |
| Adding braces                                        | The body is one rewrite that appends `{`, the body and `}`                                                                                                                                                                                                                              | The body is a block already, or an `if` straight after `else`, or a region touches it or a comment that would go with it, or it is the body of a `do` and can introduce a pattern variable                                                                                                                      | A body that is in a block of the result alone, with the comments the style says and no other, is put in one before the two are compared, and an empty statement becomes an empty block |
| Splitting declarations                               | The declaration is one rewrite that appends one declaration for each variable, and brackets after a name are appended after the type                                                                                                                                                    | It is the header of a `for`, has a documentation comment, has a comment among its variables, or has an annotation on a dimension                                                                                                                                                                                | A declaration of several variables compares as the declarations of each, and brackets after a name as brackets on the type                                                             |
| Writing the uppercase `L`                            | The literal is one rewrite that appends its token with the other suffix                                                                                                                                                                                                                 | A region touches it                                                                                                                                                                                                                                                                                             | A `long` literal may get the suffix `L`                                                                                                                                                |
| Sorting block tags                                   | It is part of the reflow of the comment                                                                                                                                                                                                                                                 | The comment is only re-indented                                                                                                                                                                                                                                                                                 | The same block tags, in the order of the style or as they were                                                                                                                         |
| Writing the configured line ending                   | Copied text is written with each written-out line terminator inside it replaced. It needs no container, because the printer writes every line break                                                                                                                                     | Never. It has no option                                                                                                                                                                                                                                                                                         | A comment compares line by line, and a text block by its value                                                                                                                         |
| Re-indenting a comment                               | A block comment that spans lines is copied text, with its later lines moved to its new column and the whitespace that ended a line left off. It needs no container                                                                                                                      | Never. It has no option                                                                                                                                                                                                                                                                                         | A comment compares without the whitespace that ends a line, and with its later lines moved together. Two spaces that end a line of a `///` comment have to stay                        |
| Putting a space after `//`                           | The comment is one rewrite that appends its `//`, a space and the rest of its text                                                                                                                                                                                                      | Text does not follow the `//` directly, the comment is a marker, or the style leaves that comment without a space. It has no option                                                                                                                                                                             | A line comment that the style puts a space in compares as if it had it. Any other has to be as it was                                                                                  |
| Cutting a long `//` comment                          | Not in the document: the printer knows the column, and writes the comment as several in its place                                                                                                                                                                                       | It is after code on its line, starts with `///`, or a part would be a marker. It has no option                                                                                                                                                                                                                  | Comments on lines of their own that follow one another, each further one starting with `// `, compare as one, when that one does not fit where the first starts                        |
| Writing `/* name= */`                                | The comment is one rewrite that appends it as the style writes it                                                                                                                                                                                                                       | The comment holds more than a name and `=`, or is written so already. It has no option                                                                                                                                                                                                                          | A block comment that holds a name and `=` compares as if it were written so                                                                                                            |

Some of these need more said.

- **Modifiers.** A run is keyword modifiers with only whitespace or comments between them. An
  annotation ends a run and stays where it is. A comment inside a run keeps its place, and the
  keywords change places around it, as the style says. So a comment before the first keyword stays
  before it. The allowance sorts the keywords of a run and leaves its comments where they are.
- **Strings.** A string literal is split only between two of its elements, where an element is one
  character or one escape sequence as it is written (section 3.10.5 of the Java Language
  Specification). Neighbouring literals are joined only when they are operands of the same chain of
  `+`, with nothing but whitespace and the `+` between them. A chain of string literals joined by
  `+` is a constant expression with the same value as the one literal (sections 15.18.1 and 15.29).
  Compiling a class with whole literals and with split ones, in a field, an annotation, a `case`
  label, an `==` and a chain with a variable, gave the same class file. In a longer chain with
  variables, javac can put the same characters into other constants. A literal that is the operand
  of anything that binds tighter than `+`, such as a cast or a method call on it, is not split,
  because the `+` would take one piece and leave the other behind. The check refuses such a split as
  well, because the pieces are then not neighbours in one chain.
- **Filled text is laid out by the printer.** Where a documentation comment or a string breaks
  depends on the column it starts at, which only the printer knows. The plan does everything that
  does not depend on the column: it cuts the text into words, places where a break is allowed, and
  runs that are copied. The printer fills greedily, breaking only where the next word does not fit.
  Greedy filling is linear, and filling its own result gives the same lines.
- **A file is laid out again when joined strings take less room.** The widths of the groups around a
  chain of strings are those of its literals as they are written. Cut again, the literals can take
  less room on one line, when several became one, and then fit where they did not. So the printer
  says which strings take less, and the file is laid out once more with their new pieces in the
  place of the literals. In almost every file none do. Each further time, some strings take less
  than the time before, and the eighth result is given whatever it is.
- **A reflowed documentation comment is read back before it changes a file.** The printer fills the
  comment at its column. If that is what the file has, nothing changes and nothing more is done.
  Otherwise the layout is tried: it is filled at two columns, the first and one so far in that each
  word has a line, each result is parsed with `ferrocup_java_doc` (from a copy that has less indent
  where more would be read the same), and its content is compared with the original's, as the style
  defines a comment's content. Where the block tags were sorted, the comparison allows the order the
  style gives and no other. It also counts the lines that start with `@deprecated`, by the style's
  rule of lines, which must be as many as before. The comparison is the formatter's own code.
  `ferrocup_java_format_check` compares the same content with code of its own, and the formatter
  uses none of it. If either result differs, the file is formatted again, with the comment only
  moved to its column, like any block comment. Joining the lines of a comment can change how it
  reads in ways no rule names, most of all in a Markdown comment, where the start of a line decides
  what the line is. This is the third guard. A mistake in the comparison can only leave a comment
  unreflowed.
- **The printer never breaks before a word that must not start a line.** Reading back at two columns
  does not by itself stand for the column the printer fills at: a fill at another column can put a
  word at the start of a line where neither trial did. So the plan marks each word that would be
  read as something else at the start of a line, such as one that would begin a block tag or a
  Markdown block there, and the printer never breaks before a marked word. The maintainer decided
  this.
- **Each rewrite is compiled before and after.** For each rewrite, a few Java files written for
  Ferrocup are compiled as they are and as the formatter leaves them, by the JDK of each compared
  version at which they are valid, with no debugging information, since line numbers change with
  layout. The class files must be the same, but for a case that the style writes down. This checks
  the allowance itself, which `kept` takes on trust. Each program is compiled as written, with the
  layout alone, with the one rewrite, and with every rewrite of the check's list, and each time with
  the files in both orders when there are several, because what javac 8 makes of imports can depend
  on it. A program that Ferrocup refuses at a version must be refused by that javac too. The change
  that builds a rewrite adds its option to the check's list. A default test fails when an option of
  the list has no program, and when a rewrite leaves a program of its own as it is at every version.
  The compiling needs JDKs, so it is asked for, with `just compile-rewrites`. The programs and the
  JDKs run side by side, on half of the machine's threads, and a second run waits for the first.

  What javac gave is kept in `target/tmp/compile-kept` and used by the next run, because most
  programs and what the formatter makes of them stay the same. A refusal is kept only when all that
  javac says is about the files, and not when javac could not start or write. A result is used only
  when everything it depends on is the same: the build of the JDK and its folder, the arguments, and
  the path and the text of each file, in their order. All of that is stored beside the result and
  compared, so two inputs with the same hash are not mixed up. The class files are compared on each
  run, whether they are kept or new. `just compile-rewrites afresh` compiles everything again, and
  so does a clean build folder, as in the workflow.

### Edits are made from the printer's record

When it writes a token, a piece of copied text or a rewrite, the printer records the span of the
input the piece came from and the range of the output it went to. The pieces are in the order of the
input, because only a rewrite reorders and a rewrite is one piece. The edits come from one walk of
the record:

- **A gap** is the whitespace between two neighbouring pieces. Whitespace that ended a line comment
  is in the gap after it. Where the output's gap differs from the input's, that is one edit, without
  the bytes the two share at either end.
- **A piece whose text changed** is one edit over its whole span: a moved block comment, copied text
  whose line endings changed, or a rewrite. A rewrite is never split, so no list of edits holds half
  of one.

That is what "minimal" means here: no edit touches a token or a comment that does not change, and no
edit replaces text with the same text. It is not the shortest possible list. A record that is not in
order, does not fit the text, or leaves out text of it that is not layout is `Internal`.

**Why:** the edits fall out of what the printer knows, with no comparison of two texts. A general
comparison of the old text and the new could pair the wrong lines and move a cursor or a marker in
an editor for no reason. The edits applied to the input must give the printer's text, and the checks
below compare the two.

### A range is formatted by formatting the file and keeping some edits

`format_ranges` builds and prints the whole document, makes the edits, and keeps those that belong
to the ranges.

- **A range is widened to units.** A unit is a statement, a member, an import, the package
  declaration or a directive of a module, with the comments that lead it. A statement or declaration
  that holds a block is cut into the runs of its own tokens around the block, such as the header up
  to its `{`, and the statements inside are units of their own. So are the labels of a `switch`, and
  the constants of an enum that has each on a line. What an expression holds, such as the body of a
  lambda, is a part of its statement. A range that touches only whitespace gives no edits.
- **A unit starts where a line starts,** in the file and in the output. What is on one line of the
  file is one unit, and so are two around a place inside a rewrite. Where a line breaks says how
  comments and rows are laid out, so a new break before what the range does not touch would change
  what that becomes when the whole file is formatted.
- **Some units go together** for the same reason. A comment that gets a line of its own leads what
  follows the next time, so what follows is a part of its unit. In a list of fields that each have a
  documentation comment after them on their line, that makes the whole list one unit. The same holds
  for the comments that a removed semicolon or import was between. Semicolons next to each other are
  one unit, because which of them go is one change. Those beside the imports go with the imports,
  because an empty line or a comment between them says which imports are sorted. A comment on the
  first line of the output leads what follows too, but no unit can start there after what is left
  out, so both go with what is before them. So the comments that start a file are one unit with what
  follows them.
- **The edits kept** are those inside the widened range, the gap before it, which holds the
  indentation of its first line, and the line breaks of the gap after it.
- **A rewrite is kept only when its whole span is inside the widened range.** The import section is
  one unit when it would be rewritten, so a range that touches an import takes the whole rewrite.
- **Several ranges** keep the edits of the union of their widened ranges, each edit once.
- **A tree with a syntax error is refused,** wherever the error is. The product document's rule has
  no exception for a range.

google-java-format 2.0.0, run on ranges of lines of inputs written for this document, widens them
the same way. A line inside a statement gave the whole statement, also when the line was inside a
lambda or an anonymous class. A line that holds only the header of a block gave the header, and the
text of the statements inside was left. It differs in two things. Whatever the range, it sorts the
imports of the whole file and removes the unused ones. And it changes the indentation of lines
outside the range: in a class with an indentation of four spaces, a range of one field gave every
member and statement of the file the indentation of the style, with the rest of their lines as it
was. Ferrocup does neither, by the rules above. The style lists that as a departure, which the
maintainer decided.

**Why:** a statement broken across lines in part can leave the rest over the longest line, so a
whole unit is the least that can be laid out. Formatting the whole file costs what `ferr fmt` costs
for that file, and it keeps one path through the rules. It also gives the property the checks hold a
range to: formatting a range and then the whole file gives what formatting the whole file gives.

### Deep nesting and linear work

- **The rules recurse** over nested constructs, to the depth the parser's limit allows, so `format`
  is called on a thread that was started with `STACK_SIZE` bytes of stack. That is the one constant
  the architecture document asks for, and it lives in `ferrocup_java_syntax`. Giving `format` that
  thread is the caller's part: the formatter starts no thread.
- **Nothing else recurses.** The builder, the printer, the making of edits and the check of property
  5 are loops over flat arrays.
- **A chain is a loop.** A run of operators of one precedence, a chain of `else if`, and a chain of
  calls and selections are each one node of the tree. The rule for such a node walks its children in
  a loop, so a long chain is not deep in the formatter either.
- **The output can be much larger than the input,** because indentation grows with depth. It also
  grows along a chain of creations such as `a.new B().c.new D()`, where google-java-format indents
  so. A result of more bytes than a `u32` can count is `TooLarge`. The lines of a documentation
  comment are indented by 48 columns at most, and one that would need more is only re-indented. The
  design document for the style says why.

### `ferrocup_java_format_check` compares two trees

```rust
pub fn kept(before: &Tree, after: &Tree, settings: &FormatterSettings) -> Result<(), Difference>;
```

The check of property 5 is the crate `ferrocup_java_format_check`. No other design document covers
it, so its design is here. A change to it is a high-risk change, as the maintainer decided, because
a mistake in it lets a changed program through. It takes the tree of the input and the tree of the
result, and its caller parses the result. It depends on `ferrocup_text`, `ferrocup_java_lexer`,
`ferrocup_java_syntax`, `ferrocup_java_doc`, `ferrocup_java_version` and `ferrocup_config`. It needs
the lexer for the reading of Unicode escapes alone.

Neither crate uses the other. The check is above the formatter in the architecture document's table,
so it cannot depend on the formatter, and the formatter does not depend on the check. That boundary
stands where a test of the check's source would have stood: the compiler holds that the check shares
no code with the formatter. What the two share is what lies above both in the table: the tree, the
documentation comment parsers and the settings.

It works in three steps:

1. **The result must be sound.** A syntax error in `after` is a difference, and so is one in
   `before`, whose tree could be that of another program. `kept` sees the ones that a tree marks.
   The parser's list has the rest, and the caller, which has that list, takes any other error there
   for a difference too. Two trees that were read as two Java versions are a difference as well.
   There is one exception. A rewrite is made even where it nests the result deeper than the parser
   reads, as the maintainer decided. When `after` has the error for that, `kept` cannot compare the
   two, and says so with an answer of its own, `TooDeep`, which is neither yes nor a difference. It
   tells that error by the trees: the parser puts the rest of the file in one error node, on a level
   that it lets nothing else reach, so that node is deeper than any of `before`. Another error can
   look the same, so the caller confirms it from the parser's list. A test accepts that answer only
   for an input written to give it. The fuzz target skips it, and the check over the corpus counts
   it as a failure.
2. **Each tree is reduced to a list,** in the order of the file: every node with its kind and the
   number of entries beneath it, every token with its kind and text, and every comment. Whitespace
   is left out, and so is every line terminator token that is written out, as the design document
   for the lexer defines that, even one that is half escape. A whitespace token that holds a Unicode
   escape is kept, without the plain whitespace at either end of it, and so is an escaped line
   terminator token. A Ctrl-Z that ends the file is left out, however it is written. Comparing nodes
   as well as tokens catches tokens that are read another way. A shift that the result's layout
   pulled apart is a syntax error of the result.
3. **The allowances are applied to both lists by the same functions, and the lists are compared.**
   An allowance rewrites a list into a normal form: each run of modifiers sorted with its comments
   left in place, each chain of neighbouring string literals made one, the import declarations
   sorted, each documentation comment reduced to its content, to the declaration it documents, if
   any, and to the number of its lines that start with `@deprecated` as the style counts them, each
   other comment taken line by line, without the whitespace that ends a line and with its later
   lines moved so that the least indented one, or the star of each, starts its line, each line
   comment given the space after its `//` where the style puts one, and each text block reduced to
   its value as section 3.10.6 of the Java Language Specification gives it. The six rewrites that
   the guide asks for add theirs: a string literal, a character literal and a `long` literal each
   reduced to its value, a module's directives sorted, the four kinds of block tag put together in
   the guide's order, a declaration of several variables made one declaration for each, and brackets
   after a name moved to the type. A removed import, a removed semicolon, the removed parentheses of
   an annotation or of a lambda, and new braces are allowances that are not normal forms, and the
   check judges each from the two trees alone.

These rules keep it honest:

- **It never asks the formatter what it did.** It sees two trees and the settings. The formatter
  never calls it: the formatter reads back a reflowed documentation comment with code of its own.
- **An allowance arrives with what needs it.** Copying text needs the first one: in a comment that
  spans lines and in a text block, a line ending that is written out may be another, and plain
  whitespace may differ before it, and between it and an escaped line feed, because the printer
  writes a space there to keep a carriage return and a line feed of two terminators apart. The
  allowance for a comment's lines, above, and the text block's value replace it with the rules that
  need them.
- **An empty line in a documentation comment may become a `<p>`, and not the reverse.** The style
  writes the `<p>` of each paragraph but the first, so an empty line that has none after it is taken
  for one in the input alone.
- **A line comment may get the space after its `//`, and not lose it.** Both are compared with the
  space, but a comment of the result that has none is taken only where that of the input has none
  either.
- **An allowance is on only when its option is.** With an option off, the check demands that the
  construct is unchanged. So the check also shows that a rewrite is left out when its option says
  so.
- **No allowance reaches into a region.** Where formatting is turned off, by the markers in the
  settings, the two texts must be the same but for their line endings. No rewrite is made there, so
  nothing is allowed there either.
- **There is no other allowance.** Whatever is not in the list above must be equal, entry for entry.

**Who calls it:** the formatter's tests and its fuzz target, which take the crate as a test
dependency. Nothing calls it at run time, until its cost on the corpus is measured with the
benchmarks. If it is then turned on, the caller is the engine, and never the formatter. The crate is
one that ships, and is not under `tools/`, so that the engine can call it.

### The reference tool is fetched by a tool of Ferrocup's own

The tool is the package `tools/stable/reference`. Its `pin.txt` holds the version, the address of
the file on the project's release page, and the SHA-256 that page lists. The file is the one that
holds its dependencies too, so it runs with `java -jar` alone.

- **Nothing is downloaded unless a person asks for it.** `just fetch-reference` does that, and no
  default check does. The two recipes of the comparison, below, do it first.
- **The hash is checked before the file is written,** and again each time the tool is asked to fetch
  or to run the file. A file with another hash is never written and never run, and the next fetch
  removes it.
- **The file is kept in the build folder of that workspace,** which Git ignores.
- **The pin moves in a change of its own.** The new hash is read from the release page, and never
  worked out from a file that was fetched.

### The comparison runs the pinned tool on hand-written inputs

The inputs are in `crates/ferrocup_java_format/tests/cases`, in a folder for each area and for each
set of options, with the reference file of each beside it. `just check-reference` runs the tool on
every input, but for those of a folder with an option that the tool has no flag for, and fails when
a reference file is not what it gives. `just record-reference` writes the reference files.

- **The JDK is the one that `JAVA_HOME` names,** and its Java version must be the one in `pin.txt`.
  The tool reads a file as the newest Java that its JDK knows, so another JDK could give another
  answer.
- **The options that a JVM takes from the environment are left out,** so that a run depends on
  nothing but the input, the tool and the JDK.
- **At most five runs may change a text.** One that the tool still changes after that is an error of
  the comparison, and so is one where the tool refuses its own output.
- **An input that the tool refuses has no reference file.** The comparison names each, and fails
  when the tool takes such an input after all.
- **A run that fails without naming an input,** or in which the JVM fails, is never taken for a
  refusal, but for the crash in the next entry.
- **One crash counts as a refusal.** From some links in a `///` comment, such as one with a line
  break right after its `[`, the JDK's reader of Markdown throws a `NoSuchElementException`. The
  tool then goes on with the other inputs, but does not name the one it crashed on. So the texts of
  such a run are run again in halves until that input is alone, and it is refused. The crash is
  known by the exception and by the JDK's class in its trace. Any other exception still fails the
  comparison, and so does this crash on the tool's own output. **Why:** one such file in the corpus
  would otherwise stop the comparison of all the others, and to leave a file out by its name would
  hide it when a later JDK no longer crashes.
- **The CI job runs on Linux alone,** on a pull request that changes the inputs, the tool or its
  pin, on every push to `main`, and when it is started by hand. The answer changes only when the
  repository does, but a release waits for a run on its own commit.

The tool's own help text, from its `--help`, gives these flags for the options of the `formatter`
table. Each turns off, or sets, what the option does. The help text names the first of the three
removals alone, and a run showed that its flag turns off all three.

| Option                                                                                     | Flag                             |
| ------------------------------------------------------------------------------------------ | -------------------------------- |
| `line-width`                                                                               | `--max-line-length`              |
| `indent-width = 4`, with the sorting of imports off on both sides                          | `--aosp`                         |
| `sort-imports = false`                                                                     | `--skip-sorting-imports`         |
| `remove-unused-imports = false`                                                            | `--skip-removing-unused-imports` |
| `reorder-modifiers = false`                                                                | `--skip-reordering-modifiers`    |
| `reflow-long-strings = false`                                                              | `--skip-reflowing-long-strings`  |
| `format-doc-comments = false`                                                              | `--skip-javadoc-formatting`      |
| The three removals, `remove-redundant-semicolons` and the two for parentheses, all `false` | `--cleanup=false`                |

### Expected outputs are the reference tool's output on Ferrocup's inputs

Every input is written for Ferrocup. A case is a Java file in a folder for its area, and the files
beside it say what is expected.

| File                    | What it is                                           | Who writes it                                                                                                                  |
| ----------------------- | ---------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| `<name>.java`           | The input                                            | A person or an agent, for Ferrocup                                                                                             |
| `<name>.reference.java` | What google-java-format 2.0.0 gives for the input    | The comparison, and never a hand                                                                                               |
| `<name>.expected.java`  | What Ferrocup gives, where that is not the reference | A hand, from the style's entry for the departure. In a folder with no reference files, Ferrocup's own output, reviewed by hand |

- **A folder of cases is read as a project is.** A `ferrocup.toml` in the folder gives its Java
  version and its options, read by `ferrocup_config` as any other is. It leaves out
  `ferrocup-version`, which the test and the comparison add, because every folder would otherwise
  change with each release.
- **The files of a case are kept byte for byte.** Git changes no line ending in them, so that a case
  can have any.
- **A case whose layout is not built yet is listed** in `tests/not-built.txt` of the crate. The
  default test checks properties 4 and 5 on what the formatter gives for it all the same, and of its
  right result only that it has no syntax error. It fails when a listed case has its right result,
  and when one that is not listed has another.
- **The default test** formats each input and compares the result with the expected file if there is
  one, and otherwise with the reference file. It also checks properties 4 and 5 on every case, and
  that the edits applied to the input give the same text as the printer wrote. It checks the same at
  other options, narrow widths among them. It needs no JVM.
- **The comparison,** a check that is asked for, fetches the pinned tool, runs it on every input
  that it has the options for and fails when a reference file is not what the tool gives. An option
  of the comparison writes the reference files, and the difference is reviewed before it is
  committed.
- **The tool is run on its own output until nothing changes,** up to a fixed number of times, and
  the last output is the reference. Ferrocup's result must be a result that formatting leaves alone,
  so it is compared with one. A case that needed a second run is reported, so that the style can say
  what it does there.
- **A case with a reference file and an expected file is a departure.** The default test fails when
  the two files are the same, because the case no longer shows a departure. Where the tool refuses
  the input there is no reference file. The list of departures says so, and the comparison fails
  when the tool formats that input.
- **One file beside the cases lists the departure cases,** `tests/departures.txt` of the crate. Each
  entry gives the name of a departure, from the first column of the style's table of departures, and
  a case that shows it, or `not-built` in the place of a case. A default test reads the names from
  that table in the style document. It fails when a departure case is not in the list, when an entry
  names a case that is not there or a name the table does not have, and when a row of the table has
  neither a case nor an entry that marks it as not built yet. A mark beside a case of the same
  departure is an error too. A folder with no reference files, described below, is not held to this.
- **The comparison turns off the rewrites that the guide asks for.** The reference tool makes none
  of the six. So a folder of cases with reference files sets each of them that has a key to `false`,
  and the comparison on the corpus does the same. The two that have no key yet are not built before
  they have one, which the roadmap leaves until after its milestones. The folder for the six
  themselves is the exception. It leaves them on, and its cases are departures like any other: each
  has the reference file the tool gives, and an expected file with the rewrite made.
- **An option the tool has no match for.** Where the tool has a flag that matches a switch, the
  folder's cases are run with that flag. Each such flag is confirmed from the tool's own help text
  when the comparison is built. A folder whose options the tool cannot match, such as another
  `line-ending`, is named and passed over by the comparison, which fails when it has a reference
  file: its expected files are Ferrocup's own output, reviewed by hand, and the checks of properties
  4 and 5 are what stands behind them.

**Why:** the provenance rules allow exactly this and no more: the tool's tests are never fetched,
and its output on Ferrocup's own inputs may be committed. Committing the reference keeps the default
tests free of a JVM, and running the comparison keeps the committed files from drifting. Keeping the
reference and the expected file apart means that an expected output is written by hand only for a
departure, which the maintainer has approved.

### The properties on the corpus

`just format-corpus` formats every file of the corpus at Java 8, at Java 17 and at the newest
version, and at each with four sets of options: the defaults, every rewrite off, a narrow line, and
a wide line with an indent of four. It checks what a case is checked for: the edits give what the
printer wrote, the result has no syntax error, `kept` finds the same program, and formatting the
result gives no edits. A file with a syntax error at a version is left out there and counted. The
counts are held in a snapshot, so that a file that is left out by a mistake is seen. CI runs it on
Linux, with the comparison below, for each push to `main` and for each pull request that can change
either.

### The comparison on the corpus

`just compare-corpus` runs both formatters on every file of the corpus, and counts the files that
are the same and the lines that differ. It is asked for, needs the JDK of the comparison, and leaves
what each formatter gave, and the differences, in the build folder. Ferrocup has its defaults there,
with the rewrites that the tool does not make turned off, and both read a file as the newest Java.
Files that the tool refuses, files that Ferrocup reports, and files with a region where formatting
is off are left out and counted apart. Each file that the tool refuses is named when the recipe
runs. The tool is run on its own output until nothing changes, as for a case. The recipe fails when
a formatter can't be run or stops at a file, and when a count is not the one that is committed,
whether it is higher or lower.

The counts are in `tools/stable/reference/corpus.txt`, one on each line, and are given nowhere else.
`UPDATE_EXPECT=1 just compare-corpus` writes the file, and refuses to in CI. The file holds counts
alone, and nothing of a file of the corpus. **Why:** a change of the layout that nobody meant shows
as a changed count, and the diff of the change says what it did to the corpus.

Git counts the lines, and which Git is there is not pinned. Two versions, 2.43.3 and 2.54.0, gave
the same counts. A version that finds other runs of changed lines would change the two counts of
lines and nothing else, so the recipe names its version when it fails.

What the reference tool gave is kept and used by the next run, because most of the corpus stays the
same from one run to the next, and so do the tool and its JDK. On macOS it is kept in
`~/Library/Caches/ferrocup/reference-kept`, which every checkout uses, and elsewhere in
`target/reference-kept`. Nothing removes entries that no run uses any more.

- **What is kept is one run on one text:** the text it gave, or the error it refused the text with,
  or that it crashed on it. The steps after that are the same whether a result is kept or new, such
  as running the tool on its own output and counting the files that took more than one run.
- **A result is used only when everything it depends on is the same:** the hash of the tool's file,
  the build of the JDK and its folder, the arguments, the text, and how many times the tool was run
  on the text before. **Why the last:** the tool can change its own output when it is run again, so
  a result says which run it is of, and one of a first run never stands for one of a second.
- **An entry is found by a SHA-256 of all that,** holds it, and ends with a SHA-256 of itself. One
  that is damaged, cut short or of another input is not used, and the tool is run again.
- **A run that failed keeps nothing.** That is one in which the JVM failed, or an exception other
  than the known crash was thrown. It fails the recipe each time.
- **`just compare-corpus afresh` uses nothing that is kept,** and writes each result again. So does
  the first run in a clean build folder, as in the workflow.
- **The comparison on the cases keeps nothing.** It is short, and it is what writes the reference
  files.

The source of the file that reads what the tool says, `tools/stable/reference/src/run.rs`, is part
of what a result depends on, so any edit there runs the tool on everything once. A change to the
form of an entry changes a number in `tools/stable/reference/src/kept.rs`. Nothing removes old
entries, and the folder can be deleted at any time.

A line that differs is a departure the style lists, a mistake in Ferrocup, or a new question for the
maintainer. The milestone is not done while one is left that no departure explains. A difference
that a test needs is reduced first to a case that does not come from the file it was found in, as
the architecture document says.

Each run of changed lines was tied to a departure when the comparison was made, and again when
projects were added to the corpus, and again when `//` comments came to be cut. More than half are
`doc-comment-code`, and most of the others are in Markdown comments. Then come `long-line-comment`,
`doc-comment-moved`, `doc-comment-end-tag` and `text-block-after-return`. There are few of
`resource-at-the-limit`, `rows-after-an-operator`, `doc-comment-spaces` and `markdown-item-mark`,
and one or two of `comment-beside-a-brace`, `comment-mark`, `doc-comment-margin`,
`doc-comment-type-parameter`, `four-slashes`, `index-after-an-expression`, `line-unit`,
`moved-empty-line` and `string-cut-early`.

### The fuzz target

One target, added with the checks and before any layout rule. It reads its input as a few bytes that
choose the Java version and the options, then a file. One bit puts a region where formatting is off
into the file, between any two of its tokens. If the file parses with no error, the target:

1. formats it, applies the edits, and parses the result;
2. checks property 5 with `kept`;
3. checks property 4: formatting the result gives no edits;
4. formats one or two ranges chosen from the input's bytes, and checks that each edit is one of the
   whole file or changes whitespace alone, that `kept` holds for the result, that the same ranges
   formatted again give no edits, and that formatting the whole result gives what formatting the
   whole input gave.

The file is what the input's bytes say, or words of Java, or pieces of Java's text inside a frame,
such as a class, a comment or a text block. Without the frames, a run hardly ever has a valid file
with anything in it. A layout rule that needs another frame adds it.

A finding is reduced to a small case and added to the default tests. Because the options come from
the input, each rewrite is fuzzed on and off.

### The benchmark

The benchmark formats the inputs that the benchmarks for lexing and parsing use, with the same
runner, from trees parsed before the clock starts. So it measures `format` alone. It is run once
with the default options and once with every switch off, so that the cost of the rewrites can be
seen apart from layout. The first numbers are written where the numbers for lexing and parsing are.

What `kept` costs on the corpus is measured with the benchmarks too, and not by the check on the
corpus. No benchmark does it yet.

## How it is checked

The formatter carries properties 4 and 5, and its part of property 2. Property 6 is the engine's.

| Check                            | What is run, and against what                                                                                                                                                                                                                                                                                                                                                                                           | Kind                                  |
| -------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------- |
| The cases                        | Each input is formatted and compared with its expected or reference file. Properties 4 and 5 are checked, and the edits are compared with the printer's text                                                                                                                                                                                                                                                            | Default                               |
| The document and the printer     | Unit tests that build documents by hand and compare the printed text                                                                                                                                                                                                                                                                                                                                                    | Default                               |
| The count of tokens              | Rules written wrong on purpose, in tests, must give `Internal`                                                                                                                                                                                                                                                                                                                                                          | Default                               |
| `kept`                           | Pairs of files that differ by one thing it must refuse, such as a token changed, a comment dropped, a comment moved across a token, a string split inside an escape sequence, a used import removed, a documentation comment that came to document another declaration, or modifiers sorted inside a region with formatting turned off. Each must be refused, and each allowance must be refused when its option is off | Default                               |
| The safety of each rewrite       | Java files compiled before and after each rewrite give the same class files                                                                                                                                                                                                                                                                                                                                             | `just compile-rewrites`, needs JDKs   |
| Words that must not start a line | Hand-written documentation comments, each filled at every column up to the line width and read back. The content must be the original's at each column                                                                                                                                                                                                                                                                  | Default test                          |
| Ranges                           | Cases with a marked range and an expected result, and the four checks of the fuzz target                                                                                                                                                                                                                                                                                                                                | Default                               |
| Deep nesting                     | Inputs nested to the parser's limit, and long chains, and an `if` with no braces nested so deep that its braces pass the limit, formatted on a thread started with `STACK_SIZE` bytes of stack                                                                                                                                                                                                                          | Default                               |
| Linear work                      | A count of the printer's steps on inputs of growing size grows no faster than the input and the output. The names that are held for the references of a comment take no more room than a few times the comment                                                                                                                                                                                                          | Default                               |
| The departures                   | Each case with a reference file and an expected file is in the list of departures. Each entry of the list names a case that exists and a row of the style's table. Each row of the table has a case, or an entry that marks it as not built yet                                                                                                                                                                         | Default                               |
| The fuzz target                  | As above, for 30 seconds while a rule is written and 3 minutes before it is called done                                                                                                                                                                                                                                                                                                                                 | Asked for                             |
| The comparison on the cases      | Each reference file is what the pinned tool gives                                                                                                                                                                                                                                                                                                                                                                       | Asked for, needs a JVM                |
| The corpus                       | Properties 4 and 5 on every file, and the counts of the comparison                                                                                                                                                                                                                                                                                                                                                      | Asked for, needs the corpus and a JVM |
| The benchmark                    | As above                                                                                                                                                                                                                                                                                                                                                                                                                | Asked for                             |

## What was consulted

- [The product document](../product.md), [the architecture document](../architecture.md),
  [the roadmap](../roadmap.md) and [the provenance rules](../agents/provenance.md).
- The Java Language Specification, Java SE 25 edition: sections 3.10.5 (string literals), 3.10.6
  (text blocks), 15.18.1 (string concatenation) and 15.29 (constant expressions).
- javac of Corretto 8 (8.502.07.1), Temurin 11.0.32, Corretto 17.0.17 and Corretto 27.0.1, run with
  `-g:none` on inputs written for this document. A class with whole string literals and the same
  class with the literals split with `+` gave the same class file on all four. On 17 and 27, so did
  modifiers in two orders, and a text block written with each of the three line endings.
- The model of Philip Wadler's paper "A prettier printer", from general knowledge. The paper was not
  read again for this document.
- google-java-format 2.0.0, run for this document on ranges of lines of an input written for it, and
  started on Java 17, 21, 25 and 27 to find which it runs on. Every other place here that depends on
  its behavior names the design document for the formatter's style, which records the runs, or says
  that the behavior is to be learned by running the tool.

## Open questions

None.
