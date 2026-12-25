//! What Java has gained since version 8, as far as the text of a file shows it.

use std::fmt;

use ferrocup_java_lexer::NewerToken;
use ferrocup_java_version::JavaVersion;

/// Something of Java that not every version Ferrocup reads has. Its `Display` form is what a message
/// calls it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Construct {
    /// A text block (JLS 3.10.6, JEP 378).
    TextBlock,
    /// The escape sequence of a space, a backslash and an `s` (JLS 3.10.7, JEP 378).
    SpaceEscape,
    /// `import module a;` (JLS 7.5.5, JEP 511).
    ModuleImport,
}

impl Construct {
    /// Every construct, in order.
    pub const ALL: &[Self] = &[Self::TextBlock, Self::SpaceEscape, Self::ModuleImport];

    /// The first Java version that has it and not only as a preview feature.
    pub const fn first_version(self) -> JavaVersion {
        match self {
            Self::TextBlock | Self::SpaceEscape => JavaVersion::JAVA_15,
            Self::ModuleImport => JavaVersion::JAVA_25,
        }
    }
}

impl From<NewerToken> for Construct {
    fn from(token: NewerToken) -> Self {
        match token {
            NewerToken::TextBlock => Self::TextBlock,
            NewerToken::SpaceEscape => Self::SpaceEscape,
        }
    }
}

impl fmt::Display for Construct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TextBlock => NewerToken::TextBlock.fmt(f),
            Self::SpaceEscape => NewerToken::SpaceEscape.fmt(f),
            Self::ModuleImport => f.write_str("a module import"),
        }
    }
}
