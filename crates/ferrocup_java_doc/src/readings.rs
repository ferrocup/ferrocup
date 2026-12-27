//! What the JDK reads in another way from some version on, and the tags that it knows at each. The
//! design document has the table that this follows.

use std::borrow::Cow;

use ferrocup_java_version::JavaVersion;

/// How the JDK of one version reads a comment.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Readings {
    version: JavaVersion,
}

/// A reading that a version of the JDK began with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reading {
    /// The name of a tag may hold a `-` and a `:`, and that of an attribute a `-`.
    DashInNames,
    /// `<!doctype>` is a node of its own.
    Doctype,
    /// A `>` that closes nothing is text.
    LoneGreaterThan,
    /// A reference may start with a module.
    Modules,
    /// An `@` at the start of a line does not end a tag that holds raw text.
    AtSignInRawText,
    /// The name of a block tag in braces is that of an unknown tag.
    BlockNamesInBraces,
    /// The quote that starts the value of an attribute ends the start of its line, so that an `@`
    /// after the element is text. Before, a line that ended earlier in the element was the start of
    /// one also for an `@` in the value.
    QuoteEndsLineStart,
    /// The label of a tag may hold inline tags.
    TagsInLabels,
    /// A reference may end with an anchor.
    Anchors,
    /// `{@value}` may start with a format.
    ValueFormat,
    /// A name without a `#` in `{@value}` is that of a member. Before, it was that of a type.
    LoneMembers,
    /// `<![CDATA[` starts text that runs to `]]>`, and a `<!` that starts nothing is erroneous as a
    /// whole.
    Cdata,
    /// A tag that takes the name of a type does not take a member.
    TypesOnly,
    /// `@@`, `@*` and `@/` are escapes where they would mean something else.
    Escapes,
    /// The name of a block tag ends the start of its line, so that an `@` after it is text.
    NameEndsLineStart,
    /// An `@` does not end a tag that holds a label. Before, one did on every line after the first, but
    /// for one after an element, an entity, a tag or a brace on its line.
    AtSignInLabels,
    /// A word that a tag takes ends at the `}` that has no `{` in it. Before, one `}` fewer was
    /// passed over, unless a `{@` was in the word.
    BracesInWords,
    /// Asterisks and white space alone on the line of the `*/` are no content, and neither is white
    /// space that is alone on an earlier line with no asterisk.
    LastMargin,
    /// `{@inheritDoc}` takes a reference.
    InheritFrom,
    /// `{@@` is an escape in the label of a tag too, and its brace counts.
    EscapedTagInLabels,
    /// An `@` at the start of a line does not end the quoted value of an attribute.
    AtSignInValues,
    /// The white space that all lines start with is no content, when the comment starts on a line of its
    /// own, or its first line starts with white space of Unicode after its blanks.
    SharedIndentation,
}

impl Reading {
    /// The first version that reads a comment so.
    fn since(self) -> JavaVersion {
        match self {
            Self::DashInNames => JavaVersion::JAVA_9,
            Self::Doctype => JavaVersion::JAVA_10,
            Self::LoneGreaterThan | Self::Modules | Self::AtSignInRawText => JavaVersion::JAVA_15,
            Self::BlockNamesInBraces | Self::QuoteEndsLineStart => JavaVersion::JAVA_16,
            Self::TagsInLabels => JavaVersion::JAVA_17,
            Self::Anchors
            | Self::ValueFormat
            | Self::LoneMembers
            | Self::Cdata
            | Self::TypesOnly => JavaVersion::JAVA_20,
            Self::Escapes
            | Self::NameEndsLineStart
            | Self::AtSignInLabels
            | Self::BracesInWords
            | Self::LastMargin => JavaVersion::JAVA_21,
            Self::InheritFrom => JavaVersion::JAVA_22,
            Self::EscapedTagInLabels => JavaVersion::JAVA_23,
            Self::AtSignInValues => JavaVersion::JAVA_24,
            Self::SharedIndentation => JavaVersion::JAVA_25,
        }
    }
}

/// What a tag in braces takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InlineTag {
    /// Text that is not read further: `{@code}`, `{@literal}` and a tag that is not known.
    Raw {
        /// Whether the tag is one that the JDK knows.
        known: bool,
    },
    /// Nothing: `{@docRoot}`.
    Nothing,
    /// A reference, or nothing: `{@inheritDoc}`.
    InheritDoc,
    /// A reference and a label: `{@link}` and `{@linkplain}`.
    Link,
    /// A format and a reference, or either, or nothing: `{@value}`.
    Value,
    /// A term and a description: `{@index}`.
    Index,
    /// The name of a property: `{@systemProperty}`.
    SystemProperty,
    /// A description: `{@summary}` and `{@return}`.
    Description,
    /// Attributes and a body: `{@snippet}`.
    Snippet,
    /// It is a block tag, and is not read in braces.
    Misplaced,
}

/// What a block tag takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BlockTag {
    /// A description, as an unknown tag does.
    Description,
    /// The name of a parameter and a description: `@param`.
    Param,
    /// The name of a type and a description, such as `@throws`.
    Type,
    /// A reference and a label, a string, or HTML: `@see`.
    See,
    /// A name, a type and a description: `@serialField`.
    SerialField,
    /// An address and a title: `@spec`.
    Spec,
    /// It is an inline tag, and is not read without braces.
    Misplaced,
}

impl Readings {
    pub(crate) fn new(version: JavaVersion) -> Self {
        Self { version }
    }

    /// Whether the version reads a comment so.
    pub(crate) fn has(self, reading: Reading) -> bool {
        self.version >= reading.since()
    }

    /// Whether a name of Java may start with a character (JLS 3.8). The JDK of each version was seen to
    /// take the characters that a name in code may have at that version.
    pub(crate) fn starts_name(self, character: char) -> bool {
        ferrocup_java_lexer::starts_name(character, self.version)
    }

    /// Whether a name of Java may go on with a character.
    pub(crate) fn continues_name(self, character: char) -> bool {
        ferrocup_java_lexer::continues_name(character, self.version)
    }

    /// The text of a name for comparing it with a word, without the characters that a name ignores.
    pub(crate) fn name_text(self, written: &str) -> Cow<'_, str> {
        ferrocup_java_lexer::name_text(written, self.version)
    }

    /// The tag that `{@name` starts.
    pub(crate) fn inline_tag(self, name: &str) -> InlineTag {
        let (tag, since) = match name {
            "code" | "literal" => return InlineTag::Raw { known: true },
            "docRoot" => return InlineTag::Nothing,
            "inheritDoc" => return InlineTag::InheritDoc,
            "link" | "linkplain" => return InlineTag::Link,
            "value" => return InlineTag::Value,
            "index" => (InlineTag::Index, JavaVersion::JAVA_9),
            "summary" => (InlineTag::Description, JavaVersion::JAVA_10),
            "systemProperty" => (InlineTag::SystemProperty, JavaVersion::JAVA_12),
            "return" => (InlineTag::Description, JavaVersion::JAVA_16),
            "snippet" => (InlineTag::Snippet, JavaVersion::JAVA_18),
            _ => (InlineTag::Raw { known: false }, JavaVersion::OLDEST),
        };
        if self.version >= since && tag != (InlineTag::Raw { known: false }) {
            tag
        } else if !self.has(Reading::BlockNamesInBraces) && self.is_block_tag(name) {
            InlineTag::Misplaced
        } else {
            InlineTag::Raw { known: false }
        }
    }

    /// The tag that `@name` starts at the start of a line.
    pub(crate) fn block_tag(self, name: &str) -> BlockTag {
        let since = |version, tag| {
            if self.version >= version {
                tag
            } else {
                BlockTag::Description
            }
        };
        match name {
            "param" => BlockTag::Param,
            "throws" | "exception" => BlockTag::Type,
            "provides" | "uses" => since(JavaVersion::JAVA_9, BlockTag::Type),
            "see" => BlockTag::See,
            "serialField" => BlockTag::SerialField,
            "spec" => since(JavaVersion::JAVA_20, BlockTag::Spec),
            // `@return` is a block tag too.
            "return" => BlockTag::Description,
            _ => match self.inline_tag(name) {
                InlineTag::Raw { known: false } | InlineTag::Misplaced => BlockTag::Description,
                _ => BlockTag::Misplaced,
            },
        }
    }

    /// Whether the JDK of the version, one before 16, knows a block tag of this name.
    fn is_block_tag(self, name: &str) -> bool {
        match name {
            "author" | "deprecated" | "exception" | "param" | "return" | "see" | "serial"
            | "serialData" | "serialField" | "since" | "throws" | "version" => true,
            "hidden" | "provides" | "uses" => self.version >= JavaVersion::JAVA_9,
            _ => false,
        }
    }

    /// Whether a word cannot be the name of a type, or of anything else when `is_type` is false.
    ///
    /// The words that only a type cannot have are those of JLS 3.8 and 3.9. Each is refused from the
    /// version that was seen to refuse it, which may be one where the word was still a preview.
    pub(crate) fn is_reserved(self, word: &str, is_type: bool) -> bool {
        let since = match word {
            "var" => JavaVersion::JAVA_10,
            "yield" => JavaVersion::JAVA_13,
            "record" => JavaVersion::JAVA_14,
            "sealed" | "permits" => JavaVersion::JAVA_15,
            _ => return KEYWORDS.contains(&word),
        };
        is_type && self.version >= since
    }
}

/// The keywords and the literals that no name can be (JLS 3.9 and 3.10), but for the names of the
/// primitive types and `void`, which a reference may hold. `_` was seen to be refused on JDK 8 too.
const KEYWORDS: &[&str] = &[
    "_",
    "abstract",
    "assert",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "interface",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "volatile",
    "while",
];
