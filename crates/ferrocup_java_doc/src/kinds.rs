//! The kinds of piece and the kinds of node.

/// What a piece of a comment is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PieceKind {
    /// The mark that opens the comment, with the asterisks that follow it at once, but for the one
    /// that belongs to the mark that closes it.
    Open,
    /// The mark that closes the comment, with the asterisks before it.
    Close,
    /// The `///` of one line of a Markdown comment.
    LineMarker,
    /// What the form takes off the start of a line. In a traditional comment that is white space and
    /// asterisks, and from Java 25 the white space that all lines share. In a Markdown comment it is the
    /// white space before the `///`, and the white space after it that all lines share.
    Margin,
    /// One line terminator, however it is written (JLS 3.4).
    LineBreak,
    /// White space inside the content.
    Whitespace,
    /// Words of the comment.
    Text,
    /// The name of a tag, an HTML element, an attribute or an entity, and an identifier in a
    /// reference or after `@param`.
    Name,
    /// A mark of the comment's own syntax, such as `{@`, `}`, `<` or `#`. Its text says which.
    Mark,
}

impl PieceKind {
    /// Whether it is the frame around the comment's words: what opens and closes the comment, and
    /// what stands before the content of a line.
    pub fn is_frame(self) -> bool {
        matches!(
            self,
            Self::Open | Self::Close | Self::LineMarker | Self::Margin
        )
    }
}

/// What a node of a comment is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NodeKind {
    /// The root: the description, then the block tags.
    Comment,
    /// The main description, or the description of a tag.
    Description,
    /// A block tag: its `@`, its name, what the tag takes, and its description.
    BlockTag,
    /// An inline tag, from its `{@` to its `}`: its name and what the tag takes.
    InlineTag,
    /// A reference to a program element: an optional module, the name of a type, and after `#` a
    /// member with the types of its parameters.
    Reference,
    /// The body of a `{@snippet}`, after its colon.
    Snippet,
    /// An attribute of an HTML element or of a `{@snippet}`: its name, and its value if it has one.
    Attribute,
    /// An HTML start tag. Nothing pairs it with an end tag.
    HtmlStartTag,
    /// An HTML end tag.
    HtmlEndTag,
    /// An HTML comment.
    HtmlComment,
    /// A `<!doctype>`.
    HtmlDoctype,
    /// An HTML entity.
    Entity,
    /// An escape: `@@`, `@*` or `@/`.
    Escape,
    /// A paragraph of a Markdown comment. This kind and those after it, but for the last one, are those
    /// of Markdown.
    Paragraph,
    /// A heading, with the marks before or under its text.
    Heading,
    /// A quote, with the `>` of its lines.
    BlockQuote,
    /// A list. Its children are its items.
    List,
    /// An item of a list, with its marker.
    ListItem,
    /// Code, between fences or indented.
    CodeBlock,
    /// Lines of HTML, which are not looked into.
    HtmlBlock,
    /// A line across the page.
    ThematicBreak,
    /// A table. Its children are its rows. The line under the first one is in none.
    Table,
    /// A row of a table, with the pipes between its cells.
    TableRow,
    /// A cell with something in it, without the white space around that.
    TableCell,
    /// The definition of a label that links can have, with its address and its title.
    LinkDefinition,
    /// Code in a line, between backticks.
    CodeSpan,
    /// Text with emphasis.
    Emphasis,
    /// Text with strong emphasis.
    Strong,
    /// A link, with its address or its label. When the label is a reference to a program element, that is
    /// a [`NodeKind::Reference`] in it.
    Link,
    /// An image.
    Image,
    /// An address between `<` and `>`.
    Autolink,
    /// An HTML tag, comment or declaration in a line.
    HtmlInline,
    /// The end of a line with a break after it, and the mark that asks for it.
    HardBreak,
    /// A backslash, and the mark after it that is text.
    BackslashEscape,
    /// What could not be read as what it started as.
    Erroneous,
}
