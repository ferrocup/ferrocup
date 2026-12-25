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
}

/// An input that shows a difference, the versions whose answers show it, and how often each does.
type Shown = (&'static str, RangeInclusive<u8>, usize);

impl Difference {
    pub(crate) const ALL: &[Self] = &[
        Self::EmptyDocumentationComment,
        Self::LineCommentAtTheEnd,
        Self::TextAfterCtrlZ,
    ];

    /// What a report calls it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::EmptyDocumentationComment => "empty-documentation-comment",
            Self::LineCommentAtTheEnd => "line-comment-at-the-end",
            Self::TextAfterCtrlZ => "text-after-ctrl-z",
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
        }
    }
}
