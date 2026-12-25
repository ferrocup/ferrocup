//! The places where Ferrocup departs from javac on purpose. Any other difference fails the tests.
//!
//! A new entry needs the maintainer's yes. Its rule is in `main.rs`, and recognizes the difference
//! from what the two sides say, never from the name of a file.

use std::ops::RangeInclusive;

/// A known difference from javac.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Difference {
    /// `/**/` is a `/* */` comment with nothing in it (JLS 3.7), and documents nothing. javac gives
    /// it as a documentation comment. The maintainer decided it.
    EmptyDocumentationComment,
    /// The scanner of javac gives no `//` comment that the file ends in. Ferrocup drops no comment.
    /// The maintainer decided it.
    LineCommentAtTheEnd,
    /// The javac of JDK 16 to 26 stops at a Ctrl-Z wherever a token would start, and accepts the
    /// file whatever follows. JLS 3.5 has it only as the last character, so Ferrocup reports it: the
    /// rest of the file would be dropped without a word.
    TextAfterCtrlZ,
    /// javac accepts a file that holds nothing but modifiers, when the first is an annotation. They
    /// belong to nothing, and no production has them there (JLS 7.3).
    ModifiersAlone,
    /// javac's parser goes on after a primitive type or an array type that a `.` and a name follow, as
    /// in `int.A`. Neither has member types, and no production has it (JLS 4.3).
    MemberOfNoClass,
    /// javac's parser takes type arguments after an array type, as in `A[]<B>`. No production has them
    /// there (JLS 10.1).
    ArgumentsOfAnArray,
    /// javac's parser takes some parameters with a `.` in their name that do not end in their only
    /// `this`, and no production has them (JLS 8.4). The javac of Java 8 to 10 takes `A b.c` as the
    /// first one, that of Java 11 to 27 takes it as a later one, and as a component of a record, and each
    /// takes `A b.this.c.this`.
    ReceiverWithoutThis,
    /// The parser of javac 8 takes a `private` method in an interface, which is new in Java 9 (JEP
    /// 213). The maintainer decided that Ferrocup reports what a file's text shows.
    PrivateInterfaceMethod,
    /// The javac of Java 8 to 15 finds a `static` member of an inner class only after parsing (JLS
    /// 8.1.3, JEP 395). The maintainer decided the same.
    StaticMemberOfInnerClass,
    /// The javac of Java 8 to 15 refuses an enum in a block while parsing, but one with a modifier only
    /// later (JLS 14.3, JEP 395). The maintainer decided the same.
    LocalEnum,
    /// The javac of Java 8 to 15 finds an interface in a block only after parsing (JLS 14.3, JEP 395).
    /// The maintainer decided the same.
    LocalInterface,
}

/// An input that shows a difference, the versions whose answers show it, and how often each does.
type Shown = (&'static str, RangeInclusive<u8>, usize);

impl Difference {
    pub(crate) const ALL: &[Self] = &[
        Self::EmptyDocumentationComment,
        Self::LineCommentAtTheEnd,
        Self::TextAfterCtrlZ,
        Self::ModifiersAlone,
        Self::MemberOfNoClass,
        Self::ArgumentsOfAnArray,
        Self::ReceiverWithoutThis,
        Self::PrivateInterfaceMethod,
        Self::StaticMemberOfInnerClass,
        Self::LocalEnum,
        Self::LocalInterface,
    ];

    /// What a report calls it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::EmptyDocumentationComment => "empty-documentation-comment",
            Self::LineCommentAtTheEnd => "line-comment-at-the-end",
            Self::TextAfterCtrlZ => "text-after-ctrl-z",
            Self::ModifiersAlone => "modifiers-alone",
            Self::MemberOfNoClass => "member-of-no-class",
            Self::ArgumentsOfAnArray => "arguments-of-an-array",
            Self::ReceiverWithoutThis => "receiver-without-this",
            Self::PrivateInterfaceMethod => "private-method-of-an-interface",
            Self::StaticMemberOfInnerClass => "static-member-of-an-inner-class",
            Self::LocalEnum => "local-enum",
            Self::LocalInterface => "local-interface",
        }
    }

    /// Every hand-written input that has it. It applies to no other.
    pub(crate) fn shown_by(self) -> &'static [Shown] {
        match self {
            Self::EmptyDocumentationComment => &[
                ("empty-documentation-comment", 8..=27, 2),
                ("documentation-lines-apart", 8..=27, 1),
                ("separators-and-operators", 8..=27, 1),
            ],
            Self::LineCommentAtTheEnd => &[
                ("line-comment-at-the-end", 8..=27, 1),
                ("line-comment-alone", 8..=27, 1),
                ("empty-line-comment-at-the-end", 8..=27, 1),
                ("line-comment-and-ctrl-z", 8..=27, 1),
                ("ctrl-z-in-a-comment-alone", 8..=27, 1),
                // From Java 23 it is documentation, and javac gives it.
                ("documentation-line-at-the-end", 8..=22, 1),
                ("escaped-ctrl-z-in-a-comment-alone", 8..=22, 1),
            ],
            Self::TextAfterCtrlZ => &[
                ("ctrl-z-and-line-feed", 16..=26, 1),
                ("ctrl-z-in-the-middle", 16..=26, 1),
            ],
            Self::ModifiersAlone => &[("modifiers-alone", 8..=27, 1)],
            Self::MemberOfNoClass => &[("member-of-no-class", 8..=27, 2)],
            Self::ArgumentsOfAnArray => &[("arguments-of-an-array", 8..=27, 1)],
            Self::ReceiverWithoutThis => &[
                ("receiver-without-this", 8..=10, 1),
                ("later-parameter-with-a-dot", 11..=27, 1),
                ("receiver-with-this-twice", 8..=27, 1),
                ("component-with-a-dot", 16..=27, 1),
                ("catch-parameter-with-a-dot", 11..=27, 1),
            ],
            Self::PrivateInterfaceMethod => &[("private-method-of-an-interface", 8..=8, 1)],
            Self::StaticMemberOfInnerClass => &[("static-member-of-an-inner-class", 8..=15, 1)],
            Self::LocalEnum => &[("local-enum-with-a-modifier", 8..=15, 1)],
            Self::LocalInterface => &[("local-interface", 8..=15, 1)],
        }
    }
}
