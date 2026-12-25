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
    /// A field or a method outside every class, as in a compact source file (JLS 7.3, JEP 512).
    CompactSourceFile,
    /// A declaration of a module (JLS 7.7).
    ModuleDeclaration,
    /// A `private` method in an interface (JLS 9.4, JEP 213).
    PrivateInterfaceMethod,
    /// A resource of `try` that names a variable (JLS 14.20.3, JEP 213).
    ResourceThatIsAVariable,
    /// `<>` in the creation of an object of an anonymous class (JEP 213).
    InferredAnonymousClass,
    /// `var` as the type of a parameter of a lambda (JLS 15.27.1, JEP 323). Java 8 and 9 have a class of
    /// that name there.
    VarLambdaParameter,
    /// A `switch` that has a value (JLS 15.28, JEP 361).
    SwitchExpression,
    /// A pattern after an `instanceof` (JLS 15.20.2, JEP 394).
    PatternAfterInstanceof,
    /// A record pattern (JLS 14.30.1, JEP 440).
    RecordPattern,
    /// Any other pattern in a label of a `switch` (JLS 14.11.1, JEP 441).
    PatternInSwitch,
    /// `null` in a label of a `switch`, alone or before a `default` (JLS 14.11.1, JEP 441).
    CaseNull,
    /// `case a -> b;` in a `switch` (JLS 14.11.1, JEP 361).
    SwitchRule,
    /// `case a, b` in a `switch` (JLS 14.11.1, JEP 361).
    SeveralConstants,
    /// `record A(int b) {}` (JLS 8.10, JEP 395).
    Record,
    /// A `static` member of an inner class (JLS 8.1.3, JEP 395). A `static final` field with an
    /// initializer is none, because an older version may allow it.
    StaticMemberOfInnerClass,
    /// An enum in a block (JLS 14.3, JEP 395).
    LocalEnum,
    /// An interface in a block (JLS 14.3, JEP 395).
    LocalInterface,
    /// `sealed`, `non-sealed` and `permits` (JLS 8.1.1.2 and 8.1.6, JEP 409).
    SealedClass,
    /// `_` in place of the name of a variable (JLS 14.4, JEP 456).
    UnnamedVariable,
    /// `import module a;` (JLS 7.5.5, JEP 511).
    ModuleImport,
    /// A statement before the call of another constructor in a constructor (JEP 513).
    StatementBeforeConstructorCall,
}

impl Construct {
    /// Every construct, in order.
    pub const ALL: &[Self] = &[
        Self::TextBlock,
        Self::SpaceEscape,
        Self::CompactSourceFile,
        Self::ModuleDeclaration,
        Self::PrivateInterfaceMethod,
        Self::ResourceThatIsAVariable,
        Self::InferredAnonymousClass,
        Self::VarLambdaParameter,
        Self::SwitchExpression,
        Self::PatternAfterInstanceof,
        Self::RecordPattern,
        Self::PatternInSwitch,
        Self::CaseNull,
        Self::SwitchRule,
        Self::SeveralConstants,
        Self::Record,
        Self::StaticMemberOfInnerClass,
        Self::LocalEnum,
        Self::LocalInterface,
        Self::SealedClass,
        Self::UnnamedVariable,
        Self::ModuleImport,
        Self::StatementBeforeConstructorCall,
    ];

    /// The first Java version that has it and not only as a preview feature.
    pub const fn first_version(self) -> JavaVersion {
        match self {
            Self::TextBlock | Self::SpaceEscape => JavaVersion::JAVA_15,
            Self::ModuleDeclaration
            | Self::PrivateInterfaceMethod
            | Self::ResourceThatIsAVariable
            | Self::InferredAnonymousClass => JavaVersion::JAVA_9,
            Self::VarLambdaParameter => JavaVersion::JAVA_11,
            Self::SwitchExpression | Self::SwitchRule | Self::SeveralConstants => {
                JavaVersion::JAVA_14
            }
            Self::PatternAfterInstanceof
            | Self::Record
            | Self::StaticMemberOfInnerClass
            | Self::LocalEnum
            | Self::LocalInterface => JavaVersion::JAVA_16,
            Self::SealedClass => JavaVersion::JAVA_17,
            Self::RecordPattern | Self::PatternInSwitch | Self::CaseNull => JavaVersion::JAVA_21,
            Self::UnnamedVariable => JavaVersion::JAVA_22,
            Self::CompactSourceFile | Self::ModuleImport | Self::StatementBeforeConstructorCall => {
                JavaVersion::JAVA_25
            }
        }
    }
}

/// The syntax of a preview feature, where a file's text alone shows it. No Java version has it for good, and
/// Ferrocup supports none. The features are those of the newest version: primitive types in patterns,
/// `instanceof` and `switch` (JEP 532).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewConstruct {
    /// `a instanceof int` or `a instanceof int b`.
    PrimitiveTypeTest,
    /// `case int a:`.
    PrimitivePatternInSwitch,
}

impl fmt::Display for PreviewConstruct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::PrimitiveTypeTest => "a primitive type after `instanceof`",
            Self::PrimitivePatternInSwitch => "a primitive type in a pattern of a `switch`",
        })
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
            Self::CompactSourceFile => f.write_str("a field or a method outside a class"),
            Self::ModuleDeclaration => f.write_str("a module declaration"),
            Self::PrivateInterfaceMethod => f.write_str("a private method of an interface"),
            Self::StaticMemberOfInnerClass => f.write_str("a static member of an inner class"),
            Self::Record => f.write_str("a record"),
            Self::ResourceThatIsAVariable => f.write_str("a resource that names a variable"),
            Self::InferredAnonymousClass => f.write_str("`<>` with an anonymous class"),
            Self::StatementBeforeConstructorCall => {
                f.write_str("a statement before `this(...)` or `super(...)`")
            }
            Self::VarLambdaParameter => f.write_str("`var` for a parameter of a lambda"),
            Self::SwitchExpression => f.write_str("a `switch` with a value"),
            Self::PatternAfterInstanceof => f.write_str("a pattern after `instanceof`"),
            Self::RecordPattern => f.write_str("a record pattern"),
            Self::PatternInSwitch => f.write_str("a pattern in a `switch`"),
            Self::CaseNull => f.write_str("`case null`"),
            Self::SwitchRule => f.write_str("`->` in a `switch`"),
            Self::SeveralConstants => f.write_str("a `case` with several constants"),
            Self::LocalEnum => f.write_str("an enum in a block"),
            Self::LocalInterface => f.write_str("an interface in a block"),
            Self::UnnamedVariable => f.write_str("a variable without a name"),
            Self::SealedClass => f.write_str("a sealed class or interface"),
            Self::ModuleImport => f.write_str("a module import"),
        }
    }
}
