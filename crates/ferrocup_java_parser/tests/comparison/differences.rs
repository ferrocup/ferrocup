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
        }
    }
}
