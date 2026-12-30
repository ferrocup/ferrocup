# Design: where a comment belongs

This document covers how a comment is classified as leading, trailing or dangling, and which comment
is a declaration's documentation comment. The code is part of `ferrocup_java_syntax`, and milestone
2, Java syntax, of [the roadmap](../roadmap.md) builds it. Where it disagrees with
[the product document](../product.md) or [the architecture document](../architecture.md), they are
right and this one changes.

## What it is for

A comment is not part of Java's grammar, so nothing in the grammar says what a comment is about. A
reader of the tree still has to act as if something did:

- The formatter prints each comment before something, after something, or inside a pair of brackets,
  and it must make the same choice when it formats its own output again.
- The formatter moves an import with its comments, and reflows a documentation comment.
- A rule that asks whether a method is documented needs the same answer the JDK's tools would give.

This document gives every reader one answer to "what does this comment belong to?", worked out from
a finished tree. It also says which comment is the documentation comment of a declaration.

It does not cover the inside of a documentation comment, which is the design document for the
documentation comment parsers'. It does not say how a comment is laid out, which comments turn
formatting off, or how a finding is suppressed in source. Those belong to the style, the formatter
and the linter.

## Already decided

| Decision                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | Recorded in                                                                              |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| `ferrocup_java_syntax` holds the syntax tree, how it is read, and where each comment belongs                                                                                                                                                                                                                                                                                                                                                                                             | [The architecture document](../architecture.md#the-crates)                               |
| The tree is lossless and immutable. Every byte of a file is in exactly one token, whitespace and comments included                                                                                                                                                                                                                                                                                                                                                                       | [The architecture document](../architecture.md#rules-that-hold-everywhere)               |
| The tree is flat. Walking it never recurses                                                                                                                                                                                                                                                                                                                                                                                                                                              | The architecture document                                                                |
| A reader of the tree depends on `ferrocup_java_syntax` alone, never on the parser                                                                                                                                                                                                                                                                                                                                                                                                        | The architecture document                                                                |
| A line feed, a carriage return, and a carriage return followed by a line feed each end a line. A line terminator written as a Unicode escape ends a line too, where the lexer translates the escape                                                                                                                                                                                                                                                                                      | The architecture document                                                                |
| Formatting keeps the program and its comments, apart from the safe rewrites the style lists. That is property 5, and `ferrocup_java_format_check`, a crate the formatter does not depend on, holds it                                                                                                                                                                                                                                                                                    | [The architecture document](../architecture.md#how-correctness-is-shown)                 |
| The formatter sorts imports, reorders modifiers and formats documentation comments, each under an option                                                                                                                                                                                                                                                                                                                                                                                 | [The product document](../product.md#the-formatter)                                      |
| A file is read as one Java version                                                                                                                                                                                                                                                                                                                                                                                                                                                       | [The product document](../product.md#java)                                               |
| A run of `///` lines is a documentation comment from Java 23. In a file read as an older version, a `///` line is a `//` comment like any other, as the javac of that version reads it                                                                                                                                                                                                                                                                                                   | Decided by the maintainer; recorded here                                                 |
| `/**/` is an empty `/* */` comment, and not a documentation comment, though javac reads it as one                                                                                                                                                                                                                                                                                                                                                                                        | Decided by the maintainer; recorded in the design document for the lexer                 |
| The tree records the Java version it was read at, so a reading that depends on the version, such as `///`, needs no second argument that could disagree with the tree                                                                                                                                                                                                                                                                                                                    | Decided by the maintainer; recorded in the design document for the syntax tree           |
| The documentation comment of each declaration is part of the comparison with javac: whether a declaration has one, and where it starts                                                                                                                                                                                                                                                                                                                                                   | Decided by the maintainer; recorded in the design document for the comparison with javac |
| An outside tool is run, never read, and every known difference from it is written down                                                                                                                                                                                                                                                                                                                                                                                                   | The architecture document                                                                |
| Library crates never panic. No `unsafe` code                                                                                                                                                                                                                                                                                                                                                                                                                                             | The architecture document                                                                |
| Three kinds of comment suppress a finding. One turns a rule off until its opposite turns the rule on again, some lines later. One turns a rule off for the next line. One turns a rule off for the line it is on                                                                                                                                                                                                                                                                         | [The product document](../product.md#the-linter)                                         |
| `ferrocup-disable` turns the named rules off until `ferrocup-enable` names them again, `ferrocup-disable-next-line` turns them off for the next line, and `ferrocup-disable-line` for the line the comment is on. After the word come one or more rule names, separated by commas, and at least one is required. An explanation may follow at the end, after `--`. The words are the whole start of the comment's content, matched exactly. A finding is on the line its range starts on | [The product document](../product.md#the-linter)                                         |

## Decisions

### The tree records nothing about where a comment belongs

A comment is a token in the tree, like whitespace. No node owns it, and neither the parser nor the
builder decides what it is about. Where each comment belongs is worked out from a finished tree, by
one function of `ferrocup_java_syntax`, when a reader asks.

**Why:**

- **A comment cannot be lost or doubled by a mistake here.** The classification never moves a token,
  so property 1 does not depend on it. The check of property 5 needs only the comment tokens of two
  trees, so it has no need of the classification, and a mistake here cannot hide a lost comment from
  that check.
- **One tree serves several readers.** The formatter, the sorting of imports and a rule about
  documentation each want a little more than "leading". Each builds that on one shared answer.
- **A reader that ignores comments pays nothing.**

The alternative is for the parser to attach each comment to a node as it builds the tree. It puts a
guess about layout into the one structure every reader trusts, and makes the tree's shape depend on
where the line breaks are.

### What the classification needs from the tree

- **Every node but the root starts and ends on a token the grammar read.** A comment before a node's
  first token is in the node around it. The design document for the parser gives this rule. It means
  the node a comment lies in is simply the innermost node around it.
- **Whitespace, line terminators and comments are tokens,** and a line terminator is a token of its
  own.
- **The four forms of comment can be told apart:** `//`, `///`, `/* */` and `/** */`.
- **The Java version the file was read at.** The tree records it, as its design document says, so
  nothing here takes the version as an argument.

### A comment leads, trails or dangles

For each comment, in the order of the file:

1. **Its enclosing node** is the innermost node around it. That node's **elements** are its child
   nodes and its own tokens that the grammar read.
2. **Preceding** is the last element that ends before the comment. **Following** is the first that
   starts after it. When the next token of the grammar starts one or more nodes, the following
   element is the outermost of them.
3. An opening `(`, `[` or `{`, or the start of the file, is an **edge** when it precedes. A closing
   `)`, `]` or `}`, or the end of the file, is an edge when it follows. Then, in this order:
   - **Dangling in the enclosing node,** when there is nothing but an edge on both sides:
     `{ /* nothing */ }`, `f(/* none */)`, a file that holds only comments.
   - **Trailing the preceding element,** an opening bracket included, when a node or a token
     precedes the comment and all of these hold: no line break lies between that element and the
     comment; the comment is not a documentation comment; and the comment is a `//` comment, or a
     line break lies between it and the next token of the grammar, or nothing but an edge follows.
     `foo(); // why`, `{ // why`, `f(a /* why */)`. The start of the file is no element, so a
     comment on the first line of a file trails nothing. A comment after one that leads does not
     trail either: in `int x; /** y */ // z`, with `int y;` on the next line, both lead the
     declaration of `y`. The maintainer decided it.
   - **Leading the following element,** when one follows that is not an edge.
   - **Trailing the preceding element** otherwise: a comment on a line of its own after the last
     statement of a block.

| Input                                            | The comment                                 |
| ------------------------------------------------ | ------------------------------------------- |
| `// c` on the line above `foo();`                | Leads the statement, not the call inside it |
| `foo(); // c`                                    | Trails the statement                        |
| `int a = 1; /* c */ int b = 2;` on one line      | Leads the declaration of `b`                |
| `int a = 1; /* c */` and then a new line         | Trails the declaration of `a`               |
| `if /* c */ (x)`                                 | Leads the `(`, the element after it         |
| `f(a, // c` and `b)` on the next line            | Trails the `,` token                        |
| `{` and `// c` on the same line, then statements | Trails the `{` token                        |
| `{`, a line with only `// c`, then `}`           | Dangles in the block                        |
| `a();`, a line with only `// c`, then `}`        | Trails the statement `a();`                 |
| `int x; /** y */` and `int y;` on the next line  | Leads the declaration of `y`                |

An edge is a token of the enclosing node itself. A node that ends in an opening bracket, as one with
an error can, is an element like any other.

**Why a comment never trails after one that leads:** what trails an element and what leads the next
are then in the order of the file, and a reader that prints the one and then the other keeps that
order. It makes a difference only where a comment that leads has another after it on its line: a
documentation comment, or a `/* */` comment before a `//` one that an escaped line terminator ends.

**Why this rule:** it is what a person reading the file assumes. A comment at the end of a line is
about that line, a comment on a line of its own is about what comes next, and a comment alone
between brackets is about the brackets. It depends on two things only, the tree and where the line
breaks are, so the formatter can keep a comment's answer the same by keeping the comment on its line
or off it.

### An element can be a token

In `if /* c */ (x)` the comment belongs to the `(`, not to the condition or to the `if` statement.
Which tokens are a node's own follows from the tree's shape, which the design document for the
syntax tree gives.

**Why:** the formatter never moves a comment across a token. If a comment could only belong to a
node, a comment between two tokens of one node would have to move to that node's start or end. The
same holds for a comment between two modifiers, which keeps the modifiers on either side of it where
they are when the formatter reorders modifiers.

### What a line break is

A line break is a line ending in the file's bytes: a line feed, a carriage return, or a carriage
return followed by a line feed, written out. It counts between two tokens, and it counts inside a
`/* */` comment: a comment that holds one spans lines, and what comes after it is on a later line.
Between two tokens, a line break is a line terminator token that is written out, as the design
document for the lexer defines that: one that holds a carriage return or a line feed as a byte of
the file. A token that mixes a byte and an escape is written out, and is one line break.

An escaped line terminator token, one whose every character is written as a Unicode escape, is not a
line break. It still ends a `//` comment, as the lexer reads it (section 3.4 of the Java Language
Specification), and the code after it is code. But that code stands on the same line of the file as
the comment. So escaped line terminators are counted apart from line breaks, and a reader can tell
the two.

**Why:** a line break here answers a question about layout: does the comment have a line to itself,
and did a blank line stand beside it? A person answers that by looking at the file, where an escape
is six or more characters on one line. The design document for the formatter says the same from its
side: whitespace written as a Unicode escape is text and takes part in no decision about layout. It
is also the count that the line number in a message uses, so one file has one notion of a line. The
escaped ones are still reported, because a reader must know that a `//` comment can end with no line
break after it: whatever is written after such a comment needs a line break of the printer's.

### What is kept for each comment

```rust
pub enum Placement { Leading, Trailing, Dangling }
pub enum Element { Node(NodeId), Token(TokenId) }

pub struct Comment {
    pub token: TokenId,
    pub placement: Placement,
    pub element: Element,        // what it leads or trails; the enclosing node if it dangles
    pub enclosing: NodeId,
    pub line_breaks_before: u32, // back to the nearest token that is not whitespace
    pub line_breaks_after: u32,  // on to the nearest token that is not whitespace
    pub escaped_terminators_before: u32, // over the same tokens, the escaped line terminators
    pub escaped_terminators_after: u32,
}

impl CommentMap {
    pub fn new(tree: &SyntaxTree) -> CommentMap;
    pub fn comments(&self) -> &[Comment];                 // in the order of the file
    pub fn get(&self, token: TokenId) -> Option<&Comment>;
    pub fn leading(&self, of: impl Into<Element>) -> &[Comment];
    pub fn trailing(&self, of: impl Into<Element>) -> &[Comment];
    pub fn dangling(&self, in_node: NodeId) -> &[Comment];
}
```

The names of the tree's own types are the design document for the syntax tree's. Each of its handles
and numbers can be made into an `Element`, and an element of a tree gives its node or its token
back.

The two counts of line breaks say whether a comment has a line to itself, and whether a blank line
stood before or after it. The nearest token may be another comment, so three comments in a row each
have their own counts. The two counts of escaped line terminators are kept apart from them and
decide nothing about placement. A `//` comment that an escaped line terminator ends has no line
break after it unless one is written out as well.

Making the map is one pass over the tokens with a stack of the open nodes, and then a sort of the
comments by element. Nothing recurses. It works on any tree, one with error nodes included, and it
never fails.

### What the formatter needs, and where it gets it

The classification is settled against what the formatter needs, because the formatter is its first
reader and the one that asks the most of it. This is that list.

| The formatter's work                      | What it needs                                                                                                | Where it comes from                                                                                                  |
| ----------------------------------------- | ------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------- |
| Laying out comments                       | Whether each comment goes before something, after it or inside its brackets, and whether it had its own line | `placement`, `element` and the two counts                                                                            |
| Never moving a comment across a token     | A comment that sits between two tokens of one node                                                           | An element can be a token                                                                                            |
| Keeping blank lines around comments       | How many line breaks stood before and after, not counting an escaped line terminator                         | The two counts of line breaks                                                                                        |
| Sorting imports, and removing unused ones | The comments that move with an import                                                                        | Built by the formatter: those that trail it on its line, and those on lines of their own above it, as the style says |
| Reordering modifiers                      | Whether a comment lies inside a run of modifiers                                                             | Built by the formatter: a comment whose element is a modifier's token                                                |
| Reflowing documentation comments          | Which comments are documentation comments, and of which declaration                                          | The rule and the function of the next two sections                                                                   |
| Turning formatting off for a region       | The comments in the order of the file, with their text                                                       | The tree's tokens. The classification is not needed                                                                  |
| Formatting a range                        | The comments that lead a statement or a member, so that they are formatted with it                           | `leading`                                                                                                            |
| The check of property 5                   | The comment tokens of two trees                                                                              | The tree's tokens. The classification is not needed                                                                  |

The rule about imports and the rule about modifiers are the style's, so they are written in the
formatter and not here.

The formatter leaves tokens out, such as a redundant semicolon, and must place the comments beside
one as it will when it reads its own result. So a reader can ask for the map of a tree as if some
ranges of tokens were not in the file. A node with no token left is then no element, and one whose
last token is left out ends with the one before it.

### Which comments are documentation comments

- **A `/** */` comment** is a documentation comment at every version.
- **A run of `///` lines** is one documentation comment from Java 23, the version of JEP 467. A run
  is a row of `///` comments with exactly one line terminator, and otherwise only whitespace,
  between each and the next. Here a line terminator is the lexer's, written out or escaped, because
  this is javac's rule about tokens and not a question of layout. A blank line ends a run, and so
  does any other comment. A `///` line with nothing after the slashes continues it, and so does a
  line indented differently.
- **Before Java 23, a `///` line is a `//` comment** like any other.

Run on javac 27.0.1.1, the runs are javac's: two `///` lines are one comment; with a blank line, a
`//` line or a `/* */` comment between them, only the lines after it are.

**Why read `///` by the file's version:** a project that sets Java 21 builds its documentation with
the tools of JDK 21, and javac of Amazon Corretto 21.0.11 gives a declaration under `///` lines no
documentation comment. javac 27.0.1.1 gives it one even when it is told to act as Java 21 or 22, and
it is not the measure: Ferrocup follows the javac of the version itself. The other choice is to
follow the newest javac at every version. Then the formatter would reflow, as Markdown, comments
that a Java 21 project's own tools read as plain comments.

### Which comment documents a declaration

A declaration's documentation comment is the last documentation comment before the declaration's
first token, with only whitespace, line terminators and other comments between the two. The first
token is the first of its modifiers or annotations, when it has any.

```rust
pub fn doc_comment(declaration: NodeId, tree: &SyntaxTree) -> Option<DocCommentTokens>;
pub fn doc_comments(tree: &SyntaxTree) -> Vec<DocCommentTokens>;
```

The second gives every documentation comment of the tree at its Java version, in the order of the
file, whether or not it documents a declaration. The comparison of the documentation comment parsers
and their benchmark read every comment through it.

`DocCommentTokens` gives the comment's tokens, one `/** */` token or the `///` tokens of a run, and
which of the two forms it is. It holds the numbers of tokens and does not borrow the tree. Each
typed view of a declaration can offer it. The inside of the comment is read by `ferrocup_java_doc`,
when a reader asks, at the Java version the tree was read at.

These kinds of declaration can have one: a package declaration, a module declaration, a class, an
interface, an enum, a record, an annotation type, a local class included, a field, a method, an
element of an annotation type, a constructor, a compact constructor and an enum constant. Nothing
else can: not a record component, a parameter, a local variable, an initializer, an import or a
directive of a module.

This is javac's rule. javac 27.0.1.1 was asked, through its public compiler interface, for the
documentation comment of each declaration of files written for this document:

| Input                                                                             | javac's answer                           |
| --------------------------------------------------------------------------------- | ---------------------------------------- |
| `/** a */ /** b */ void m()`                                                      | `b`                                      |
| `/** a */ /* x */ void m()`, and `/** a */ // y` with `void m()` on the next line | `a`                                      |
| `/** a */ @Deprecated void m()`                                                   | `a`                                      |
| `@Deprecated /** a */ void m()`, `public /** a */ void m()`                       | None                                     |
| `/** a */ <X> void m()`                                                           | `a`. After the `<X>`, none               |
| `/// a`, then `/** b */`, then `void m()`, each on its own line                   | `b`                                      |
| `/** a */`, then `/// b`, then `void m()`, each on its own line                   | `b`                                      |
| `/** a */ ; void m()` in a class body                                             | None                                     |
| `int x; /** y */` with `int y;` on the next line                                  | `y` is documented                        |
| `/** a */ int x = 1;` in a method, and `/** c */ class L {}` in a method          | None for the variable. `c` for the class |
| `record R(/** a */ int x)`, `void p(/** q */ int q)`                              | None                                     |
| `/** i */ import java.util.List;`, `/** r */ requires java.base;`                 | None                                     |
| `/** a */ int a, b;`                                                              | `a`, for both variables                  |

In the last row Ferrocup has one field declaration, which the comment documents.

Three differences from the version's own javac are known, and each is written down. A `///` line
before Java 23 is not one: javac 27 told to act as Java 22 differs there, and the javac of the
version itself agrees with Ferrocup.

- **A stray `;` at the very start of a file.** For `/** a */ ; class T {}`, the javac of JDK 21 to
  27 gives `a` to the class. The javac of JDK 8 to 20 gives it nothing, as Ferrocup does. In a class
  body the same `;` leaves the comment with nothing, and Ferrocup treats the two alike: the class
  has no documentation comment. The javac of JDK 21 to 27 also gives the class nothing in
  `; /** b */ class T {}`, and `a` in `/** a */ ; /** b */ class T {}`. Ferrocup gives it `b` in
  both, as JDK 8 to 20 do. A field or a method there has `a` too. When no comment is before the `;`,
  it has `b` if it has no modifiers, and otherwise nothing. All of this is what `DocTrees` gives.
  The `Deprecated` attribute goes by the comments right before the declaration. What that means for
  the formatter's rewrites is in the design document for its style.
- **A comment after the modifiers of a field or a method outside every class.** For
  `public static /** a */ void m() {}` as a whole file, the javac of JDK 25 to 27 gives `a` to the
  method, when no documentation comment is before the `public`. The comment has to be between the
  last modifier or annotation and what follows. In a class body, and for a class, it gives nothing.
  Ferrocup treats them all alike, and gives nothing, as the maintainer decided.
- **`/**/`.** javac gives it to the declaration after it, as a documentation comment. By the grammar
  of section 3.7 of the Java Language Specification it is a `/* */` comment with nothing between its
  `/*` and its `*/`. The maintainer decided that Ferrocup reads it so, and the lexer gives it as a
  `/* */` comment. It documents nothing here.

**Why javac's rule:** "is this method documented?" has an answer outside Ferrocup, in what the JDK's
documentation tool shows. A rule of Ferrocup's own would format as documentation a comment that the
tool ignores, or the other way round.

### A documentation comment in the classification

A documentation comment is classified like any other comment, with one difference: where an element
follows it, it leads that element and never trails the one before. So a declaration's documentation
comment always leads the declaration, or the outermost node that starts where the declaration
starts, even when code stands before it on its line. Only where nothing but an edge follows can it
trail, as the stray comment in `int x; /** stray */ }` does.

A documentation comment that documents nothing, such as the first of two before a method or one
before a statement, is still a comment that leads, trails or dangles. Whether the formatter reflows
it is the style's to say.

### What is not here

- **The comments that turn formatting off,** and **the comments that suppress a finding.** Each is
  found by the reader that acts on it, by reading the text of the comment tokens. Nothing about them
  is kept in the tree or in the map. The product document gives the text of each, and the formatter
  and the linter design the rest.
- **Blank lines between tokens.** They are a count of the line terminator tokens between two tokens
  that are written out, as the design document for the lexer defines that, which the tree already
  gives.

## How it is checked

`check_comments` of `ferrocup_java_syntax` checks the map of one tree against the rules of this
document, and that each documentation comment it finds for a declaration is the last before it. That
a declaration has none is not checked there: tests and the comparison with javac do that. It works
out each comment on its own, from the tokens around it, and shares nothing with the pass that makes
the map. The property tests and the fuzz target of the parser call it.

No numbered property of the architecture document is about the classification itself. It serves
property 2, because it must not crash on any tree, and properties 4 and 5, because the formatter
places comments by it.

`ferrocup_java_syntax` cannot depend on the parser, so its own tests build small trees through the
builder. The tests that start from Java text live with the parser's tests, which is the first place
a tree can be made from text.

| Check                                                                                                                                                                                                                                                                                                                                                                                                                                           | Against                                                                                                                         | Kind         |
| ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- | ------------ |
| Snapshots: for hand-written files, each comment with its placement, its element and its counts. They cover every row of the table of examples, each kind of bracket, a file of only comments, each of the three line endings, and a `//` comment that an escaped line terminator ends                                                                                                                                                           | Expected output reviewed by hand                                                                                                | Default test |
| Each row of the table of documentation comments, and each rule about runs of `///`, at Java 22 and at Java 23                                                                                                                                                                                                                                                                                                                                   | What the javac of that version gave, kept as the expected result                                                                | Default test |
| Property tests, for any text: every comment token is in the map once; its element is a child node or an own token of its enclosing node, or that node itself when it dangles; a leading comment ends before its element starts, and a trailing one starts after its element ends; no documentation comment trails when an element follows it; a declaration's documentation comment leads it, or the outermost node that starts where it starts | The rules of this document                                                                                                      | Default test |
| The parser's fuzz target makes the map for every tree it builds, and checks the same rules                                                                                                                                                                                                                                                                                                                                                      | The rules of this document                                                                                                      | Asked for    |
| Each declaration of the corpus: whether it has a documentation comment, and where that comment starts, compared with javac's answer                                                                                                                                                                                                                                                                                                             | javac, run: the `D` records of the program that drives javac, which the design document for the comparison with javac describes | Asked for    |

## What was consulted

- [The product document](../product.md), [the architecture document](../architecture.md) and
  [the roadmap](../roadmap.md).
- The Java Language Specification, sections 3.4 and 3.7, and JEP 467.
- javac of Eclipse Temurin 27.0.1.1, run through its public compiler interface to parse only, on
  inputs written for this document, at Java 21, 22 and 27: the documentation comment of each
  declaration in the tables above, and the runs of `///` lines.
- javac of Amazon Corretto 21.0.11, run the same way on the inputs with `///` lines.

## Open questions

None.
