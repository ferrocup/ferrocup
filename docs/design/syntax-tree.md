# Design: the syntax tree

This document covers `ferrocup_java_syntax`: the tree a Java file is parsed into, how it is walked,
the builder that makes one, the grammar description, and what the generator in `tools/` writes from
that description. Milestone 2, Java syntax, of [the roadmap](../roadmap.md#2-java-syntax) builds it.
The same crate also says where each comment belongs, which the design document for where a comment
belongs covers. Where it disagrees with [the product document](../product.md) or
[the architecture document](../architecture.md), they are right and this one changes.

## What it is for

A tree is everything Ferrocup knows about the syntax of one file: every byte of its text, cut into
tokens, with the nodes that group them. The parser is the only thing that makes one. The formatter,
every rule, the placing of comments and the check that formatting keeps the program all read one,
and none of them needs the parser to do it.

Three things follow from that, and the design is built around them:

- **A reader can trust a tree.** A tree that exists has passed the builder's checks, so no reader
  checks again that the tokens cover the file or that a node's range lies inside its parent's.
- **A reader never changes a tree.** Every change to a file is an edit to its text, so a tree needs
  no way to be edited, copied in part or shared between versions of a file.
- **A reader names a child by its role, not by its position.** The typed views give the condition of
  a `while` as `condition()`, so a rule does not count children, and a missing child is a `None` and
  not a wrong child.

The tree is not a public interface. [The product document](../product.md#not-goals) rules that out,
so its types may change whenever Ferrocup needs them to.

## Already decided

| Decision                                                                                                                                                                                                                                                                   | Recorded in                                                                |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------- |
| `ferrocup_java_syntax` holds the syntax tree, how it is read, and where each comment belongs. It may depend on `ferrocup_text`, `ferrocup_java_version`, `ferrocup_diagnostics` and `ferrocup_java_lexer`                                                                  | [The architecture document](../architecture.md#the-crates)                 |
| A reader of the tree depends on `ferrocup_java_syntax` alone, never on the parser                                                                                                                                                                                          | [The architecture document](../architecture.md#the-crates)                 |
| A position is a `u32` byte offset into UTF-8 text                                                                                                                                                                                                                          | [The architecture document](../architecture.md#rules-that-hold-everywhere) |
| The tree is lossless and immutable: every byte of a file is in exactly one token, whitespace and comments included, and a tree is never changed after it is built                                                                                                          | [The architecture document](../architecture.md#rules-that-hold-everywhere) |
| The tree is flat: nodes and tokens live in arrays and are named by index, and walking or dropping a tree never recurses                                                                                                                                                    | [The architecture document](../architecture.md#rules-that-hold-everywhere) |
| A run of operators of one precedence, a chain of `else if`, and a chain of calls and selections are each one node of the tree, so a long chain is not deep                                                                                                                 | [The architecture document](../architecture.md#rules-that-hold-everywhere) |
| An array access after a primary, as in `a[i][j]`, is a step of the chain of calls and selections, and not a node around what comes before it                                                                                                                               | Decided by the maintainer; recorded here                                   |
| The two workspaces under `tools/` are `tools/stable` and `tools/nightly`                                                                                                                                                                                                   | [The architecture document](../architecture.md#rules-that-hold-everywhere) |
| Each tool under them is in a folder named for what it does, and its package is named `ferrocup_tool_` and that name                                                                                                                                                        | [The architecture document](../architecture.md#rules-that-hold-everywhere) |
| The tree records the Java version it was read at                                                                                                                                                                                                                           | Decided by the maintainer; recorded here                                   |
| The text a tree holds is an `Arc<SourceText>`, so a reader that has a tree has the index of lines with it                                                                                                                                                                  | Decided by the maintainer; recorded here                                   |
| A tree does not check the order and number of a node's children against its rule. The builder checks their kinds, and the parser's snapshots show their order. A generated check of order is added if a typed view is ever found wrong on a tree with no error             | Decided by the maintainer; recorded here                                   |
| Code that recurses over nested Java runs on a thread with a large stack. The size of that stack is one constant, and every thread that such code runs on is started with it                                                                                                | [The architecture document](../architecture.md#rules-that-hold-everywhere) |
| That constant lives in `ferrocup_java_syntax`, so that the formatter and later readers, which may not depend on the parser, can name it                                                                                                                                    | Decided by the maintainer; recorded here                                   |
| A new tree comes only from parsing the new text from the start. No reader builds or changes a tree                                                                                                                                                                         | [The architecture document](../architecture.md#rules-that-hold-everywhere) |
| A line terminator written as a Unicode escape stays an escape in the text, and the tree gives it back unchanged                                                                                                                                                            | [The architecture document](../architecture.md#rules-that-hold-everywhere) |
| One description of the grammar produces the kinds of token, the kinds of node and the typed accessors. It is one file, in a format of Ferrocup's own, that says what shape the tree has and is not the parser                                                              | [The architecture document](../architecture.md#rules-that-hold-everywhere) |
| The generator is written in Rust and lives in `tools/`, in the workspace for stable Rust. The generated code is committed, and a check fails when it is out of date                                                                                                        | [The architecture document](../architecture.md#rules-that-hold-everywhere) |
| No `unsafe` code. A library crate never panics, prints or exits, and returns typed errors. A debug assertion is the one exception: it may check what a crate already promises, because a release build leaves it out                                                       | [The architecture document](../architecture.md#rules-that-hold-everywhere) |
| The builder refuses a tree that does not cover every byte of the file                                                                                                                                                                                                      | [The roadmap](../roadmap.md#2-java-syntax)                                 |
| Property 1: a tree's text is the file's text, byte for byte. Property 2: no input makes Ferrocup crash or hang                                                                                                                                                             | [The architecture document](../architecture.md#how-correctness-is-shown)   |
| Snapshot tests use `expect-test`, and property tests use `proptest`                                                                                                                                                                                                        | [The roadmap](../roadmap.md#1-groundwork)                                  |
| The parser and the syntax tree are not a public interface                                                                                                                                                                                                                  | [The product document](../product.md#not-goals)                            |
| A `BuildError` reaches the user as "Ferrocup itself failed": `ferr fmt` exits 101, and the language server answers with an error                                                                                                                                           | Decided by the maintainer; recorded here                                   |
| The node that holds a token is searched for, and not stored, at first. The formatter's benchmark shows whether storing it, at 4 bytes a token, is worth the memory                                                                                                         | Decided by the maintainer; recorded here                                   |
| `_` is a contextual keyword. The lexer gives it as an `Identifier` at every version, and from Java 9 the parser records the kind `Underscore` for it, as it records the kind of any other contextual keyword. At Java 8 it stays an identifier                             | Decided by the maintainer; recorded here                                   |
| A postfix operator after a chain, as in `a.b++`, is a step of the chain. javac's parser accepts `a++++`, so a long run of them would otherwise be deep. Whether a method reference is a step or a node around the chain is decided by the same test when its node is added | Decided by the maintainer; recorded here                                   |

## Decisions

### A tree is the text, two arrays of tokens and one array of nodes

```rust
pub struct SyntaxTree {
    text: Arc<SourceText>,        // the text it was parsed from, shared and not copied
    version: JavaVersion,         // the Java version it was parsed as
    token_starts: Vec<u32>,       // where each token starts, in file order
    token_kinds: Vec<SyntaxKind>, // what each token was parsed as
    nodes: Vec<Node>,             // in pre-order; the root is first
}

struct Node {            // 20 bytes
    kind: SyntaxKind,    // u16
    flags: u16,          // one bit in use: the subtree holds an error
    parent: u32,         // a node's index; the root's is its own
    first_token: u32,    // a token's index
    token_end: u32,      // a token's index, not included
    subtree_end: u32,    // a node's index: one past the last node of this subtree
}
```

A token ends where the next one starts. The last token is the end of the file: it is empty, and it
starts at the length of the text. A node holds no offsets: its range runs from the start of its
first token to the end of its last. `SourceText` and `JavaVersion` are the types of `ferrocup_text`
and `ferrocup_java_version`.

Every field is private. The only way to make a tree is the builder, below.

**Why:** the architecture document asks for arrays and indices, and this is the least that gives
them. Nodes in pre-order make a subtree a range of indices, so "is this node inside that one" is two
comparisons, skipping a method body is a jump to `subtree_end`, and a walk of every node is a loop
over the array. Two parallel arrays for tokens cost 6 bytes a token, where one array of a kind and a
range costs 12. Dropping a tree frees its three arrays and lets go of the shared text, however deep
it is. The tree is plain data with no interior mutability, so it is `Send` and `Sync`, and a
compile-time assertion holds it to that and to the size of a node.

A tree that keeps a pointer to each child was considered. It loses because dropping it recurses
unless that is written out by hand, because it allocates once per node, and because a node then has
no dense number to key a side table by.

### One kind type covers tokens and nodes

`SyntaxKind` is a `u16` enum, generated from the grammar description. Its values come in three runs:
the kinds of token the lexer gives, in the lexer's order; then one kind for each contextual keyword;
then the kinds of node. `is_token`, `is_contextual_keyword` and `is_node` are comparisons with the
first value of a run.

`ferrocup_java_lexer` has a kind type of its own, `TokenKind`, because it sits above this crate and
cannot use this one. The maintainer decided that it is generated from the same description, as the
design document for the lexer says, so a token is named once and has the same name in both types.
The generated `SyntaxKind::from_token_kind` is a `match` with no catch-all arm.

**Why:** a reader holds a node or a token and asks one question, "what is this?", and one type
answers it for both. A separate enum for tokens in the tree would be a third list of the same names.

### A tree's tokens are the lexer's, one for one

The builder never splits, joins, drops or reorders a token. The token at an index in a tree is the
token at that index in the lexer's output. Two things that look like exceptions are not:

- **A contextual keyword keeps its token and changes its kind.** The lexer gives `record`, `sealed`,
  `yield` and the rest as identifiers. Where the parser reads one as a keyword, the tree records the
  keyword's kind for that token, so a reader does not repeat the parser's decision. Which words are
  recorded, and where, is the parser's to decide. `_` is one of these words, as the maintainer
  decided: the lexer gives it as an identifier, and from Java 9 the parser records the kind
  `Underscore` for it. At Java 8 it stays an identifier, because it is a name there. So in a tree an
  identifier is always a name, and an `Underscore` where a name goes always means there is none.
- **An operator the lexer gives in parts stays in parts.** The lexer never joins a `>` to what
  follows, so `>>`, `>>>`, `>>=` and `>>>=` are runs of tokens with no byte between them, and
  `non-sealed` is three tokens, each recorded with the one kind for that keyword. A typed view gives
  such a run as one operator or modifier, with the range of the whole run.

**Why:** the lexer has already shown, on its own, that its tokens cover the file. A builder that
changed them would have to show it again. Splitting `>>` where it closes two lists of type arguments
is the usual place a parser cuts a token in two, and the design document for the lexer removes the
need by never joining them.

### What holds for every tree

The builder checks each of these before it gives a tree out, and a reader may rely on all of them:

1. **The tokens cover the text.** The first starts at 0, each starts where the one before ends, each
   boundary is between two characters, and the last is the empty end-of-file token at the length of
   the text. No other token is empty.
2. **The root is first and covers everything.** Node 0 is a `CompilationUnit`. Its tokens are all of
   the tokens and its subtree is all of the nodes.
3. **Nodes are in pre-order.** The descendants of node `n` are exactly `n + 1` up to its
   `subtree_end`. Its first child, if it has one, is `n + 1`, and a child's next sibling starts at
   that child's `subtree_end`.
4. **Ranges nest.** A node's tokens are one run, inside its parent's run. Siblings are in file order
   and do not overlap. No node is empty.
5. **A node starts and ends on a token the grammar reads.** Only the root is exempt. See the next
   decision. No node starts or ends between the three tokens of a `non-sealed`.
6. **A token's kind is the lexer's,** or the kind of a contextual keyword on an identifier that
   spells that keyword, or the kind of `non-sealed` on each of its three tokens. An identifier
   spells a keyword as the design document for the lexer says a name spells a word: by its text for
   comparing, which is its text with Unicode escapes translated and ignorable characters removed.
   The three tokens of `non-sealed` are the identifier `non`, a `-` and the identifier `sealed`,
   with no byte between them.
7. **The error flag reaches the root.** A node whose subtree holds an error has the flag set, and so
   has each node above it.
8. **Each child is of a kind its parent's rule names,** a node or a token. The grammar description
   says which kinds a node may hold, and a node holds no other, apart from skipped tokens and
   `Error` nodes. An `Error` node has no rule, and holds any but a `CompilationUnit` and the end of
   the file.

**Why:** these are what make property 1 true by construction and what let a reader skip its own
checks. The eighth is the link between the description and the trees the parser really makes: a
typed view that silently finds nothing because the parser used another kind is the mistake it
catches.

### Skipped tokens never sit at the edge of a node

A skipped token is one the grammar does not read: whitespace, a line terminator, a comment, or a
token of the lexer's error kind. The grammar description marks each such kind.

A node other than the root starts at its first token that is not skipped, and ends after its last.
So the skipped tokens between two tokens belong to the innermost node that holds both, and the ones
before a declaration, its documentation comment included, are tokens of the node around it and not
of the declaration. The root holds what is left: the skipped tokens before the first declaration and
after the last, and the end-of-file token.

This is a rule about structure only. Which declaration a comment is about, and whether it leads,
trails or dangles, is worked out from the finished tree, as the design document for where a comment
belongs says.

**Why:** a node's range is then the range of the construct, which is what a message points at and
what the comparison with javac compares. The parser also never has to decide whose a comment is
while it is in the middle of reading something else.

### A tree with a syntax error is still a whole tree

The tree holds no messages. The parser returns its errors beside the tree, as the design document
for the parser says. In the tree an error leaves three marks:

- **A missing piece is absent.** There is no empty node and no made-up token. The typed view of the
  piece returns `None`.
- **Tokens the parser could not place** are the children of a node of kind `Error`.
- **The flag.** The builder sets it on every `Error` node, on the node that directly holds a token
  of the lexer's error kind, on the innermost node that holds the start of each of the lexer's
  errors, and on any node the parser marks, which it does when it reports a missing piece. The flag
  is then copied up to the root.

`SyntaxTree::has_errors` reads the root's flag.

**The flag covers these marks and no more.** Some of the parser's errors leave nothing in the tree:
a construct that needs a newer Java version, the syntax of a preview feature, and an error the
parser finds on the finished tree, which can no longer be marked. So the flag is not the answer to
"does this file have an error". That answer is the list of errors the parser returns beside the
tree, and the engine decides on that list. The flag is a guard for a reader that holds only the
tree: a tree that has it is never laid out or linted, whatever the caller did.

**Why:** [the product document](../product.md#the-formatter) leaves a file with a syntax error as it
is, so no reader works on such a tree. One bit is enough to refuse one, and it costs nothing: the
node has the two bytes spare. The invariants hold for such a tree all the same, so it prints the
file back like any other, which is what lets the parser be fuzzed on broken input.

### A node or a token is a handle: the tree and an index

```rust
pub struct SyntaxNode<'t> {
    tree: &'t SyntaxTree,
    id: NodeId
}
pub struct SyntaxToken<'t> {
    tree: &'t SyntaxTree,
    id: TokenId
}
pub enum SyntaxElement<'t> { Node(SyntaxNode<'t>), Token(SyntaxToken<'t>) }
```

A handle is `Copy` and borrows the tree. `NodeId` and `TokenId` wrap a `u32` index. Readers use
handles and never the arrays. What a handle gives:

| From           | Operations                                                                                                                                                                           |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| A node         | Its kind, range and text; whether it holds an error; its parent and ancestors; its first child and next sibling; its child nodes; its children with its direct tokens, in file order |
| A node, deeper | Its descendants; every token in it; its first and last token; a walk that gives an event on entering and on leaving each node                                                        |
| A token        | Its kind, the kind the lexer gave it, its range and text; the node that directly holds it; the token before and after it, skipped ones included                                      |
| The tree       | The root; its text and Java version; all nodes; all tokens; the token at an offset; the innermost node that covers a range; a node or token from an id                               |

Every one of these is a loop over the arrays, a binary search, or a walk up `parent`. None recurses.
The node that holds a token is found by a binary search for the last node that starts at or before
the token, and then a walk up to the first node that reaches past it.

An id is dense, ordered by position, and fixed for the life of its tree, so a table with one entry
per node can be a `Vec`. An id means nothing in another tree: nothing at the level of a node
survives an edit, because the next tree is parsed from the start. A thread that must keep a node
without a borrow keeps an `Arc<SyntaxTree>` and a `NodeId`.

**Why:** a handle that borrows costs nothing to make, and a walk makes one at every step. A handle
that counted references to the tree would pay an atomic operation at every step for a freedom, to
outlive the borrow, that an id and an `Arc` already give.

A reader of its own that recurses over nested Java, as the formatter may, follows the architecture
document's rule for deep nesting. This crate's promise is only that nothing here recurses.

### The size of the large stack is a constant of this crate

```rust
pub const STACK_SIZE: usize = /* a number of bytes */;
```

Every thread that code which recurses over nested Java runs on is started with `STACK_SIZE` bytes of
stack. The parser is such code, and so is a reader that recurses, as the formatter may. This crate
starts no thread and recurses nowhere. It holds the constant because every piece of such code
already depends on it, and a reader may not depend on the parser.

A crate that starts threads and does not depend on this one is handed the number by its caller. The
design document for the parser gives the first number, and the rules by which milestone 2 sets the
final one together with the limit on nesting.

### The builder records calls and lays the tree out at the end

```rust
impl TreeBuilder {
    pub fn new(text: Arc<SourceText>, lexed: Lexed, version: JavaVersion) -> TreeBuilder;
    pub fn start_node(&mut self, kind: SyntaxKind);
    pub fn token(&mut self, kind: SyntaxKind);
    pub fn finish_node(&mut self);
    pub fn mark_error(&mut self);
    pub fn finish(self) -> Result<SyntaxTree, BuildError>;
}
```

The builder is given the text and everything the lexer made of it. The parser then says only where
nodes begin and end:

- **`token`** takes the next token that is not skipped, as the kind given: the lexer's own kind, or
  a contextual keyword's.
- **`start_node` and `finish_node`** open and close a node around the tokens taken between them.
- **A node that is opened around what was already read** needs no call of its own. The parser
  settles that in its own list of events before it calls the builder, as its design document says,
  so the calls arrive in the order of the tree, a node before what it holds. In `a + b`, the builder
  is told of the node for the run of operators before it is told of `a`.
- **`mark_error`** marks the innermost open node as holding an error.

The builder places the skipped tokens, by the rule above: the parser never sees them. Because the
calls come in the order of the tree, each one writes straight into the arrays, with a stack of the
open nodes, and makes its checks as it goes. `finish` makes the checks that need the whole tree.

**Why:** a tree in pre-order cannot be filled in as the grammar reads, because a node opened around
what was already read belongs before nodes that are already numbered. Moving them each time would
make every such node cost as much as what it is opened around, and such nodes nest, which the rule
that the parser's work is linear forbids. The parser already keeps a list of events, because a
node's kind is known only when it finishes, so the wrapping is settled there, once, and the builder
keeps no second list. Every call of the builder is then constant work. Having the builder place
skipped tokens puts the rule in one place, and means the parser cannot place one wrongly.

### The builder refuses a wrong tree, in every build

`finish` returns a tree or a `BuildError`. The errors are:

| Error              | What was wrong                                                                                        |
| ------------------ | ----------------------------------------------------------------------------------------------------- |
| `TokensDoNotCover` | The lexer's tokens leave a gap, overlap, end inside a character, or stop short of the end of the text |
| `NoEndOfFile`      | The last token is not the empty end-of-file token, or another token is empty                          |
| `TooLarge`         | There are more tokens or nodes than a `u32` can count                                                 |
| `NotANodeKind`     | A node was opened with the kind of a token                                                            |
| `WrongTokenKind`   | A token was taken as a kind that invariant 6 does not allow for it                                    |
| `NoTokenLeft`      | A token was taken after the end-of-file token                                                         |
| `TokensLeftOver`   | The root was closed before every token was taken                                                      |
| `EmptyNode`        | A node was closed with no token taken inside it                                                       |
| `NoOpenNode`       | A node was closed, or marked, when none was open                                                      |
| `UnfinishedNodes`  | `finish` was called with nodes still open                                                             |
| `NotOneRoot`       | The outermost level is not one `CompilationUnit`                                                      |
| `UnexpectedChild`  | A node holds a child of a kind its rule in the grammar description does not name                      |

Three edges need saying. An `Error` node that takes the end of the file is an `UnexpectedChild`,
because only the root's rule names that token. So is a compilation unit inside any other node. And a
node that is opened or closed between the tokens of a `non-sealed` is a `WrongTokenKind`.

The builder keeps the first error and ignores every later call, so the parser needs no error
handling at each call. Each check is constant work per token or per node, so the builder's work
grows linearly with the file.

A `BuildError` is a mistake in Ferrocup and never a problem in the file. It is not shown as a syntax
error. The parser returns it as an error of its own, and the engine gives that as its result for a
failure of Ferrocup's own, as their design documents say.

**Why:** the roadmap asks for a builder that refuses, and a refusal that only a debug build makes
would leave the binary a user runs able to give out a tree that drops bytes. The formatter would
then write a file with those bytes gone. A check that is linear and small beside lexing is cheap
insurance against that. A debug assertion was considered and loses for that reason: the architecture
document allows one in a library crate, but a release build leaves it out. A debug assertion can
still hold a check that costs too much to make in every build.

### The grammar description is one file that says what each node holds

The file is `crates/ferrocup_java_syntax/java.grammar`. It is plain text, and has five kinds of
item:

```text
/// `// ...` up to the line terminator.
token LineComment skipped
token ClassKw 'class'
token ErrorToken skipped

contextual RecordKw 'record'

tokens Modifier = 'public' | 'private' | 'static' | 'final' | 'sealed'

/// `if (a) x; else if (b) y; else z;`, however long the chain is.
node IfStmt = IfClause ('else' IfClause)* ('else' else_branch:Stmt)?

/// `if (a) x;`
node IfClause = 'if' '(' condition:Expr ')' body:Stmt

/// `c ? a : b`
node ConditionalExpr = condition:Expr '?' then_value:Expr ':' else_value:Expr

enum Stmt = Block | IfStmt | ExprStmt
```

- **`token Name`** declares a kind of token the lexer gives. It is a kind of the lexer's `TokenKind`
  and of `SyntaxKind`, under the one name. A quoted spelling is the token's fixed text. `skipped`
  marks a kind the grammar does not read.
- **`contextual Name 'word'`** declares a contextual keyword's kind. These come after every `token`.
  The lexer's list of the words that are keywords only in some places is generated from them.
  `non-sealed` is declared this way, and is the one whose kind sits on three tokens.
- **`tokens Name = ...`** names a set of token kinds, for a role that takes any of them.
- **`node Name = rule`** declares a kind of node and what it holds. `node Name` alone declares a
  kind with no typed accessors, which may hold any child. `Error` is one.
- **`enum Name = A | B`** names a choice between kinds of node, or other choices. It adds no kind:
  no node in a tree has a choice as its kind.

A rule is written with quoted spellings for tokens, names for kinds, sets and choices, `label:`
before an element to name its role, `( )` to group, `|` for alternatives, and `?`, `*` and `+`. A
kind's name starts with an upper-case letter and a label with a lower-case one. `//` starts a
comment. Lines that start with `///` document the item after them and are copied into the generated
code. An item ends where the next item or its documentation starts.

A rule says which children a node has and in what order when the file is correct. It is not the
parser: the parser accepts more, reports errors, and may leave any child out. Nothing in the
description says which Java version a construct needs. That is often a fact about where a construct
is used and not about a kind of node, so the design document for the parser owns it.

The top of the file records each decision about how a construct is shaped, with its reason, by the
rules under "The shape of a node follows a few rules" below.

**Why:** the architecture document fixes that there is one such file, in a format of Ferrocup's own.
This format is the smallest that names a role for each child, which is all a typed view needs. A
format that an existing tool reads was not open, since the file would then be tied to that tool. A
description in Rust, as tables or macros, was considered. It loses because the description is read
far more often than it is run: a person checks it against the Java Language Specification construct
by construct, and plain rules on one line each are what make that possible.

### The generator checks the description, then writes three files

The generator is a crate in the workspace for stable Rust under `tools/`. It has no dependencies. It
reads the description with a reader written by hand, and fails, naming the line, when:

- a name is declared twice, or used and never declared;
- a spelling belongs to no token, or to more than one;
- a `contextual` item comes before a `token` item, or there are more than 256 kinds of token,
  contextual keywords included;
- a choice names something that is not a node or a choice, or contains itself;
- a label is used for elements of different sorts within one node;
- two roles of one node take kinds in common and nothing that must be there stands between them, so
  that no accessor could tell them apart. What must be there is a fixed token, or a role that takes
  a set of tokens and is not optional, as the operator of an assignment is.

It then writes three files, and runs the pinned toolchain's `rustfmt` on each:
`src/generated/kinds.rs` and `src/generated/views.rs` in this crate, and
`src/generated/token_kinds.rs` in `ferrocup_java_lexer`. Each starts with a comment that says it is
generated and from what. None is ever edited by hand.

`token_kinds.rs` holds the lexer's `TokenKind` and what else the description says of a token, as the
design document for the lexer lists. It is made from the `token` and `contextual` items alone, so a
change to a `node` item never changes it.

`kinds.rs` holds `SyntaxKind`; the list of every kind in order; the first contextual keyword and the
first node, for the three comparisons; `from_token_kind` and the same for a contextual keyword; the
fixed text of a kind that has one; whether a kind is skipped; each named set, as a constant set of
bits over the kinds of token; and, for each kind of node, the kinds its rule names, which is what
the builder's last check reads.

**Why a file in the lexer's crate:** the lexer may not depend on this crate, and it needs the kinds
of token before this crate can be built. A generated file needs no dependency. The description stays
in this crate's folder because most of it is the shape of the tree. The generator is the one tool
that writes into two crates.

**Why:** the generated code is committed so that it is read in review like any other code, so that a
build needs no generator, and so that an editor finds the types. A procedural macro would hide the
code and add its cost to every build. The limit of 256 kinds of token keeps a set of them four words
wide, which the parser's recovery sets also use. Java has about 130.

### A typed view is a node whose kind has been checked

```rust
pub trait TypedNode<'t>: Copy {
    fn can_cast(kind: SyntaxKind) -> bool;
    fn cast(node: SyntaxNode<'t>) -> Option<Self>;
    fn syntax(self) -> SyntaxNode<'t>;
}
```

`views.rs` holds, in a module named `ast`, one struct for each kind of node, which wraps a
`SyntaxNode`, and one enum for each choice. Each implements `TypedNode`. A view costs nothing to
make and nothing to turn back into a node.

An accessor is generated for each labelled element of a rule, named by its label, and for each node
or choice that has no label, named after it in snake case, with an `s` added when it repeats. An
element that can appear once gives an `Option`, and one under `*` or `+`, or whose label is used
more than once, gives an iterator. An accessor for a token returns a `SyntaxToken`. Every accessor
may return nothing, because the parser may leave any child out.

An accessor looks only at the node's own children and its own tokens, in order, for the first that
its role accepts. Where two roles of a node accept kinds in common, as the three operands of
`c ? a : b` do, each accessor looks only between the fixed tokens, or the tokens of a set, that
stand around its role in the rule: the last operand is looked for after the `:`. So an operand that
is missing is never taken for another one. The generator refuses a rule where no token that must be
there keeps two such roles apart, `(x:Name ',')+ y:Name` for example, where a `,` also stands before
an `x`. When the parser left that token out as well, the accessor of the later role gives nothing.
An accessor allocates nothing, and its work is linear in the node's children.

Where the description cannot express a view, a hand-written `impl` beside the generated code adds
it. The joined form of a run of `>` tokens is one.

**Why:** scanning a handful of children that sit side by side in an array is cheap, and it keeps the
tree's layout free of per-kind fields, so one generic node serves every kind. A struct per kind with
a field per child was considered. It loses because every field would be optional, because skipped
tokens and error nodes would need a place in each struct, and because the tree would no longer be
one array.

### A check fails when the generated code is out of date

Run with `--check`, the generator writes nothing: it makes each file in memory, compares them with
the committed ones, and exits with a failure that names each file that differs. The one command that
runs every default check runs it. It needs no network and no JVM, so it is a default check.

**Why:** a description and generated code that disagree would mean a tree whose kinds are not the
ones the description shows a reader. Comparing in memory means the check cannot leave a changed file
behind, which a check that regenerates in place and then asks Git would do.

### A tree is printed one way for tests

`SyntaxTree` has a debug form that snapshot tests compare: one line for each node and each token,
indented by depth, as a kind and a range, with a token's text after it, quoted and escaped.

```text
CompilationUnit@0..9
  ClassDecl@0..9
    ClassKw@0..5 "class"
    Whitespace@5..6 " "
    Identifier@6..7 "A"
    LBrace@7..8 "{"
    RBrace@8..9 "}"
  Eof@9..9 ""
```

A node with the error flag has `!` after its kind. The form is written by a loop, not by recursion.

**Why:** the parser's tests are snapshots of trees, so their form is part of this design and not of
each test. Ranges are in the form because a wrong range with the right kinds is the mistake a tree
can hide best.

### The shape of a node follows a few rules

The description is the catalogue of nodes. Each choice of shape in it is made by these rules, and is
recorded there with what javac's tree does for the same input, which is learned by running javac:

- **Follow the Java Language Specification's productions** where they fit a tree in which every node
  is a run of tokens. Where javac's tree has a different shape, the comparison with javac builds
  javac's shape from Ferrocup's, and the tree does not bend to it.
- **No node is empty,** and nothing is made up. What javac's tree invents, such as the modifiers of
  a declaration that has none, has no node.
- **A list's separators are tokens of the node that holds the list.** There is no wrapper around
  each item. A list with no brackets of its own, such as the types after `implements`, gets a node
  for the clause.
- **A name that syntax cannot classify stays as it was read.** Whether `a.b.c` names a package, a
  type or a field is not decided by the tree.
- **One declaration with several names is one node,** with a child for each name.
- **A chain is one node, however long it is.** The architecture document decides that for three
  chains. javac's tree nests each of them, and the comparison with javac builds that nesting from
  the one node. Their children are:
  - **A run of operators of one precedence,** such as `a + b - c`. The operands are its children,
    and the operators between them are its tokens. An operand of another precedence, or one in
    parentheses, is a node of its own.
  - **A chain of `else if`.** It is one `IfStmt`. Each `if` of the chain is a child that holds its
    condition and its branch, and the statement after a last `else` is a child of its own. The
    `else` keywords are tokens of the `IfStmt`.
  - **A chain of calls and selections,** such as `a.b(c).d`. Its first child is what the chain
    starts from. Each selection or call after it is one child, which holds its `.`, its name and its
    arguments. An array access after it, such as the `[i]` and the `[j]` of `a[i][j]`, is a step as
    well: one child, which holds its brackets and its index. So is a `++` or a `--` after it. So a
    long run of them is not deep.
- **A kind is not split by what a token says.** All binary operators share a kind of node, and all
  literals do: the token says which.
- **A node kind's name says what the construct is;** a keyword's kind ends in `Kw`.

**Why:** a reader should be able to guess a shape it has not seen from the ones it has. The rules
also keep the tree stable when javac changes its own tree between releases.

## How it is checked

The tree carries property 1 of
[the architecture document](../architecture.md#how-correctness-is-shown), and its share of
property 2. All of these are default tests unless they say otherwise.

- **The builder, on every tree.** The checks of `finish` run in every build, on every tree Ferrocup
  ever makes.
- **A fuller check, in tests and under fuzzing.** A function in the crate checks a finished tree
  from the outside: that joining the tokens' texts gives the text, that each handle operation agrees
  with the arrays (a node's children are the nodes whose parent it is, a token's node holds it,
  walking up from any node reaches the root), and each invariant above again, written apart from the
  builder. A tree does not keep what the lexer gave, so whether each token still has the lexer's
  kind is a comparison of its own, with a second run of the lexer. The parser's fuzz target makes
  both checks on every tree.
- **Property tests.** `proptest` makes lists of tokens and sequences of builder calls, right and
  wrong. Each run ends in a `BuildError` or in a tree that passes the fuller check and gives the
  text back.
- **One test for each `BuildError`,** with the smallest sequence of calls that causes it.
- **Depth.** A tree a million nodes deep is built by hand, walked by each operation and dropped, on
  a thread with a small stack. This is the tree's part of property 2.
- **The generator.** Its tests run it on a small description written for them and compare the three
  generated files as snapshots. Each failure in the list above has a test with a description that
  causes it.
- **The generated code is current.** The `--check` run, in the one command.
- **The views.** Each hand-written view, and the accessors of a node with two roles of one kind, are
  tested on trees built by hand, with each child present and each missing.
- **On real files.** The run over the corpus, which the design document for the comparison with
  javac describes, builds a tree for every file and compares its text with the file. It is a check
  that is asked for.

## What was consulted

- [The product document](../product.md), [the architecture document](../architecture.md) and
  [the roadmap](../roadmap.md).
- [The provenance rules](../agents/provenance.md), for what a grammar description may be written
  from: the Java Language Specification's rules, in Ferrocup's own form, and never the text of its
  grammar.
- The design documents for `ferrocup_text` and for the lexer, for the types this one takes from
  them.

Two things are said here about javac's tree: that it gives a declaration with no modifier a tree for
its modifiers all the same, and that it nests each chain. Both were seen by running javac, as the
design document for the comparison with javac records. The other shapes of javac's tree are not
stated in this document: each is learned by running javac when the node is added.

## Open questions

None.
