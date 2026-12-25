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
    /// A `private` method in an interface (JLS 9.4, JEP 213).
    PrivateInterfaceMethod,
    /// `record A(int b) {}` (JLS 8.10, JEP 395).
    Record,
    /// A `static` member of an inner class (JLS 8.1.3, JEP 395). A `static final` field with an
    /// initializer is none, because an older version may allow it.
    StaticMemberOfInnerClass,
    /// `sealed`, `non-sealed` and `permits` (JLS 8.1.1.2 and 8.1.6, JEP 409).
    SealedClass,
    /// `import module a;` (JLS 7.5.5, JEP 511).
    ModuleImport,
}

impl Construct {
    /// Every construct, in order.
    pub const ALL: &[Self] = &[
        Self::TextBlock,
        Self::SpaceEscape,
        Self::PrivateInterfaceMethod,
        Self::Record,
        Self::StaticMemberOfInnerClass,
        Self::SealedClass,
        Self::ModuleImport,
    ];

    /// The first Java version that has it and not only as a preview feature.
    pub const fn first_version(self) -> JavaVersion {
        match self {
            Self::TextBlock | Self::SpaceEscape => JavaVersion::JAVA_15,
            Self::PrivateInterfaceMethod => JavaVersion::JAVA_9,
            Self::Record | Self::StaticMemberOfInnerClass => JavaVersion::JAVA_16,
            Self::SealedClass => JavaVersion::JAVA_17,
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
            Self::PrivateInterfaceMethod => f.write_str("a private method of an interface"),
            Self::StaticMemberOfInnerClass => f.write_str("a static member of an inner class"),
            Self::Record => f.write_str("a record"),
            Self::SealedClass => f.write_str("a sealed class or interface"),
            Self::ModuleImport => f.write_str("a module import"),
        }
    }
}
