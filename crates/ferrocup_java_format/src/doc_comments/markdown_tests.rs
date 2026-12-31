use super::*;

/// Comments, each with what its layout is at column 0 in 60 columns, without the `///`.
const LAID_OUT: &[(&str, &str)] = &[
    ("a\nb  c\n\n\nd\n\n\ne", "a b c\n\n\nd\n\ne"),
    ("\n\na\n\n", "\n\na"),
    ("", ""),
    (
        "one two three four five six seven eight nine ten eleven twelve",
        "one two three four five six seven eight nine ten eleven\ntwelve",
    ),
    (
        "one two three four five six seven eight nine ten eleve - twelve",
        "one two three four five six seven eight nine ten eleve -\ntwelve",
    ),
    (
        "one two three four five six seven eight nine ten elevn 1986. A",
        "one two three four five six seven eight nine ten\nelevn 1986. A",
    ),
    ("a.\n\n# A  b ##\nc\n## D", "a.\n\n# A  b ##\n\nc\n\n## D"),
    // Up to the first empty line, no empty line is added, and no line starts or stops to start with a mark.
    ("a.\n# A  b ##\nc\n## D", "a.\n# A  b ##\nc\n## D"),
    ("# A\nb\nc. d\n# E", "# A\nb c. d\n# E"),
    ("a\n```\nb. c\n```\nd. e", "a\n```\nb. c\n```\nd. e"),
    ("a\n*b* c\n*d* e. f", "a\n*b* c\n*d* e. f"),
    ("a\n   *b* c. d", "a\n*b* c. d"),
    ("a\n\nb\n    *b* c. d", "a\n\nb *b* c. d"),
    ("a `b\n_c` d\ne", "a `b\n_c` d e"),
    // It is so for a period in a link, in HTML or after code in brackets too.
    (
        "See [the U.S. law](http://a.b/c) for a\nlist and\n**all** of it. More",
        "See [the U.S. law](http://a.b/c) for a list and\n**all** of it. More",
    ),
    (
        "See [the U.S. law](http://a.b/c) for a list and it with **all** of it",
        "See [the U.S. law](http://a.b/c) for a list and it\nwith **all** of it",
    ),
    (
        "See <a title=\"Fig. 1\">b</a> for\na\n+ b",
        "See <a title=\"Fig. 1\">b</a> for a\n+ b",
    ),
    (
        "Closes it (see `close()`). It waits\nuntil\n*all* of `x` is done.\n```\ny\n```",
        "Closes it (see `close()`). It waits until\n*all* of `x` is done.\n```\ny\n```",
    ),
    // The page has the same text when code starts on the line of its tag, but only after white space.
    ("a {@code\nb  c\n  d} e\nf", "a {@code b  c\n  d} e f"),
    ("{@code \n   b} c", "{@code b} c"),
    ("a ({@code\nb}) c\nd", "a ({@code\nb}) c d"),
    ("a *{@code\nb}* c\nd", "a *{@code\nb}* c d"),
    ("- a {@code\n  b} c\n  d", "- a {@code b} c d"),
    ("a {@literal\nb} c\nd", "a {@literal b} c d"),
    ("a\nb<br>{@code\nc} d\ne", "a b<br>\n{@code c} d e"),
    ("a\nb<br/>{@literal c} d\ne", "a b<br/>\n{@literal c} d e"),
    ("a\n\n@see B {@code\nc} d", "a\n\n@see B {@code\nc} d"),
    ("a ({@literal\nb}) c\nd", "a ({@literal\nb}) c d"),
    ("a ({@literal  b}) c\nd", "a ({@literal  b}) c d"),
    ("a ({@literal\n}) c\nd", "a ({@literal\n}) c d"),
    ("a {@literal\n} c\nd", "a {@literal\n} c d"),
    (
        "one two three four five six seven eight nine a ({@literal ten})",
        "one two three four five six seven eight nine a\n({@literal ten})",
    ),
    // No text is there, or not on the next line, or a line starts with a mark, or the mark of a quote is in it.
    ("a {@code\n} c\nd", "a {@code\n} c d"),
    ("a {@code\n- b} c\nd", "a {@code\n- b} c d"),
    ("a\n\n> b {@code\n> c} d", "a\n\n> b {@code\n> c} d"),
    ("a\n\nb {@code\n- c} d", "a\n\nb {@code - c} d"),
    // In brackets a `.` is a mark too.
    (
        "one two three four five six seven eight (nine, ten, elevn, ...) a",
        "one two three four five six seven eight (nine, ten,\nelevn, ...) a",
    ),
    (
        "The endings (such as\n.class) that\nare known. a",
        "The endings (such as\n.class) that are known. a",
    ),
    // After an empty line at the start it is so everywhere.
    ("\n    a\n\nb\nc\n# d", "\n    a\n\nb c\n# d"),
    // So it is after a tag that ends its line, before an empty line or a mark.
    (
        "{@inheritDoc}\n\nAs [A] does, use\n```\nb\n```\nand c. d\n# E",
        "{@inheritDoc}\n\nAs [A] does, use\n```\nb\n```\nand c. d\n# E",
    ),
    (
        "{@inheritDoc}\n\na\n\nb. c\n```\nd\n```\ne",
        "{@inheritDoc}\n\na\n\nb. c\n```\nd\n```\ne",
    ),
    (
        "{@inheritDoc}\n*a* b\n*c* d. e\nf",
        "{@inheritDoc}\n*a* b\n*c* d. e f",
    ),
    (
        "See {@link A}\n\nAs [A] a\n*b* c. d\ne",
        "See {@link A}\n\nAs [A] a\n*b* c. d e",
    ),
    ("a `b`\n\nc\n# d", "a `b`\n\nc\n\n# d"),
    // An empty line in code ends that part.
    ("a\n```\nx\n# c\n```\nd", "a\n```\nx\n# c\n```\nd"),
    ("a\n```\nx\n\ny. z\n```\nd", "a\n```\nx\n\ny. z\n```\n\nd"),
    ("a `b\n_c` d\n*e*", "a `b\n_c` d\n*e*"),
    ("a (e.g. {@code b})\n# c", "a (e.g. {@code b})\n# c"),
    // In a quote each line starts with a mark.
    ("> a b\n> c\n> d", "> a b\n> c\n> d"),
    ("a\n\n> b\n> c\nd", "a\n\n> b c d"),
    (
        "> one two three four five six seven eight nine ten eleven twelve\n> `c`\n> d",
        "> one two three four five six seven eight nine ten eleven twelve\n> `c`\n> d",
    ),
    ("> a <br> b\n> c", "> a <br> b\n> c"),
    ("a *b* c.\n*d* e", "a *b* c.\n*d* e"),
    (
        "one two three four five six seven eight nine ten elev _abcd_. b",
        "one two three four five six seven eight nine ten\nelev _abcd_. b",
    ),
    ("A\nb\n---\nc\nd", "A\nb\n---\nc d"),
    ("x.\n\n>a\n>---\n>>#b\n>>c", "x.\n\n> a\n> ---\n> > #b c"),
    (
        "x.\n\n>> # a\n>># b\n>>|c|\n>>|-|",
        "x.\n\n> > # a\n> >\n> > # b\n> >\n> > |c|\n> > |-|",
    ),
    ("a\n***\nb", "a\n***\nb"),
    (
        "a\n\n*   b\n    c\n* d\n    * e\n\n      f\n1) g\n2) h",
        "a\n\n* b c\n* d\n  * e\n\n    f\n1) g\n2) h",
    ),
    (
        "- one two three four five six seven eight nine ten eleven twelve",
        "- one two three four five six seven eight nine ten\n  eleven twelve",
    ),
    (
        "- a\n  ```\n   x\n  y\n  ```\n  b\n- c",
        "- a\n  ```\n   x\n  y\n  ```\n  b\n- c",
    ),
    (
        "a.\n\n  ```java\n    x\n   y\n  ```\nb",
        "a.\n\n```java\n  x\n y\n```\n\nb",
    ),
    ("a\n\n      b\n    c\nd", "a\n\n      b\n    c\nd"),
    (
        "x.\n\n> a\nb\n> - c\n>   d\n>\n> e\n>```\n>  x\n>```",
        "x.\n\n> a b\n> - c d\n>\n> e\n>\n> ```\n>  x\n> ```",
    ),
    (
        "| a | b |\n|---|---|\n| c   | d |",
        "| a | b |\n|---|---|\n| c   | d |",
    ),
    (
        " <pre>\n   a   b\n </pre>\n\nc\nd",
        " <pre>\n   a   b\n </pre>\n\nc d",
    ),
    // The page shows how much further in than the item or the quote it is.
    (
        "x\n\n-   a\n      <pre>\n       b\n      </pre>",
        "x\n\n- a\n    <pre>\n     b\n    </pre>",
    ),
    (
        "x\n\n1. a\n   - b\n     c\n\n       <pre>\n         d\n       </pre>",
        "x\n\n1. a\n   - b c\n\n       <pre>\n         d\n       </pre>",
    ),
    (
        "x\n\n>>a\n>>  <pre>\n>>   b\n>>  </pre>\nc\nd",
        "x\n\n> > a\n> >  <pre>\n> >   b\n> >  </pre>\nc d",
    ),
    (
        "x\n\n>- a\n>\n>   <pre>\n>    b\n>   </pre>",
        "x\n\n> - a\n>\n>   <pre>\n>    b\n>   </pre>",
    ),
    ("a  \nb c\nd", "a  \nb c d"),
    ("a\\\nb c\nd", "a\\\nb c d"),
    ("a `b\n   c  d` e\nf", "a `b\nc  d` e f"),
    ("a {@code b\n   c} e\nf", "a {@code b\n   c} e f"),
    (
        "a {@link A b\n  c} [A#b(int,\nint)] *d\ne*",
        "a {@link A b c} [A#b(int,\nint)] *d e*",
    ),
    (
        "a <br> b <!-- c --> d <b>e</b>\nf",
        "a <br>\nb <!-- c --> d <b>e</b> f",
    ),
    (
        "{@snippet :\n  a  b\n}\nc\nd",
        "{@snippet :\n  a  b\n}\nc d",
    ),
    (
        "a\nb {@snippet c=\"d  e\"}\nf\ng",
        "a b {@snippet c=\"d  e\"}\nf g",
    ),
    (
        "a\n{@snippet :\n  b\n}\n@since 1",
        "a\n{@snippet :\n  b\n}\n\n@since 1",
    ),
    // The page can have a block where one of these is, and the next line is another block then.
    ("a\n{@inheritDoc}\nb *c*\nd", "a {@inheritDoc}\nb *c* d"),
    ("a ({@custom b}\n*c*\nd", "a ({@custom b}\n*c* d"),
    (
        "a\n\n@param b {@inheritDoc}\n   c *d*\n e\n@return {@inheritDoc}\n c",
        "a\n\n@param b {@inheritDoc}\n  c *d* e\n@return {@inheritDoc}\n  c",
    ),
    (
        "one two three four five six seven eight nine {@inheritDoc}\nb",
        "one two three four five six seven eight nine\n{@inheritDoc}\nb",
    ),
    (
        "- a\n  {@inheritDoc}\n  b\n  c\n- d",
        "- a {@inheritDoc}\n  b c\n- d",
    ),
    // One of these is text in the line.
    (
        "a {@summary b *c*}\nd [e `f`][A]\ng [h <div>i</div>](j)\nk",
        "a {@summary b *c*} d [e `f`][A] g [h <div>i</div>](j) k",
    ),
    // A reference stays on its line, and so does what is right inside of its brackets.
    (
        "one two three four five six seven eight nine ten [A#b(int, int)]",
        "one two three four five six seven eight nine ten\n[A#b(int, int)]",
    ),
    (
        "one two three four five six seven eight nine ten eleven a[ B ] c",
        "one two three four five six seven eight nine ten eleven\na[ B ] c",
    ),
    ("a.\n\n> b {@link A}\n> c", "a.\n\n> b {@link A} c"),
    (
        "From [0, n) or [b][A] or `c`,\nd int[][][]",
        "From [0, n) or [b][A] or `c`, d int[][][]",
    ),
    (
        "a\n[a]: b\nc\n\n[c]: d\n  'e'\nf\ng",
        "a [a]: b c\n\n[c]: d\n  'e'\nf g",
    ),
    (
        "a\n@param b   c\n  d\n\n  e\n    f\n@return\n  g\n@since 1",
        "a\n\n@param b c d\n\n  e f\n@return g\n@since 1",
    ),
    (
        "@param b one two three four five six seven eight nine ten eleven twelve",
        "@param b one two three four five six seven eight nine\n  ten eleven twelve",
    ),
    (
        "@param b - one two three four five six seven eight nine ten eleven twelve",
        "@param b - one two three four five six seven eight nine\n  ten eleven twelve",
    ),
    (
        "@param b\n  - c\n  - d\n      e\n@throws E\n  # f\n@see A",
        "@param b\n  - c\n    - d e\n@throws E\n\n  # f\n\n@see A",
    ),
    ("@param b\n      c\n\n      d", "@param b c\n\n      d"),
    (
        "@return\n\n  | a |\n  |---|\n  | b |",
        "@return\n\n  | a |\n  |---|\n  | b |",
    ),
];

/// What the JDK reads otherwise in some places than the parser does, as `docs/design/doc-comments.md`
/// lists it. None of these is laid out. Each second text is the same without what is read otherwise.
const UNFOLLOWED: &[(&str, &str)] = &[
    // Backticks that start no code.
    ("a ` b\nc", "a b\nc"),
    ("a `` b `\nc", "a `` b ``\nc"),
    // An item in an item on one line.
    ("- - a\nc", "- a\nc"),
    ("- - -   - abc - \nc", "- abc - d\nc"),
    // A fence in an item in a quote.
    (
        "a\nb\n\n> - ```\n>   x\n>   ```",
        "a\nb\n\n- ```\n  x\n  ```",
    ),
    // A mark of a quote alone, and then one that is four columns further in.
    ("a\nb\n\n> c\n>\n>     > d", "a\nb\n\n> c\n>\n> > d"),
    ("a\nb\n\n>\n    > d", "a\nb\n\n>\n> > d"),
    // An item with nothing in it.
    ("a\nb\n\n1.", "a\nb\n\n1. c"),
    ("a\nb\n\n-\n  c", "a\nb\n\n- c"),
    // The marker of an item, but for a `-`, with nothing but white space after it.
    ("Since version 2\n10. ", "Since version 2\n10."),
    ("a\n1) \n\n@return b", "a\n1)\n\n@return b"),
    ("a\n+ ", "a\n+"),
    ("a\n* \t", "a\n*"),
    ("a\nb\n\n@return c\n  10. ", "a\nb\n\n@return c\n  10."),
    ("a\nb\n\n> c\n> 2. ", "a\nb\n\n> c\n> 2."),
    // A `@spec` without a title.
    ("a\nb\n@spec http://c", "a\nb\n@spec http://c d"),
    // Text whose white space shows, in a paragraph.
    ("a <pre>\n  b\n</pre>\nc", "a\nc"),
    ("a <PRE class=b>\nb</PRE>\nc", "a\nc"),
    ("a <textarea>\nb</textarea>\nc", "a\nc"),
    // The same after a heading or a table that starts it.
    ("# <pre>\n  a\n</pre>", "# `<pre>`\na\nb"),
    ("a.\n\n# b <pre>c\nd\ne", "a.\n\n# b <pre>c</pre>\nd\ne"),
    ("| a <PRE> |\n|---|\n\nb\nc</PRE>", "| a |\n|---|\n\nb\nc"),
    // Text on the line of the end of a snippet, which is no Markdown.
    ("a {@snippet :\n b\n} c\nd", "a {@snippet :\n b\n}\nc d"),
    // A fence that a less indented one does not end.
    ("a.\n- b\n  ```\n  c\n```\nd", "a.\n- b\n\n```\nd\n```"),
    // What can be the summary, when a mark comes to be less than four columns in or a mark is added.
    ("* a\n    * b\n    * c", "* a\n  * b\n  * c"),
    ("a\n    *b* c. d", "a\n   *b* c. d"),
    ("a\n> b\n> c\nd", "a\n> b\n> c\n> d"),
    ("> a\n*b*", "> a\n> *b*"),
    // Lines after an item with a snippet that are out of the item.
    (
        "1. a\n2. b\n{@snippet :\n  c\n}\nHead\n===",
        "1. a\n2. b\n   {@snippet :\n  c\n}\n   Head",
    ),
    ("- {@snippet :\n  c\n  }\nd", "- {@snippet :\n  c\n  }\n  d"),
    // What starts a block for the JDK after a snippet.
    (
        "{@snippet :\n a\n}\n| b |\n|---|\n| c |",
        "{@snippet :\n a\n}\nb",
    ),
    ("{@snippet :\n a\n}\n    b\nc", "{@snippet :\n a\n}\nb\nc"),
    ("{@snippet :\n a\n}\n<b>\nc", "{@snippet :\n a\n}\nb\nc"),
    ("{@snippet :\n a\n}\n2. c\nd", "{@snippet :\n a\n}\n2 c\nd"),
    // An item four columns in a tag, with something after it.
    (
        "@param b\n    a\n    - end\n\n      c",
        "@param b\n    a\n    end\n\n      c",
    ),
    // The lines of a table that is none.
    ("a\nb | c\n--|--\nd | e", "a\nb | c\nd | e"),
    // A reference with a bracket on another line.
    ("a [\nA ] b", "a [ A ] b"),
    ("a [ A\n] b", "a [ A ] b"),
    // An HTML block that ends in the text of a `<pre>`.
    ("<p>a\n<pre>\nb\n\nc\nd\n</pre>", "<p>a\n\nc\nd"),
    (
        "<div>\n<pre class=e>\nb\n\nc\nd\n</pre>\n</div>",
        "<div>\n\nc\nd",
    ),
    // Code that is first in a tag, and would come to be further in.
    (
        "@param b\n```\n}\n  c\n```",
        "@param b\n\n  ```\n  }\n    c\n  ```",
    ),
    // The same where a line of it is less far in than its fence.
    (
        "@param b\n  ```\n}\n    c\n  ```",
        "@param b\n  ```\n  }\n    c\n  ```",
    ),
    (
        "a\nb\n\n@param b\n  ```\n  c\n```",
        "a\nb\n\n@param b\n  ```\n  c\n  ```",
    ),
    // The same for code that an item there starts with.
    (
        "@param b\n- ```\n  c\n  ```",
        "@param b\n  - ```\n    c\n    ```",
    ),
    (
        "@param b\n1. ```\n   c\n   ```\n\n   d",
        "@param b\n1. c\n\n   ```\n   d\n   ```",
    ),
    (
        "@param b\n  10.   ```\n      ```\n\n  c",
        "@param b\n  10.   ```\n        ```\n\n  c",
    ),
    // What is four columns in after a snippet in an item.
    (
        "1.  a\n    {@snippet :\n     b\n    }\n\n    c\n    d",
        "1. a\n   {@snippet :\n    b\n   }\n\n   c\n   d",
    ),
    // A mark in the code of the first sentence that comes to be less than four columns in.
    (
        "*   a\n    ```\n    # c\n    ```\n*   b",
        "*   a\n    ```\n    c\n    ```\n*   b",
    ),
    // What is after a heading with a tag, in an item, when that comes to be four columns in.
    (
        "@return b:\n- # c {@link A} d\n\n  e {@link A}",
        "@return b:\n- # c {@code A} d\n\n  e {@link A}",
    ),
    (
        "@return b:\n- a\n\n  ## {@linkplain A c}\n  d\n\n  > e {@link A}",
        "@return b:\n- a\n\n  {@linkplain A c}\n  d\n\n  > e {@link A}",
    ),
    (
        "1.  # k {@index a b}\n\n    c {@link A}",
        "1.  # k {@value a}\n\n    c {@link A}",
    ),
    // Code right after a table, or after a heading with a tag.
    (
        "| a |\n|---|\n| b |\n    c {@link A}",
        "| a |\n|---|\n| b |\n\n    c {@link A}",
    ),
    (
        "a\n\n# b {@link A}\n    c {@link A}",
        "a\n\n# b\n    c {@link A}",
    ),
    // A list that is text.
    (
        "@param b a:\n    - one\n    - two",
        "@param b a:\n    one\n    two",
    ),
    // A comment on which the JDK stops.
    ("a\nb\\", "a\nb"),
    ("a\nb {", "a\nb"),
    // A backslash that hides the end of an empty line, with and without white space on that.
    ("a\\\n\n@param b", "a\\\n@param b"),
    ("a\\\n \n@param b", "a\n\n@param b"),
    ("a\\\n\nb\nc", "a\\b\n\nb\nc"),
    // One right before the last character of the comment, or of a tag that could come to be the last.
    ("a\nb \\*", "a\nb \\* c"),
    ("a\nb \\*\n", "a\nb \\* c\n"),
    (
        "a\nb\n@throws C d\\e\n\n@return f",
        "a\nb\n@throws C d\\ee\n\n@return f",
    ),
    // An inline tag with a block of HTML in it. What is after it on its line is no Markdown.
    (
        "w {@summary u <div>v</div>}\nx *y*",
        "w {@summary u <b>v</b>}\nx *y*",
    ),
    ("{@return u <p>v}\nx *y*", "{@return u <!-- p --> v}\nx *y*"),
    (
        "- w {@linkplain q.A <UL><li>v</UL>}\n  x *y*",
        "- w {@linkplain q.A <em>v</em>}\n  x *y*",
    ),
    // Markdown and an empty line make one as well, and so does a reference with a block in its label.
    ("w {@summary u\n\nv}\nx *y*", "w {@summary u\nv}\nx *y*"),
    ("w {@return u\n- v}\nx *y*", "w {@return u\nv}\nx *y*"),
    ("w {@summary # u}\nx *y*", "w {@summary u}\nx *y*"),
    (
        "w [u <div>v</div>][q.A]\nx *y*",
        "w [u <b>v</b>][q.A]\nx *y*",
    ),
    (
        "w {@summary u {@inheritDoc}}\nx *y*",
        "w {@summary u {@docRoot}}\nx *y*",
    ),
    // Text on the line of what can be a block, or after it what could start another one.
    ("w {@inheritDoc} x\n*y* z", "w {@docRoot} x\n*y* z"),
    ("{@inheritDoc}.\nb", "{@docRoot}.\nb"),
    ("w {@custom u} x\n*y* z", "w {@value} x\n*y* z"),
    ("x\n\n> {@inheritDoc}\nz", "x\n\n> {@docRoot}\nz"),
    ("x\n\n> a\n{@snippet :\n  b\n}", "x\n\n> a\n{@docRoot}\nb"),
    ("w {@inheritDoc}\n     x\ny", "w {@docRoot}\n     x\ny"),
    ("w {@inheritDoc}\n<b>x</b>\ny", "w {@docRoot}\n<b>x</b>\ny"),
    // An end of a line after another, before a line that ends in a mark or in an inline.
    ("a  \n*b*\nc", "a\n*b*\nc"),
    ("a  \nb*\nc", "a  \nb\nc"),
    ("a\\\n*b*\nc", "a\\\nb\nc"),
    // A fence with the other mark right after it.
    ("a\nb\n```~\nx\n```", "a\nb\n```\nx\n```"),
    ("a\nb\n~~~`\nx\n~~~", "a\nb\n~~~\nx\n~~~"),
    // A line under a heading with both of its marks.
    ("a\nb\n=-", "a\nb\n=="),
    // Declarations and instructions that are none.
    ("a <!A>\nb", "a <a>\nb"),
    ("a <!A1 b>\nc", "a <!--b-->\nc"),
    ("a <??>\nb", "a ??\nb"),
    // Addresses with a `(` that is not closed.
    ("a\nb\n\n[a]: b(", "a\nb\n\n[a]: b()"),
    ("[a]((b \"c\")\nd", "[a](b \"c\")\nd"),
    // Two definitions on one line.
    ("a\nb\n\n[a]: b [c]: d", "a\nb\n\n[a]: b"),
    // A line after a definition that starts as a title does.
    ("[a]: b\n\"c\" d\ne", "[a]: b\nc d\ne"),
    // A quote whose last line has nothing after its mark.
    ("a\nb\n\n> - c\n>", "a\nb\n\n> - c"),
    // A mark that is text in a label at the end.
    ("a\nb\n\n[A]: x\\]", "a\nb\n\n[A]: x"),
    // An escape at the end of a line.
    ("a {@@\nb", "a @@\nb"),
    // A tag in what is after a `##`.
    ("[A##{@code b}]\nc", "[A#b]\nc"),
    // Links that `javadoc` pairs otherwise.
    ("[x][1[A]]\nb\n\n[x]: y", "[x][1]\nb\n\n[x]: y"),
    ("[[B]][x][A]\nb\n\n[x]: y", "[B][x]\nb\n\n[x]: y"),
    ("[![1][x]][A]\nb\n\n[x]: y", "![1][x]\nb\n\n[x]: y"),
    ("[![t][A](d)][C]\nb", "![t](d)\nb"),
    ("[![t][A][x][q q]][C]\nb\n\n[x]: y", "[A][x]\nb\n\n[x]: y"),
    ("![t][A][x][x][B]\nb\n\n[x]: y", "![t][A]\nb\n\n[x]: y"),
];

/// A comment whose lines are those of a text.
fn comment(text: &str) -> DocComment {
    let lines: Vec<String> = text.split('\n').map(|line| format!("/// {line}")).collect();
    let lines = lines.join("\n");
    let version = JavaVersion::NEWEST;
    Form::Markdown.read(&lines, version).unwrap()
}

/// The layout of a text at a column and in some columns, without the `///` of its lines.
fn laid_out(text: &str, column: u64, width: u64) -> Option<String> {
    let comment = comment(text);
    let version = JavaVersion::NEWEST;
    let filled = Form::Markdown
        .lay_out(&comment, version, false)
        .filter(|filled| Form::Markdown.reads_back(&comment, filled, version, false))?;
    let lines = filled.lines(comment.source(), column, width);
    let lines = lines.iter().map(|line| {
        let text = line.strip_prefix("///").unwrap();
        text.strip_prefix(' ').unwrap_or(text)
    });
    Some(lines.collect::<Vec<_>>().join("\n"))
}

#[test]
fn a_comment_is_laid_out_by_its_blocks() {
    let mut wrong = Vec::new();
    for (text, expected) in LAID_OUT {
        let result = laid_out(text, 0, 60);
        if result.as_deref() != Some(*expected) {
            wrong.push((text, expected, result));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The layout is read back at two columns only, so here it is at each.
#[test]
fn a_comment_says_the_same_at_each_column() {
    let version = JavaVersion::NEWEST;
    let texts = LAID_OUT.iter().map(|(text, _)| text);
    for text in texts.chain(UNFOLLOWED.iter().map(|(_, text)| text)) {
        let content = markdown::content(&comment(text), version, false);
        for width in 0..80 {
            let result = laid_out(text, 0, width).unwrap_or_else(|| panic!("{text}"));
            let again = markdown::content(&comment(&result), version, false);
            assert_eq!(again, content, "{result}");
            assert_eq!(laid_out(&result, 0, width).unwrap(), result);
        }
    }
}

#[test]
fn a_comment_that_the_jdk_may_read_otherwise_is_not_laid_out() {
    let is_laid_out = |text: &str| laid_out(text, 0, 60).is_some();
    let wrong: Vec<_> = UNFOLLOWED
        .iter()
        .filter(|(text, other)| is_laid_out(text) || !is_laid_out(other))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
