# Design: the parser

This document covers `ferrocup_java_parser`, the crate that reads a Java file's tokens into a syntax
tree and a list of syntax errors. Milestone 2, Java syntax, of [the roadmap](../roadmap.md) builds
it. Where it disagrees with [the product document](../product.md) or
[the architecture document](../architecture.md), they are right and this one changes.

## What it is for

The parser takes the text of one file and one Java version, and gives a tree and the file's syntax
errors. `ferrocup_engine` calls it for each file, and again on the new text after each round of
fixes. Whatever runs the check of property 5 calls it on the formatter's result. The formatter and
the rules never call it: they read the tree it gave, through `ferrocup_java_syntax`.

It promises four things:

- **Any text gives a tree,** and the tree's text is the file's text, byte for byte.
- **No text makes it crash or hang.** Its work grows with the size of the file and no faster, and
  its use of the stack has a fixed bound.
- **It accepts what javac's parser accepts and rejects what it rejects,** at the file's Java
  version, apart from the differences that are written down.
- **A construct newer than the file's version is an error that names the version it needs.**

It does not look at a file's name or at the file system. It does not read the inside of a
documentation comment, and it does not say where a comment belongs: the design documents for the
documentation comment parsers and for where a comment belongs cover those. It is not a public
interface, and it does not replace javac's errors, which
[the product document](../product.md#not-goals) lists as not goals.

## Already decided

| Decision                                                                                                                                                                                                                                                                                                                                      | Recorded in                                                                       |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------- |
| The parser is written by hand. It is recursive descent with error recovery, it does not backtrack, and its work grows linearly with the size of the file                                                                                                                                                                                      | [The architecture document](../architecture.md#rules-that-hold-everywhere)        |
| The tree is lossless, immutable and flat. Every byte of a file is in exactly one token, whitespace and comments included                                                                                                                                                                                                                      | The architecture document                                                         |
| A reader of the tree depends on `ferrocup_java_syntax` alone, never on the parser                                                                                                                                                                                                                                                             | [The architecture document](../architecture.md#the-crates)                        |
| The kinds of node and the typed views are generated from one description of the grammar, which says what shape the tree has and is not the parser                                                                                                                                                                                             | The architecture document                                                         |
| Code that recurses over nested Java runs on a thread with a large stack, and the stack is not grown as it runs. Nesting deeper than a fixed limit is reported as an error and not followed                                                                                                                                                    | The architecture document                                                         |
| The size of that stack is one constant, and every thread that such code runs on is started with it. A test of the built binary on deeply nested input shows that it is                                                                                                                                                                        | The architecture document                                                         |
| The constant lives in `ferrocup_java_syntax`, so that a reader of the tree, which may not depend on the parser, can name it                                                                                                                                                                                                                   | Decided by the maintainer; recorded in the design document for the syntax tree    |
| A run of operators of one precedence, a chain of `else if`, and a chain of calls and selections are each one node of the tree, so a long chain is not deep                                                                                                                                                                                    | The architecture document                                                         |
| The limit on nesting depth is 1,000 nodes, and the stack is 64 MiB. Both were set after measuring what they cost, on macOS, Linux and Windows                                                                                                                                                                                                 | The architecture document                                                         |
| Ferrocup reads Java 8 through the newest release that is generally available. A file is read as one Java version. Something newer than that version is an error that names the version it needs. Preview features are not supported                                                                                                           | [The product document](../product.md#java)                                        |
| A file with a syntax error is reported and left as it is, and no rule runs on it. In an editor, the syntax errors of a Java file are not marked on its text                                                                                                                                                                                   | The product document                                                              |
| A position is a `u32` byte offset. A file that isn't UTF-8, starts with a byte-order mark or is too large is refused before it is read as Java                                                                                                                                                                                                | The architecture document                                                         |
| No `unsafe` code. Library crates never panic, print or exit, and return typed errors. A debug assertion is the one exception: it may check what a crate already promises. Each dependency is approved by the maintainer                                                                                                                       | The architecture document                                                         |
| Properties 1, 2 and 3 are what the parser must get right                                                                                                                                                                                                                                                                                      | [The architecture document](../architecture.md#how-correctness-is-shown)          |
| What is compared with javac is whether each input is accepted or rejected at each version. Only javac's parser is meant: an error that javac finds after parsing is not compared. Where both accept, the tokens and the shape of the tree are compared as well                                                                                | Decided by the maintainer; recorded here                                          |
| A construct that needs a newer Java version than the file's is an error of Ferrocup's parser even where javac finds it only after parsing, wherever the file's text alone shows it. So is the syntax of a preview feature, which javac's parser may read and javac reject later. Each such case is listed as a difference from javac's parser | Decided by the maintainer; recorded here                                          |
| The rule that every thread is started with `STACK_SIZE` is about the threads of `ferr`. A check that does not ship, such as the fuzz target or the measurement of the stack, may parse on a thread of another size that it works out from the constant                                                                                        | [The architecture document](../architecture.md#rules-that-hold-everywhere)        |
| The count of looks is behind the feature `count-looks`, which the checks turn on and nothing that ships does, because `parse` on the corpus was seen to be slower with it                                                                                                                                                                     | Decided by the maintainer; recorded here                                          |
| The text a tree holds is an `Arc<SourceText>`, so `parse` takes one                                                                                                                                                                                                                                                                           | Decided by the maintainer; recorded in the design document for the syntax tree    |
| Where javac and the Java Language Specification differ, Ferrocup follows javac, unless a design document decides a case the other way. Each case is raised with the maintainer and written down                                                                                                                                               | [The architecture document](../architecture.md#how-correctness-is-shown)          |
| The comparison runs at Java 8, 11, 17, 21 and 25, and at the newest release, now 27                                                                                                                                                                                                                                                           | [The roadmap](../roadmap.md#2-java-syntax)                                        |
| An outside tool is run, never read, and every known difference from it is written down with its reason                                                                                                                                                                                                                                        | The architecture document                                                         |
| Fuzz targets are built on `libfuzzer-sys` and run by `cargo-fuzz`, in the workspace for nightly Rust under `tools/`. A target arrives in the first change of what it covers, and runs for 30 seconds during work and 3 minutes before it is done                                                                                              | [The architecture document](../architecture.md#how-fuzzing-is-done)               |
| Snapshot tests use `expect-test`, and property tests use `proptest`                                                                                                                                                                                                                                                                           | The roadmap, milestone 1                                                          |
| Ferrocup at a Java version does what the javac of that version does, and not what a newer javac does when `--release`, `--source` or `--target` names that version. Where the two are known to differ, the version's own javac is followed and the difference is written down                                                                 | The architecture document                                                         |
| At Java 8, `_` is not accepted as the name of a lambda's parameter, because the javac of Java 8 rejects it. javac 27 with `--release 8` accepts it, and it is not the measure                                                                                                                                                                 | Decided by the maintainer; recorded here                                          |
| `_` is a contextual keyword, enforced by the parser like the others. The lexer gives it as an `Identifier` at every version                                                                                                                                                                                                                   | Decided by the maintainer; recorded in the design document for the syntax tree    |
| A SUB character at the end of a file is accepted by the lexer, as the byte and as a Unicode escape. The parser reports the escaped one where the javac of the file's version refuses it, which javac 27 does                                                                                                                                  | Decided by the maintainer; recorded here and in the design document for the lexer |
| On a platform where the release build parses input at the limit on a thread of the default size, the test that a thread of `ferr` has the large stack is run on a build with no optimization, and it is written down that the release build does not show it there                                                                            | Decided by the maintainer; recorded here                                          |

## Decisions

### One function reads a file, and it gives a tree for any text

```rust
pub fn parse(text: &Arc<SourceText>, version: JavaVersion) -> Result<Parsed, ParserBug>;

pub struct Parsed {
    pub tree: SyntaxTree,
    pub errors: Vec<SyntaxError>, // the lexer's among them, ordered by where each starts
    #[cfg(feature = "count-looks")]
    pub looks: u64,               // how many times the parser looked at a token
}
```

`SourceText` is `ferrocup_text`'s, so the text has already passed the checks of a file. It comes in
the shared form that the design document for the syntax tree gives the tree, because the tree keeps
the text it was parsed from: `parse` hands the builder a second handle to the same text, and copies
nothing. `parse` runs the lexer itself. `looks` is described below, and so is the thread `parse`
must be called on.

The crate depends on `ferrocup_text`, `ferrocup_java_version`, `ferrocup_diagnostics`,
`ferrocup_java_lexer` and `ferrocup_java_syntax`, and on nothing outside the workspace.

`Ok` comes back for every text, however broken. `Err` means Ferrocup itself is wrong: the parser
described a tree that the builder of `ferrocup_java_syntax` refused. The engine gives it back as its
own result for a failure of Ferrocup, never as a syntax error.

**Whether a file has an error is answered by `errors`, and by nothing else.** The tree carries a
mark as well, which the design document for the syntax tree describes: it is set for an error node,
for an error of the lexer and for a missing piece. It is not set for every error. A construct that
the parser finds to need a newer Java version or to be a preview feature, and each `Invalid` error,
are in `errors` and leave no mark. So a tree with the mark always comes with errors, and a tree
without it may still come with some. The mark lets a reader that has only the tree refuse what it
can see is broken. The engine decides on `errors`, as its design document says.

**Why:** taking the text, and not tokens, means no caller can pair a tree with tokens of another
text or another version. A refused tree is a typed error because a library crate does not panic, and
because showing it as a syntax error would blame the user's file for Ferrocup's mistake.

### The grammar records events, and the builder makes the tree

The grammar functions do not build nodes. They record three kinds of event in one list: a node
starts, a token is read, a node finishes. Two things make that list enough for Java:

- **A node's kind is given when it finishes.** A type's annotations are read before it is known
  whether the type is a primitive type or a class type.
- **A finished node can be wrapped by a node that starts where it starts.** `a.b` is read by reading
  `a`, and then opening the node for `a.b` around it. The start event of `a` records how far ahead
  its wrapper's start is.

The list is only appended to, and a start event is filled in once. Nothing is removed from the
middle, inserted, or walked backwards.

When the grammar is done, one loop replays the events into the builder of `ferrocup_java_syntax`:
start a node of a kind, add the next token with its kind, finish a node, and finish the tree. Where
the grammar reported a missing piece, the replay also asks the builder to mark the node that is open
there. The parser asks nothing else of the builder. The builder checks that the tree covers every
byte. The parser does not check it a second time.

A token is handed to the builder with the kind the grammar read it as. A word that is a keyword only
in some places, such as `record`, is a name to the lexer. Where the grammar reads it as a keyword,
the tree holds it as that keyword, so no reader decides it again. Two or three `>` in a row are a
shift operator in an expression and closers of type arguments in a type, by the Java Language
Specification's rule for `>` in a type context. Only the parser knows which it is reading. The lexer
gives each `>` as a token of its own, so nothing is split: where the grammar reads a shift operator,
it takes the two or three tokens one after another, and they stay separate tokens in the tree. A
typed view gives the run as one operator, as the design document for the syntax tree says.

**Why:** wrapping is what lets a parser that never goes back open a node around what it has already
read, such as the one node of a chain around its first part. The alternative is to build nodes
directly and move them when a wrapper turns up, which is the backtracking the architecture document
rules out, done in the tree.

### Whitespace and comments are placed by one rule

The grammar never sees whitespace, line terminators or comments. The builder places them as the
replay goes, by the rule that the design document for the syntax tree also gives:

- **They go into the node that is open when the next token of the grammar comes.**
- **Before a node's first token, they go into the node around it.**
- **The root takes what comes before the file's first token and after its last.**

So every node but the root starts and ends on a token the grammar read, and a comment before a
declaration is outside the declaration. A token the lexer could not read is placed the same way. The
lexer has reported it, and the grammar passes over it.

**Why:** one rule, applied in one loop, cannot lose or repeat a token. It is also what the design
document for where a comment belongs builds on: the node a comment lies in is the innermost node
around it.

### No node is empty, and nothing is invented

A node is finished only if a token was read since it started. Otherwise it is given up, and the
error that was reported stands for it. A missing token, such as a `;`, is reported and left out. A
missing child, as in `int b = ;`, is absent from the tree.

**Why:** an invented token would be a byte that is not in the file, which the tree cannot hold. An
empty node has no place in the text, so nothing could say where it is.

### Tokens are read through one door, and the door counts

The grammar reads tokens through one small type, which holds the tokens that are not whitespace or
comments. Every look at a token, whether to read it or to look ahead, adds one to a counter.
`Parsed::looks` is the total.

The counter and `Parsed::looks` are there only with the feature `count-looks`. The crate's own tests
and the fuzz target turn it on, and nothing that ships does. The benchmarks leave it off, so that
they time the parser that ships.

**Why:** "linear" needs a number that is the same on every machine, which a time is not. A lookahead
that runs over the rest of the file at each step shows up as a count that grows four times when the
file doubles. The maintainer decided that the count stays in every build unless `parse` on the
corpus is seen to be slower with it, twice, by more than one part in a hundred.
[The first benchmarks](../benchmarks.md) saw it slower by about 5 in a hundred, in both orders, so
it is behind a feature.

The counter sees looks at tokens and nothing else. The rest of the work is kept linear by its shape:
the event list is only appended to, the two tables below are each made in one pass, and the replay
is one loop.

### Decisions come from the tokens ahead, never from trying

Where the grammar has to choose between two readings, it chooses from tokens it has not read yet,
and then reads once. It never reads one way, fails, and reads again. A wrong choice in broken code
then costs one local error, and no work is done twice.

Looking ahead takes three forms, and no other:

1. **A fixed number of tokens.**
2. **A jump through a table.** Two tables are made before the grammar runs, each in one pass over
   the tokens with a stack:
   - for each `(`, `[` and `{`, the token that closes it, or none;
   - for each `<`, where the type arguments that would start there end, or none. Type arguments hold
     only names, `.`, `,`, `?`, `extends`, `super`, `&`, primitive types, `[]`, annotations and
     other type arguments, so any other token ends the attempt.
3. **A scan over the shape of a type** that the grammar is about to read: its names, dots and
   dimensions, with annotations' arguments and type arguments jumped through the tables. It builds
   nothing, and it stops at the first token a type cannot hold. It stops right after a `void` too,
   which is no type (4.1), so `void[]` and `void.A` start no record pattern. javac's parser refuses
   both.

What reads brackets or type arguments ends where the table says that they end, and puts what is left
before that into an error node. So the grammar comes to the token it saw behind them, whatever is
wrong in them, as in `A<B, <C>>::d`. A scan that goes further than the reading would be a mistake in
the grammar. Where the reading depends on such a token, a debug assertion checks that it has come
there. A release build reports the token as missing, and so gives a tree all the same.

**Why:** with the tables, asking "is this `<` the start of type arguments?" or "what follows the
matching `)`?" costs the same however far away the answer is, and however often it is asked. The
alternative is a scan that gives up after a fixed number of tokens. It keeps the work linear, but
then a long, valid list of type arguments is read as a comparison, and what a file means depends on
a number in the parser.

### Where looking ahead is hardest

Each row is read as the Java Language Specification's grammar says. Where the grammar leaves a
choice, or the choice only shows in code that is wrong, javac is run and its reading is kept as a
test.

| Place                                              | The choice                                                              | How it is made                                                                                                                                                                                                                                                                                                                                                            |
| -------------------------------------------------- | ----------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `(` in an expression                               | A lambda (section 15.27), a cast (15.16), or a parenthesized expression | Jump to the `)`. If `->` follows it, a lambda, but for the `case` row below. Otherwise scan the inside as a type. It is a cast if a type in it ends in `>` or `]`, or if the last one is primitive. Any other type, such as `(a)` or `(a & b)`, is a cast only if the token after the `)` can start the operand section 15.16 allows there, so `(a) - b` is a subtraction |
| A name followed by `<` in an expression            | Type arguments or a less-than                                           | Ask the table where the type arguments end. They are type arguments if `::`, `.` or `[` `]` follows, as before a method reference (15.13). Otherwise it is a less-than. After `.`, `::` or `new`, a `<` always starts type arguments (15.12, 15.9)                                                                                                                        |
| The start of a statement in a block                | A local variable declaration (14.4) or an expression statement (14.8)   | A modifier or an annotation means a declaration. Otherwise scan the shape of a type. If a name or `_` follows it, a declaration                                                                                                                                                                                                                                           |
| `yield` at the start of a statement, from Java 14  | A `yield` statement (14.21) or a name                                   | By the token after it, as the paragraphs below the table say                                                                                                                                                                                                                                                                                                              |
| After `case` (14.11.1)                             | A constant, which is an expression, or a pattern (14.30)                | Scan the shape of a type. A name or `_` after it means a type pattern. A `(` after it means a record pattern or a call, told apart by whether the first thing inside is itself a pattern. Empty parentheses are a record pattern's if a `,`, a `:`, a `->` or a `when` comes after them                                                                                   |
| `->` in a `case` label or its guard                | The end of the label, or the start of a lambda                          | At the top level of the label or guard, the end. Inside arguments and bodies that open within it, a lambda may start, and anywhere in a guard one whose parentheses can only hold parameters                                                                                                                                                                              |
| A word that is a keyword only in some places (3.9) | The keyword or a name                                                   | A keyword only where the grammar has that keyword and the next tokens confirm it. `non-sealed` is `non`, `-` and `sealed` with nothing between them                                                                                                                                                                                                                       |

The javac of each version from 14 to 27 was run on `yield` with each token after it. It starts a
statement before a literal, a name, `+`, `-`, `new`, `switch`, `this` and `super`, and before `++`
and `--` unless a `;` comes after them, as `yield++;` counts up a variable. It does so before `!`
and `~` only from Java 17, before a primitive type and `void` from Java 21, and before `_` from
Java 24. Whether it is one before a `(` is decided by what the parentheses hold. Before every other
token it is a name. Ferrocup does what the javac of the file's version does.

Run on javac 27.0.1.1, the readings in the first two rows are javac's: `(a) - b` and `(a) + b` are
arithmetic, `(a) (b)` and `(Runnable) () -> {}` are casts, `a < b > c` is two comparisons, and
`A<B>::m`, `A<B>.C::m` and `A<B>[]::new` are method references on a type with arguments. No class
literal is one: javac's parser rejects `A<B>.class` and `A<B>[].class`, at 8 and at 27.

The javac of each version from 8 to 27 was also run on what the parentheses of a `yield` hold. From
Java 14 it starts a statement with one before a `(`, but for empty parentheses, and parentheses with
a comma that is inside no other parentheses. One in brackets or braces counts, as in
`yield (new int[]{a, b});`. From Java 23 a comma does not count either that comes after a `<`, until
a `>` comes, so `yield (new A<B, C>());` is a call up to Java 22, which is an error, and a statement
from Java 23. The `<` and the `>` may be anywhere in the parentheses, and need not be of type
arguments. A single `>` ends it, however many `<` came before, and the tokens `>>`, `>>>` and `>=`
(3.12) do not. So `yield (A<B<C<D>>, E>) f;` is a statement, and `yield (A<B<C>, D>) e;` and
`yield (A<B, C<D>, E>) f;` are errors from Java 14 on, though they are statements by section 14.21.
Ferrocup follows javac in all of it. What comes after the `)` matters only if it is a `->`, before
which the parentheses are the parameters of a lambda, and `yield` starts a statement.

A call of a method named `yield` with nothing before it is an error from Java 14, as section 14.21
has it. A cast to `void`, such as `(void) a`, is accepted by javac's parser from Java 9, and
Ferrocup's does the same. A type in `a.new`, unlike one after `new`, is one name with no `.` (15.9).

An `instanceof` cannot be followed directly by an operator that holds its operands more closely, as
in `a instanceof B + c`, or by one that assigns, as in `a instanceof B += c`: no production of
sections 15.20.2 and 15.26 has either. The parser of each javac accepts both all the same. From Java
14 for the first, and from Java 15 for the second, it applies the operator to the result. There
Ferrocup follows javac, and accepts them. Before, javac applies it to the type, and refuses that
after parsing, so Ferrocup reports `OperatorAfterTypeTest`. It reports that up to Java 14 as well
for a `>=` right after the `>` of the type, as in `a instanceof B<C>>=d`, which the javac of those
versions refuses.

Three more forms that no production has are read by javac's parser, and are errors in Ferrocup.

- Type arguments before a field. Section 15.12 has them before a method alone. Every javac takes one
  with `this`, `super`, `class`, `new` or more type arguments after it, as in `a.<B>c.<D>e()`, and
  that of Java 8 and 9 also takes one with a name after it, as in `a.<B>c.d()`. The error is
  `TypeArgumentsWithoutCall`.
- Annotations before an index, as in `a[1] @B [2]`. Section 15.10.3 has none, and javac's tree
  leaves them out. The error is `AnnotatedIndex`.
- A `>=` that ends type arguments and assigns, as in `a instanceof B<C>=d`. It is one token (3.5).
  The error is `TypeArgumentsBeforeEquals`.

A wildcard is no type argument of a method or a constructor that is called or referred to, or of the
class of an inner object, as in `a.<?>b()`, `<?>this()`, `A::<?>b`, `new <?>B()` and `a.new B<?>()`
(8.8.7.1, 15.9, 15.12 and 15.13). Every javac refuses each while parsing, and so does Ferrocup, with
the error `ExplicitWildcard`. Section 15.9 has no `new B<?>()` either, but javac refuses that one
only after parsing, so Ferrocup reads it. A wildcard further inside, as in `a.<B<?>>c()`, is fine.

A lambda is an operand, as javac's parser has it, though section 15.27 has it as a whole expression:
`a + b -> c` and `b -> {}.d()` are read. A `switch` with a value is an operand too, and nothing but
an operator can come after it, so `switch (a) {}.b()` is an error.

No constant expression is a lambda (15.29), so a program that compiles has none in a constant of a
label, outside a body or arguments. The javac of each version takes some there and refuses others,
by how the parameters are written: `case (b -> c):` up to Java 11, `case (int b) -> c:` up to Java
16, `case () -> b:` up to Java 19, and `case (() -> b):` at every version. Ferrocup has one rule for
every version. The first `->` that is in no brackets ends the label. A lambda before it, in
parentheses, in an index or in the middle of a `? :`, and parentheses that can only be a lambda's
parameters, are the error `LambdaInLabel`. Inside arguments, array values, annotations and bodies a
lambda is read. At Java 8 to 11, `case a -> b:` is a label with a lambda to javac, and Ferrocup
reports a rule that needs Java 14.

A guard is any expression (14.11.1), so a program that compiles may have a lambda in one, as in
`case B b when ((C) (int d) -> e).f() -> g();`. The javac of each version from 21 to 27 was run on
lambdas in the parentheses, the indexes, the arguments, the bodies and the operands of a guard.
Outside arguments, array values and bodies it reads one that has no parameters, or whose first has a
type, `var` or a modifier, and Ferrocup reads the same. It refuses one whose parameters are names
alone, as in `((C) d -> e).f()` and `((C) (d) -> e).f()`, though no section forbids it. Ferrocup
follows it there, with the error `LambdaInLabel`. That was found with a type pattern before the
guard. After a record pattern the javac of Java 21 and 22 refuses some guards that start with a `(`:
one with a lambda in those parentheses, such as `case B(C c) when ((D) () -> e).f() -> g();`, and
one that has what may be a lambda or type arguments, such as `case B(C c) when (d > 1) -> e();` and
`when (D) e`. That of 23 to 27 reads them. Ferrocup reads them from Java 21, as section 14.11.1 has
them.

A label is read in one way at every version, though before Java 21 no pattern can be in it. The
javac of Java 8 to 18 reads `case a():` as a call, and that of 8 to 16 reads `case a<b> c:` as two
comparisons. Ferrocup reads a pattern, and reports the version that it needs. Neither is a constant
(15.29), so no program that compiles has one. A label that goes on in a way no pattern does, as
`case a(b(), c):`, may get another error too. An `&` in what looks like type arguments, or a `?`
that starts none of them, as in `case a < b & c > d:`, makes it comparisons (4.5.1). At Java 8 `_`
is a name, so `case a(_):` is a call there.

From Java 17 on javac takes some constants for the start of a pattern and refuses the rest of them,
such as `case (a()):`, `case a() + 1:`, `case a.<B>c():` and `case (a), B b:`. No program that
compiles has those, but `case a < b ? c > d ? 1 : 2 : 3:` is a constant (15.29), and javac is wrong
to refuse it. Ferrocup reads each at every version. Before a `->`, parentheses that start with such
comparisons, as in `case (a < b ? c > d ? 1 : 2 : 3) ->`, are no parameters of a lambda, in a
constant or in a guard. javac takes them for parameters where they end after the second name, as in
`case B b when (c < d & e > f) ->`, and refuses that at every version, though a guard may be any
expression (14.11.1). Ferrocup refuses it too. The other way around, the javac of Java 21 to 23
refuses `case a<b>.c d:`, and that of 21 to 26 `case a<b>[] c:`, though 14.30.1 has both and javac
reads them after a `final`. Ferrocup reads them.

These errors of patterns are found while parsing, as javac's parser finds them: a modifier that is
not `final` (`ModifierOfPattern`), a modifier or an annotation of a record pattern
(`ModifierOfRecordPattern`), a `when` after anything but a pattern (`GuardWithoutPattern`), and a
`default` in a `case` that does not come right after a `null` (`DefaultInCase`). A label that mixes
constants with patterns, or has a `null` that is not first, is refused by javac only after parsing,
and Ferrocup accepts it from Java 21. So it does `var<A> b`, `var[] b` and `var(A b)` in a record
pattern, where javac's tree has no such type and Ferrocup's has a class named `var`.

Annotations before a method reference are on its type (15.13). javac's parser accepts them up to
Java 25 before anything that has a `::` after it, as in `@A b()::c`, and before `int[].class::a` at
every version. Ferrocup takes them where a type comes directly before the only `::`, and else
reports `AnnotatedExpression`. The other way around, section 15.13 has annotations after a `.` or
after type arguments, as in `A.@B C::d`, `A<B>.@C D::e` and `A<B> @C []::new`. javac takes none of
them as a value or an argument, and Ferrocup refuses them everywhere. The javac of Java 26 and 27
stops with an exception at an annotation before a class that is named with its outer one, as in
`@A B.C::d`, which Ferrocup reads.

A step after a method reference, as in `a::b.c()`, is in no production. javac's parser accepts it,
but refuses it at the start of a statement after a type with arguments, as in `A<B>::c.d();`.
Ferrocup accepts it everywhere, as the type of a method reference has to be found by a later step.

The parameters of a lambda follow the javac of each version, but for these, where javac's reading
depends on what comes first in the parentheses.

- A receiver, as in `(A a.this) -> b` at Java 8 and `(final A this) -> b` up to Java 10. Only a
  method has one, and the error is `ReceiverNotFirst`.
- `var` with dots or brackets that have an annotation before them, as in `(var a @B []) -> c`.
  Section 15.27.1 has neither, and the error is `InferredWithBrackets`, as it is without the
  annotation.
- Nothing before a comma, as in `(, a) -> b`, which javac accepts from Java 11.
- A type argument that is `void`, as in `(A<void> a) -> b`, which the javac of Java 8 refuses in the
  first parameter alone, and Ferrocup accepts, as every javac does elsewhere.
- Brackets after the name of the first parameter, when type arguments come right before it, as in
  `(A<B> c[]) -> d`. Section 15.27.1 has them, and Ferrocup reads them. No javac does, though it
  reads the same after a `final`, and in the second parameter.

### One grammar, read as the file's version reads it

The parser has one grammar, which holds the constructs of every supported version. A file that uses
a construct newer than its version is read as that construct, and gets the error below.

The file's version changes how code is read only where the same text is valid at two versions and
means two things. The list of such places is closed, and today it has four entries:

- **`yield`.** Before Java 14, `yield(1);` calls a method and `yield x;` declares a variable. From
  Java 14 both are `yield` statements. javac 27.0.1.1 reads them so at 13 and at 14, and accepts all
  four.
- **`var`.** Before Java 10, `var` is a name like any other: `var x = f();` declares a variable
  whose type is named `var`, and `(var x) -> x` has a parameter of that type. From Java 10 the first
  is a variable whose type is inferred (JEP 286), and from Java 11 so is the second (JEP 323). javac
  27.0.1.1 accepts the first at 9 and at 10 and the second at 9 and at 11, and it gives the type a
  tree of one kind at 9 and of another kind from the later version.
- **`_`.** At Java 8, `_` is a name: `int _ = 0;` declares a variable called `_`, and `_ + 1` reads
  it. From Java 22 the first declares a variable with no name (JEP 456), and the second is an error.
  From Java 9 to 21 both are errors. javac 27.0.1.1 gives `int _ = 0;` a tree of the same shape at 8
  and at 22.

  A lambda's parameter is the one place where `_` is no name at Java 8. `_ -> 0` and `(int _) -> 0`
  are errors there, as the maintainer decided, because javac 1.8.0_502 rejects both. From Java 22
  each has a parameter with no name. javac 27.0.1.1 with `--release 8` accepts both, and it is not
  the measure: the comparison runs the javac of Java 8.

  Each version's own javac was run on `_` as the name of a class, a field, a method, a label, a type
  parameter, a part of a package's name, a local variable, a method's parameter, a `catch` parameter
  and a lambda's parameter, and as a pattern: javac 1.8.0_502, 17.0.17, 21.0.11, 23.0.2 and
  27.0.1.1. At 8 every one but the lambda's parameter and the pattern was accepted. At 17 and 21
  none was. At 23 and 27 the local variable, the `catch` parameter, the lambda's parameter and the
  pattern were accepted, and the rest were errors.

  The maintainer decided that `_` is a contextual keyword, enforced here like the others. The lexer
  gives it as an identifier at every version. At Java 8 it stays one, and from Java 9 the tree holds
  it with the kind `Underscore`. What is reported for it:

  - At Java 8, `_` is a name wherever a name goes, with no error, but for a lambda's parameter.
    javac 8 warns there, and this parser reports only errors.
  - A lambda's parameter named `_` is the error that names Java 22, from Java 8 to 21.
  - A local variable, a resource of `try`, a `catch` parameter or a pattern named `_` is the same
    error, from Java 9 to 21.
  - From Java 9, `_` anywhere else is an error that says `_` is a keyword and cannot be a name. It
    names no version, because no version allows it there.
  - From Java 22, a local variable, a resource of `try`, a `catch` parameter, a lambda's parameter
    and a pattern may be `_`, and then have no name. A local variable that is `_` must have an
    initializer, unless it is the variable of an enhanced `for`, and has no array brackets right
    after it. javac's parser accepts brackets that have an annotation there, and Ferrocup's does
    too. `int _;` and `int _[] = null;` are errors. The javac of each version from 22 to 27 does
    this, and hand-written inputs hold it at 22 as well.

- **`record` in the body of a class or an interface.** Before Java 16, `record a() {}` is a method
  whose type is a class named `record`. From Java 16 it is a record. The javac of each version from
  8 to 27 was run on it: each reads it so, but for that of Java 14, where records were a preview
  feature. That one takes it for a record and refuses it, and Ferrocup reports there that a record
  needs Java 16. A member with type parameters after its name or with `implements` after its `)`
  cannot be a method, so it is read as a record at every version, and gets that error too. In a
  file, outside every class, nothing else starts like a record.

A new entry needs an input that javac reads without error in two ways at two versions, and a test on
each side of the change.

A rule that a version adds to what is rejected is not such a place. The code is read in the same
way, and gets an `Invalid` error from that version on. javac 27.0.1.1's parser rejects a class named
`var` from Java 10, one named `yield` from 14, one named `record` from 16, and one named `sealed` or
`permits` from 17. Before those versions it only warns. From Java 21 a `;` that stands alone before
an import is another: the javac of each version from 8 to 20 accepts `import a.B;; import c.D;`, and
that of each version from 21 to 27 refuses it, as section 7.3 does. One after the last import is
accepted at every version. A run of them gets one error, at the first.

The same words cannot stand as a type, from the same versions, as sections 3.8 and 3.9 have it. The
javac of each version from 8 to 27 refuses `var` as the type of a field from Java 10, `yield` from
14, `record` from 16, and `sealed` and `permits` from 17, alone or with brackets, and as a type
argument or a bound, and as the name of a type parameter. It accepts one with type arguments of its
own, as in `yield<A>`, one in a longer name, as in `yield.A` and `a.yield`, and one before brackets
that have an annotation. The type of a class literal is not held to this: `var[].class` is accepted
at every version. A field is the exception to the case with an annotation: the javac of each version
from 17 refuses `yield @B [] a;`, and `var @B [] a, b;` and `var @B [] a[];`, with nothing between
the name and the bracket, are refused from the version on that restricts the word. Ferrocup does the
same.

Two texts that no production of the specification has are read by javac's parser and refused by
javac later: type arguments after an array type, as in `A[]<B>`, and a name after a primitive type
or an array type, as in `int.A`. Ferrocup reports each as an error of its own, `ArgumentsOfAnArray`
and `MemberOfNoClass`.

A file that holds nothing but modifiers, of which the first is an annotation, such as `@A` or
`@A public`, is accepted by javac's parser at each version from 8 to 27. Whole, javac was run on it
at 17 and at 27, and accepts it too. No production has modifiers without a declaration, and one
after an import, or one that starts with another modifier, is refused by javac as well. Ferrocup
reports each of them, the first with an error of its own, `ModifiersAlone`.

A parameter with a `.` in its name is a receiver, and ends in its only `this`. Section 8.4 has one
name before the `.`, and javac's parser takes several, so Ferrocup does. That parser also accepts
three others: `A b.c` as the first parameter up to Java 10, `A b.c` as a later one or as the
parameter of a `catch` from Java 11 and as a component of a record, and `A b.this.c.this` as the
first one at every version. In a lambda it accepts `(A b.c) -> d` at Java 8 and from Java 11, and
`(b.c) -> d` at Java 11 to 20. Ferrocup reports each as `ReceiverWithoutThis`.

In a block the same words are refused a little differently, and Ferrocup follows the javac of each
version from 8 to 27 there too. `record` alone is still a type at Java 16, and `yield` in the
parentheses of a `for` or a `try` at Java 14 to 16, but not after a modifier, with brackets or with
several names. From Java 10, `var` alone is the type that is inferred, which has a node of its own,
`VarType`. `var a, b;`, `var a[];` and `var[] a;` are errors.

A class in a block that starts with `sealed` or `non-sealed` is an error at every version, as
section 14.3 has it. After another modifier, as in `final sealed class A {}`, javac's parser accepts
it from Java 17, and so does Ferrocup's. A declaration in a block may not start with a modifier of a
member, such as `static`. javac's parser accepts one after `final` or an annotation, and so does
Ferrocup's.

`sealed` and `non-sealed` are modifiers only before what javac's parser takes after them: another
modifier that a class may have, an annotation, `class`, `interface` or `enum`, and after
`non-sealed` also `@interface`. So `sealed record A() {}` is an error at each version, and
`sealed @B record A() {}` is none from Java 17.

They are modifiers before a pattern and before `module` too, where each is an error, and what looks
ahead there ends them where the reading of modifiers does. But `sealed @B []` may be a type instead,
and `non-sealed @B []::new` a name, a `-` and that type. javac's parser takes neither for a modifier
after an `instanceof` up to Java 15, at the start of a label up to Java 16, and in the parentheses
of a label at every version, as in `case a(sealed @B []::new)`.

The parser does not look at the file's name. A module declaration (section 7.7) is read in any file,
as javac's parser reads it. As the first declaration of a file, anything that starts with `module`
or `open`, after any annotations and modifiers, is one to javac's parser, at every version from 9,
so `module a;` is an error and no field. Later in a file only `module a {`, with `open` before it or
not, is read as one. It has to be the only declaration of its file, with no `;` before or after it
(`ModuleNotAlone`). An ordinary compilation unit, a modular one and a compact source file (section
7.3) are told apart by what the file holds.

A field or a method outside every class makes a compact source file (section 8.1.8). Its
declarations are children of the file, and no node stands for the class that the file declares
without a word. A type with a name after it starts one, and so do type parameters and `a() {`, but
`a();` and `a = b;` are no declarations. Section 7.3 also asks for a method in the file. javac
refuses a file without one after parsing, as it refuses one without a `main`, and Ferrocup reports
neither. A file with a package cannot have one (`PackageOfCompactSourceFile`), and a name with a `(`
after it is a method without a type, as there is no class whose constructor it can be.

**Why:** one shape for each construct means the typed views, the formatter and the rules have one
thing to read. The alternative is a grammar for each version. It gives a Java 11 file with a record
in it a tree of error nodes, where one error that names Java 16 says what is wrong. The closed list
exists because property 3 also compares the shape of the tree: reading `yield(1);` as a statement in
a Java 11 file would be a tree javac does not build for code it accepts.

### The error that names a version

Each construct that is newer than Java 8, and that a file's text alone can show, has an entry in one
table: what it is called in a message, and the first version that has it. Reading the construct in a
file of an older version reports `NeedsVersion`, with the construct, the version it needs and the
token that shows it. The paragraphs after the table give the two rows that have an exception, and
the one construct that has no row.

**It is reported once for each construct in a file,** at its first use.

| Construct                                                                               | From | Comes from  | javac 27's parser, one version earlier                                                         |
| --------------------------------------------------------------------------------------- | ---- | ----------- | ---------------------------------------------------------------------------------------------- |
| Module declarations                                                                     | 9    | Section 7.7 | Rejects                                                                                        |
| Private methods of interfaces                                                           | 9    | JEP 213     | Rejects. javac 8's own parser accepts it                                                       |
| A resource of `try` that names a variable                                               | 9    | JEP 213     | Rejects                                                                                        |
| `<>` with an anonymous class                                                            | 9    | JEP 213     | Accepts                                                                                        |
| `var` for a lambda's parameters                                                         | 11   | JEP 323     | Rejects at 10. At 8 and at 9, `var` there is a type name                                       |
| `switch` expressions, `case ... ->`, several constants in one `case`                    | 14   | JEP 361     | Rejects each                                                                                   |
| Text blocks, which the lexer finds                                                      | 15   | JEP 378     | Rejects                                                                                        |
| The escape sequence `\s`, which the lexer finds                                         | 15   | JEP 378     | Rejects                                                                                        |
| Records                                                                                 | 16   | JEP 395     | Rejects                                                                                        |
| A pattern after `instanceof`                                                            | 16   | JEP 394     | Rejects                                                                                        |
| Local enums                                                                             | 16   | JEP 395     | Rejects, with an error that names no version. The javac of 8 to 15 accepts one with a modifier |
| Local interfaces                                                                        | 16   | JEP 395     | Accepts                                                                                        |
| Static members of inner classes, but for a `static final` field that has an initializer | 16   | JEP 395     | Accepts                                                                                        |
| Sealed classes: `sealed`, `non-sealed` and `permits`                                    | 17   | JEP 409     | Rejects                                                                                        |
| Patterns in `switch`, guards, and `case null, default`                                  | 21   | JEP 441     | Rejects                                                                                        |
| `case null` alone                                                                       | 21   | JEP 441     | Accepts                                                                                        |
| Record patterns                                                                         | 21   | JEP 440     | Rejects                                                                                        |
| Unnamed variables and patterns                                                          | 22   | JEP 456     | Rejects at 9 and at 21. At 8, `_` is a name, but not of a lambda's parameter                   |
| Module imports                                                                          | 25   | JEP 511     | Rejects                                                                                        |
| Compact source files                                                                    | 25   | JEP 512     | Rejects                                                                                        |
| Statements before `this(...)` or `super(...)` in a constructor                          | 25   | JEP 513     | Accepts                                                                                        |

The last column was found by running javac 27.0.1.1 with its option to act as an older version, on
inputs written for this document. The version's own javac is the measure, and it can differ, as the
row on private methods shows. So the change that builds a row runs the javac of the version before
it, and corrects the column where that one answers otherwise. Java 26 and 27 add no row. Oracle's
list of the language's changes by release names one change for each, the same preview feature, and
nothing permanent.

Where the column says "Accepts", javac finds the construct after parsing, if at all. Ferrocup
reports it while parsing whenever the file's text alone shows it, and each such case is written down
as a difference from javac's parser. A construct that needs names or types to be recognized is not
reported.

Two rows have versions where the same text is older Java, and gets no error:

- **`var` for a lambda's parameters** is reported at Java 10 alone. At Java 8 and 9 `var` is a name,
  so `(var x) -> x` is correct there, as the list of readings above says.
- **Unnamed variables and patterns** are reported from Java 9 to 21. At Java 8 `_` is a name, so
  `int _ = 0;` is correct there. A lambda's parameter named `_` is reported at Java 8 as well.

Two constructs are narrower than their names:

- **`var` for a local variable,** which Java 10 added (JEP 286), has no row. Before Java 10 the same
  text declares a variable of a type named `var`, so a file's text never shows the newer construct.
- **A static member of an inner class** is not reported when it is a `static final` field with an
  initializer. Before Java 16 an inner class may declare a static member that is a constant variable
  (sections 8.1.3 and 4.12.4 of the Java Language Specification for Java 8), and whether a field is
  one needs names: its initializer may name another constant, and its type may be a class called
  `String`. Whole, javac 27.0.1.1 as Java 8 and as Java 15 accepts
  `static final long serialVersionUID = 1L;` and `static final int X = Y + 1;` in an inner class,
  and rejects there a static method, a static field that is not `final`, a static initializer, a
  static member class and `static final Object O = null;`. Ferrocup reports the first four of those,
  and a `static final` field with no initializer.

A token that is newer than the file's version gets the same error: a text block, and the escape
sequence `\s` in a literal. The lexer finds it, as its design document says, reports it on every
such token, and says which of the two it found. The parser turns each into its own `NeedsVersion`
with that construct, so that a reader sees one shape, and keeps only the first for each construct.

**Why:** the product document promises the error for something newer than the file's version, and
does not limit the promise to what javac's parser happens to check. Reporting once for each
construct is what javac does: several `case ... ->` rules in a Java 8 file gave one error. The usual
cause is a wrong version in `ferrocup.toml`, and then one line for each construct says everything,
where one line for each use would bury it.

### An escaped Ctrl-Z at the end of a file is an error from Java 27

The lexer gives a SUB character at the end of a file as white space, whether it is the byte or a
Unicode escape. The maintainer decided that the parser reports the escaped one where the javac of
the file's version refuses it.

The javac of Java 27 refuses it, and the javac of each version from 8 to 26 accepts it, each run as
itself, so the error starts at Java 27. The byte is accepted at every version.

The error says that a Ctrl-Z written as an escape cannot end a file, and it names no version.
Section 3.5 of the specification reads as allowing the escape, so this is a place where Ferrocup
follows javac and not the specification, and it is written down as one.

**Why the parser and not the lexer:** the lexer gives the same tokens at every version, apart from
what the table in its design document lists. A rule that depends on the version is enforced here,
with the others.

### The syntax of a preview feature is an error

The comparison runs javac with preview features off. Syntax that javac's parser rejects without
them, Ferrocup rejects, as property 3 asks. Where javac's parser reads the syntax of a preview
feature and javac objects only after parsing, Ferrocup reports it while parsing all the same,
wherever the file's text alone shows it. javac 27.0.1.1's parser accepts `o instanceof int i`, and
Ferrocup's does not. Each such case is written down as a difference from javac's parser.

The error is `Preview`, a kind of its own. It says that the construct is a preview feature, and that
Ferrocup does not support preview features. It names no version, because a preview feature belongs
to none. It is reported once in a file for each of the two places below, as `NeedsVersion` is, and
stands instead of it. Java 27 has one preview feature, primitive types in patterns, `instanceof` and
`switch` (JEP 532, and section 1.5.2 of the Java Language Specification for Java 27). A file's text
shows it in two places:

- a primitive type after `instanceof`, with a variable or without, as in `o instanceof int i`;
- a type pattern with a primitive type as a `case` label, as in `case int i ->`.

javac's parser alone accepted each at Java 21 and at each version from 23 to 27, and javac refused
each after parsing: as a preview feature from 23, and at 21 as a type that is not allowed there.
Ferrocup gives its one error at every version. A primitive type inside a record pattern is no sign
of the feature, because `R(int x)` is permanent from Java 21, and a `switch` on a `long` needs types
to be seen. Neither is reported. The list is made again for each new release, from the same two
sources.

**Why:** the maintainer decided that what javac rejects after parsing, Ferrocup's parser rejects
wherever the file's text alone shows it, and the product document says that preview features are not
supported. A file that javac would not compile is then never formatted as if it were sound. The
grammar of a preview feature can also change in the next release.

### A syntax error says what and where

```rust
pub struct SyntaxError { pub range: TextRange, pub kind: SyntaxErrorKind }

pub enum SyntaxErrorKind {
    Lex(LexErrorKind),                                   // what the lexer found
    Expected { expected: Expected, found: Option<Found> },
    NeedsVersion { construct: Construct, version: JavaVersion },
    Preview { construct: PreviewConstruct },                    // the syntax of a preview feature
    TooDeep,                                             // the nesting limit
    Invalid(Rule),                                       // a rule javac's parser enforces
}
```

- **Something missing** is reported at an empty range at the end of the token before it. The marker
  then sits after `1` in `int a = 1`, not on the next line's first word.
- **Something unexpected** is reported at that token.
- **`Invalid`** is for what the grammar can read but javac's parser still rejects, such as a
  modifier written twice, which javac 27.0.1.1's parser rejects. Each rule names the section of the
  specification it comes from. All are found while reading. A rule that only the finished tree shows
  would be found by a pass over it, which is a loop and not a recursion, and as a tree is never
  changed after it is built, its error would be in `errors` and leave no mark on the tree. No rule
  needs that pass yet, so it arrives with the first that does.
- **One mistake gets one error.** After an error, nothing more is reported until a token has been
  read in the ordinary way. At a token the lexer has already reported, the parser adds nothing.
- **Only errors are reported.** javac's parser also warns, for example about `yield` as a name
  before Java 14. Ferrocup does not repeat javac's warnings.

Each kind gives its own words, and this crate turns a `SyntaxError` into the one form of
`ferrocup_diagnostics`, so the wording of a syntax error has one home.

**Why:** the comparison with javac is on whether a file is accepted, not on where an error is, so
the place can be the one that reads best.

### Recovery keeps reading, and promises little about the tree

Most of Java's grammar is lists: members, statements, arguments, parameters, labels, imports. A list
knows its closer, what can start an item, and a set of tokens that the constructs around it are
waiting for. A list in brackets that nothing closes waits for more: a `{`, a `throws`, a keyword
that only a statement or a label starts with and a modifier that only a member has end it too, as in
`if (a(b { c(); }`.

- **A token that can start no item, and is in that set or closes a bracket around the list,** ends
  the list. The missing closer is reported, and the construct around the list goes on from there.
- **Any other token that can start no item** goes into an error node, with the tokens after it, up
  to one that can start an item or is in the set. One error is reported, at the first. A bracketed
  group in the run is skipped whole, through the table of closers, so a stray `(` does not swallow
  the rest of the file. Where the items are declarations, directives, statements or labels, a `;`
  ends the run and is in the error node, and so does a group in braces, as an item most often starts
  after either.
- **A token that can start a member and never a statement,** such as an access modifier, ends a
  block that was left open, so that the members after a lost `}` are still read as members. A method
  with a body or a `throws` does so as well. A block may have been left open when the table of
  closers has nothing for one of the braces around the place. Where each has its closer, as in
  `{ public int a; }`, the token is skipped as any other is, because to end the block there would
  leave a `}` too many.
- **Every loop reads a token or ends.** A loop that did neither is a bug. A debug assertion catches
  it, and in a release build the loop puts the token in an error node and goes on, so a bug in
  recovery costs a spare error and never a hang.

An error node is one kind of node. It holds tokens, and nodes that were finished before the error.

Recovery is for two things: reporting each separate mistake of a file in one run, and keeping the
promise that any text gives a tree. No reader lays out or lints a file with a syntax error, so this
document promises nothing about the shape of a tree that holds one, beyond its text. A marking of
which part of a tree an error touches is not built. It arrives with the first reader that needs it.

**Why:** recovery at lists follows the structure Java code has, and a set handed down from the
enclosing constructs stops an inner list from eating an outer one's closer.

### A chain is read in a loop

A run that repeats at one level is read by a loop, not by a function that calls itself: operators of
one precedence level, selections and calls after a primary, `else if` after `else if`, prefix
operators and casts before an operand, and the items of every list. A chain of 100,000 `+` uses no
more stack than a chain of two.

### The limit bounds the depth of the tree

The limit is on how deep nodes nest in the tree, counted in nodes, with the root at depth 1. It is
not a count of the parser's own calls.

The parser keeps, for each open node, the height of its tallest finished child. Starting a node
checks the number of open nodes. Wrapping a finished node checks that number plus the height of what
is wrapped, because a wrapper makes the tree deeper than any node that was ever open.

A node of the grammar may be at depth `NESTING_LIMIT` less one at most. The last level is kept for
one error node. At the first node that would be deeper, parsing stops: one `TooDeep` error is
reported at the token that would have started the node, the rest of the file's tokens but the
end-of-file token go into one error node inside the innermost open node, and the open nodes are
finished. The root takes the end-of-file token, as it always does. No tree is deeper than the limit.

A wrapper that is refused leaves what it would have wrapped in the node around it. That is right for
an expression, which stands there without the wrapper too. The type of a method reference (section
15.13) stands in no node but its chain, so the chain is opened before the type is read.

**Why bound the tree:** the stack is not grown, so every piece of code that recurses over a tree
needs the bound, not only the parser. A bound on the parser's calls would not give it: a loop reads
a run of prefix operators or casts with no call for each, and each of them is a level of the tree.

**Why stop:** a file with a syntax error is left as it is whatever else is in its tree, so reading
on would buy only more errors, in a file whose first problem is that Ferrocup will not read it.

Chains are shallow in the tree as well as in the parser. A run of operators of one precedence, a
chain of `else if`, and a chain of calls and selections are each one node, as the architecture
document says, and the design document for the syntax tree says what the children of each are. So a
chain of any length adds one level to the tree.

The limit is a difference from javac, and the design document for the comparison says so. Run on one
machine, javac 27.0.1.1's parser read 10,000 chained calls and a chain of 10,000 `+`, which Ferrocup
reads too, because a chain is not deep. It read 2,000 nested blocks and 1,000 nested lambdas, and
overflowed its own stack at 3,000 blocks and at 2,000 lambdas.

### The caller gives the thread

`parse` recurses, so it is called on a thread that was started with `STACK_SIZE` bytes of stack.
`STACK_SIZE` is the one constant that the architecture document asks for. It lives in
`ferrocup_java_syntax`, as the design document for the syntax tree says. `parse` starts no thread,
takes no value that stands for one, and checks nothing about the thread it is on.

A caller that breaks the rule is a bug in Ferrocup. The playground is the one exception, because a
browser sets the size of its stack: [its design document](playground.md) says how it handles an
overflow. On a thread with a smaller stack, `parse` still works on every ordinary file, and the
nesting limit still bounds how deep it goes. A file nested close to the limit may then overflow the
stack, which ends the process. Nothing in this crate catches that. What holds the rule is the test
of the built binary on deeply nested input that the architecture document asks for: it runs `ferr`
on input at the limit, on the threads that `ferr` itself starts. That test belongs to the design
document of each command that parses.

### The limit and the stack are set by measuring

`NESTING_LIMIT` is 1,000 nodes and `STACK_SIZE` is 64 MiB. They are set by these rules:

- **The limit is at least four times the deepest tree in the corpus.**
- **The stack is at least twice what a debug build uses** to parse, and then to walk by recursion, a
  tree at the limit, for the construct that uses the most stack for each level, on Linux, macOS and
  Windows.
- **Stack use is measured without `unsafe`:** a child process parses on threads of smaller and
  smaller stacks until one overflows. A child is used because an overflow ends the process.
- **Input at the limit must overflow a thread of the default size,** in the release build, on Linux,
  macOS and Windows. The test of the built binary shows that a thread was started with `STACK_SIZE`
  only if the same input ends a thread that was not. The change confirms it on each platform. Where
  it does not hold, the test of the built binary is run there on a build with no optimization, whose
  frames are larger, and this document then says that the release build does not show it on that
  platform. The maintainer decided this.

`just parser-limits` measures both and fails where one of the first two rules does not hold. It
measures the parsing of each construct that nests, and a walk by recursion over its tree, in steps
of 16 KiB. A real reader that recurses may use more for each level than that walk, so the design
document for it says how its own use is checked. The recipe also runs the tests of the built
`ferr fmt` and the built `ferr lsp` at the limit, on a build with no optimization.

The deepest tree of the corpus, which is one project so far, has 31 levels. The limit is 32 times
that, so the first rule holds.

This is the stack that parsing code at the limit uses, for the construct that uses the most. That is
a parenthesized expression or a lambda, or one of them around a method reference:

| Platform                      | No optimization | The build for development | The release build |
| ----------------------------- | --------------: | ------------------------: | ----------------: |
| macOS 27.2 on ARM64           |       6,608 KiB |                 1,760 KiB |         1,456 KiB |
| Linux, Debian 12 on ARM64     |       6,624 KiB |                 1,776 KiB |         1,408 KiB |
| Linux, Ubuntu 26.04 on x86-64 |       6,128 KiB |                 1,584 KiB |         1,456 KiB |
| Windows Server 2025 on x86-64 |       6,480 KiB |                 2,000 KiB |         1,808 KiB |

The walk used 592 KiB at most with no optimization, on Windows, and no more than 128 KiB, the least
that was tried, in the two other builds. So the stack is 9.9 times the most that was used, and the
second rule holds on all three.

With no optimization, the code for x86-64 on macOS used 6,032 KiB. It ran on a Mac with ARM64,
through Rosetta, which stopped with an error of its own in the two other builds. They are not
measured for macOS on x86-64.

**The release build does not show the difference on any of the three.** It parses code at the limit
on a thread of the default size, which is 2 MiB for a thread that Rust starts. So does the build for
development, which is optimized a little. With no optimization the same code overflows such a
thread. So the recipe runs the test of the built binary on a build with
`CARGO_PROFILE_DEV_OPT_LEVEL=0`. It can show the difference only for a thread that `ferr` starts:
the main thread has 8 MiB on macOS and Linux, which is enough for that build too.

**In CI, `.github/workflows/parser-limits.yml` runs it** on Linux and Windows, for each push to
`main`, for each pull request that can change it, and by hand. On macOS `macos.yml` runs it, by hand
and every night when the newest commit on `main` has not passed it yet. It is no default check,
because it builds the parser three times, starts more than a thousand processes for each build, and
needs the network for the corpus. The numbers for Windows and for Linux on x86-64 come from it.

### The fuzz target

The target arrives with the parser's frame. Its input is a recipe: the first byte picks the Java
version and one of two modes. In one mode the rest of the bytes are the text, and an input that is
not UTF-8 is skipped. In the other each byte picks a piece of Java from a fixed list, so that the
fuzzer reaches deep into the grammar, and some bytes ask for a pair of brackets nested past the
limit.

For every input it checks that `parse` gives `Ok`, that the tree's text is the input, that the check
of a whole tree which the design document for the syntax tree describes passes, that no node is
deeper than the limit, that the errors are in order and inside the text, and that `looks` is at most
a fixed multiple of the number of tokens. The multiple is set from the first runs. It also makes the
map of comments for the tree and checks its rules, as the design document for where a comment
belongs asks.

It parses on a thread with a larger stack than `STACK_SIZE`, because a fuzzing build is instrumented
and its frames may be larger. So fuzzing cannot find an overflow at the real stack size. The tests
at the limit, below, are what hold that.

An input that finds a bug becomes a test, reduced by hand.

## How it is checked

The parser carries properties 1, 2 and 3 of
[the architecture document](../architecture.md#how-correctness-is-shown).

| Check                                                                                                                                                                                                                                                                                                                  | Against                                                                                                                                                      | Kind                                 |
| ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------ |
| Snapshots of the tree and the errors, for each part of the grammar and each rule of recovery                                                                                                                                                                                                                           | Expected output reviewed by hand                                                                                                                             | Default test                         |
| Each construct of the version table, read at the version before it and at its own. This covers the versions that lie between the compared ones                                                                                                                                                                         | Expected errors, from the table. javac's recorded answers for the hand-written inputs hold both versions too, as the design document for the comparison says | Default test                         |
| Each version-dependent reading, on both sides of its version                                                                                                                                                                                                                                                           | Expected trees                                                                                                                                               | Default test                         |
| Property tests: for any text, and for any run of pieces of Java, `parse` gives `Ok`, the tree's text is the input, no node is deeper than the limit, and the errors are in order and inside the text                                                                                                                   | The input                                                                                                                                                    | Default test                         |
| Linear work: for each hard place above, an input of 2,000 repeats and one of 4,000, where the second must cost less than two and a half times the looks of the first. One family repeats a lookahead that fails, such as `a<]`                                                                                         | The counter                                                                                                                                                  | Default test                         |
| Recovery loses no method: a class with each closing bracket in it taken away in turn still has all its methods, and an error                                                                                                                                                                                           | The class                                                                                                                                                    | Default test                         |
| The limit: each construct that nests, at the deepest level the grammar may reach with no error and one level deeper with exactly one, on a thread with exactly `STACK_SIZE`; and chains of 10,000 on a stack of 256 KB, too small for a function that calls itself for each; in the debug build that default tests use | Expected errors                                                                                                                                              | Default test                         |
| The comparison with javac on hand-written inputs, at each version their recorded answers hold                                                                                                                                                                                                                          | javac's recorded answers. The design document for the comparison                                                                                             | Default test                         |
| The comparison with javac itself: that the recorded answers are what it gives, then the corpus, and corpus files broken one token at a time, at each compared version                                                                                                                                                  | javac, run. The design document for the comparison                                                                                                           | Asked for                            |
| The run over the corpus: every file's tree gives back its text, and the largest number of looks for each token is held under a bound of 20. It was 13.2 when the bound was set                                                                                                                                         | The corpus                                                                                                                                                   | Asked for, with `just parser-limits` |
| The measurement of the stack and the deepest tree                                                                                                                                                                                                                                                                      | The rules above                                                                                                                                              | Asked for, with `just parser-limits` |
| The fuzz target, for 30 seconds while the parser changes and 3 minutes before a change is done                                                                                                                                                                                                                         | The checks listed with it                                                                                                                                    | Asked for                            |
| The benchmark for parsing                                                                                                                                                                                                                                                                                              | Earlier numbers                                                                                                                                              | Asked for                            |

## What was consulted

- [The product document](../product.md), [the architecture document](../architecture.md) and
  [the roadmap](../roadmap.md).
- The Java Language Specification: sections 3.9, 7.3, 7.7, 14.4, 14.8, 14.11.1, 14.21, 14.30, 15.9,
  15.12, 15.13, 15.16 and 15.27, and its rule for `>` in a type context. Sections 4.12.4 and 8.1.3
  of its edition for Java 8, for the static members an inner class may declare.
- JEPs 213, 286, 323, 361, 378, 394, 395, 409, 440, 441, 456, 511, 512 and 513, for the version each
  construct arrived in.
- Oracle's published list of the Java language's changes by release, in its editions for Java 26 and
  27, and section 1.5.2 of the Java Language Specification for Java 27, for what those two releases
  add and what is a preview feature.
- javac of Corretto 21.0.11, 25.0.1 and 26.0.1 and of Temurin 23.0.2, 24.0.2 and 27.0.1.1, run whole
  and through the public compiler interface to parse only, on six uses of a primitive type in a
  pattern.
- javac of Eclipse Temurin 27.0.1.1, run through its public compiler interface to parse only, on
  inputs written for this document: the readings of parentheses, of `<` and of `yield`, the version
  table's last column, a module declaration in a file of another name, a preview pattern, and the
  runs of deep nesting. The deep runs were on one machine, macOS on ARM64, with the default stack,
  and one of them overflowed in one run and not in the next.
- javac of Eclipse Temurin 27.0.1.1+4 again, with `--release` and through its public compiler
  interface, on inputs written for this document. Parsing only: `var` in a lambda's parameters and
  for a local variable at 8, 9, 10 and 11, with the tree at 9 and at the later version; `_` as a
  variable, as a lambda's parameter and in an expression at 8, 9, 21 and 22, with the tree at 8 and
  at 22; a class named `var` at 9 and 10, `yield` at 13 and 14, `record` at 15 and 16, and `sealed`
  and `permits` at 16 and 17; a text block and the escape sequence for a space at 14 and 15;
  `A<B>.class`, `A<B>[].class`, `A<B>.C::m` and `A<B>[]::new` at 8 and 27. Parsing, and then the
  whole of javac: the static members of an inner class that this document names, at 8, 15 and 16.

- javac of a build of each version from 8 to 27, Eclipse Temurin or Azul Zulu, run as itself through
  its public compiler interface to parse only, on some 60 inputs written for package and import
  declarations: what is missing from one, a `;` on its own, `_` in a name, `module` as a name, and a
  Ctrl-Z at the end.

## Open questions

None.
