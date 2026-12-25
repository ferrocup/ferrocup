//! What can be wrong with the syntax of a file, and how each is worded.

use std::fmt;

use ferrocup_diagnostics::Diagnostic;
use ferrocup_java_lexer::LexErrorKind;
use ferrocup_java_syntax::SyntaxKind;
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use crate::Construct;

/// Something wrong with the syntax of a file, and where it is.
///
/// Something unexpected is at its token. Something missing is an empty range at the end of the token
/// before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    /// The bytes it is about.
    pub range: TextRange,
    /// What is wrong.
    pub kind: SyntaxErrorKind,
}

/// What is wrong with the syntax of a file. Its `Display` form is the message to a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyntaxErrorKind {
    /// What the lexer found. A token that is newer than the file's version is a
    /// [`NeedsVersion`](Self::NeedsVersion) instead, as every other construct is.
    Lex(LexErrorKind),
    /// Something else goes here.
    Expected {
        /// What goes here.
        expected: Expected,
        /// The token that is here and has no place, or `None` when something is only missing.
        found: Option<Found>,
    },
    /// Something newer than the Java version that the file is read as. Each construct is reported once
    /// in a file, at its first use.
    NeedsVersion {
        /// What it is.
        construct: Construct,
        /// The first Java version that has it.
        version: JavaVersion,
    },
    /// The code is nested deeper than [`NESTING_LIMIT`](crate::NESTING_LIMIT). Nothing after this
    /// place is read.
    TooDeep,
    /// The grammar can read it, and a rule of Java forbids it.
    Invalid(Rule),
}

/// What the grammar has at a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expected {
    /// A token of this kind.
    Token(SyntaxKind),
    /// A name.
    Name,
    /// A type.
    Type,
    /// The value of an element of an annotation.
    ElementValue,
    /// An expression.
    Expression,
    /// A constant of an enum.
    EnumConstant,
    /// A declaration.
    Declaration,
    /// Whatever the grammar has here. Only a mistake in the parser gives it.
    Other,
}

/// A token that has no place where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found(pub SyntaxKind);

/// A rule of Java that is no part of its grammar, or that only some versions have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// A Ctrl-Z that is written as a Unicode escape ends a file. JLS 3.5 can be read as allowing it,
    /// and javac refuses it from Java 27.
    EscapedCtrlZ,
    /// `_` is a keyword from Java 9, and so names nothing (JLS 3.9).
    UnderscoreAsName,
    /// This word, which has a meaning in some places, cannot name a type from the version on that gave
    /// it one (JLS 3.9). It is `var`, `yield`, `record`, `sealed` or `permits`.
    RestrictedTypeName(SyntaxKind),
    /// A primitive type and an array type have no member types (JLS 4.3). javac's parser accepts the
    /// text, and javac refuses it later.
    MemberOfNoClass,
    /// An array type takes no type arguments (JLS 10.1). javac's parser accepts the text, and javac
    /// refuses it later.
    ArgumentsOfAnArray,
    /// A modifier is there at most once (JLS 8.1.1, 8.3.1, 8.4.3 and 9.1.1).
    RepeatedModifier,
    /// Only a sealed class or interface has a `permits` clause (JLS 8.1.6 and 9.1.4).
    PermitsWithoutSealed,
    /// A component of a record has no modifier but annotations (JLS 8.10.1).
    ModifierOfComponent,
    /// Only the last parameter, or the last component of a record, has a `...` (JLS 8.4.1 and 8.10.1).
    VariableArityNotLast,
    /// Modifiers are a part of a declaration (JLS 7.6). javac accepts a file that holds nothing but
    /// modifiers and starts with an annotation.
    ModifiersAlone,
    /// Imports come before every declaration (JLS 7.3).
    ImportAfterDeclaration,
    /// A `;` alone is a declaration that declares nothing, and those come after the imports (JLS 7.3).
    /// javac refuses it from Java 21.
    SemicolonBeforeImport,
}

impl From<SyntaxError> for Diagnostic {
    fn from(error: SyntaxError) -> Self {
        Self::error(error.kind.to_string()).at(error.range)
    }
}

impl fmt::Display for SyntaxErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lex(kind) => kind.fmt(f),
            Self::Expected { expected, found } => {
                write!(f, "expected {expected}")?;
                match found {
                    Some(found) => write!(f, ", found {found}"),
                    None => Ok(()),
                }
            }
            Self::NeedsVersion { construct, version } => {
                write!(f, "{construct} needs Java {version}")
            }
            Self::TooDeep => f.write_str("this code is nested too deeply for Ferrocup to read"),
            Self::Invalid(rule) => rule.fmt(f),
        }
    }
}

impl fmt::Display for Expected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Token(kind) => token(*kind, f),
            Self::Name => f.write_str("a name"),
            Self::Type => f.write_str("a type"),
            Self::ElementValue => f.write_str("a value"),
            Self::Expression => f.write_str("an expression"),
            Self::EnumConstant => f.write_str("a constant of the enum"),
            Self::Declaration => f.write_str("a declaration"),
            Self::Other => f.write_str("something else"),
        }
    }
}

impl fmt::Display for Found {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        token(self.0, f)
    }
}

/// Writes a kind of token as a person calls it.
fn token(kind: SyntaxKind, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    if let Some(text) = kind.fixed_text() {
        return write!(f, "`{text}`");
    }
    f.write_str(match kind {
        SyntaxKind::Identifier => "a name",
        SyntaxKind::IntLiteral
        | SyntaxKind::LongLiteral
        | SyntaxKind::FloatLiteral
        | SyntaxKind::DoubleLiteral => "a number",
        SyntaxKind::CharLiteral => "a character literal",
        SyntaxKind::StringLiteral => "a string",
        SyntaxKind::TextBlock => "a text block",
        SyntaxKind::Eof => "the end of the file",
        // The grammar reads no other token whose text varies.
        _ => "something else",
    })
}

impl fmt::Display for Rule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::RestrictedTypeName(word) => {
                return write!(f, "{} cannot be the name of a type", Found(*word));
            }
            Self::MemberOfNoClass => "only a class or an interface has member types",
            Self::ArgumentsOfAnArray => "an array type has no type arguments",
            Self::RepeatedModifier => "this modifier is there twice",
            Self::PermitsWithoutSealed => "only a sealed class or interface has `permits`",
            Self::ModifierOfComponent => "a component of a record has no modifiers",
            Self::VariableArityNotLast => "only the last one can have a `...`",
            Self::ModifiersAlone => "a file cannot hold modifiers and nothing that they belong to",
            Self::ImportAfterDeclaration => "an import cannot come after a declaration",
            Self::EscapedCtrlZ => "a Ctrl-Z written as a Unicode escape cannot end a file",
            Self::UnderscoreAsName => "`_` is a keyword, and cannot be a name",
            Self::SemicolonBeforeImport => "a `;` on its own cannot stand before an import",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferrocup_text::Offset;

    #[test]
    fn each_error_has_words_of_its_own() {
        let expected = |expected, found| SyntaxErrorKind::Expected { expected, found };
        let semi = Expected::Token(SyntaxKind::Semi);
        for (kind, words) in [
            (
                SyntaxErrorKind::Lex(LexErrorKind::UnexpectedCharacters),
                "unexpected characters",
            ),
            (expected(semi, None), "expected `;`"),
            (
                expected(semi, Some(Found(SyntaxKind::Identifier))),
                "expected `;`, found a name",
            ),
            (
                expected(Expected::Declaration, Some(Found(SyntaxKind::RBrace))),
                "expected a declaration, found `}`",
            ),
            (
                expected(Expected::Name, Some(Found(SyntaxKind::DoubleLiteral))),
                "expected a name, found a number",
            ),
            (
                SyntaxErrorKind::NeedsVersion {
                    construct: Construct::ModuleImport,
                    version: JavaVersion::JAVA_25,
                },
                "a module import needs Java 25",
            ),
            (
                SyntaxErrorKind::TooDeep,
                "this code is nested too deeply for Ferrocup to read",
            ),
            (expected(Expected::Type, None), "expected a type"),
            (expected(Expected::ElementValue, None), "expected a value"),
            (
                expected(Expected::Expression, None),
                "expected an expression",
            ),
            (
                expected(Expected::EnumConstant, None),
                "expected a constant of the enum",
            ),
        ] {
            assert_eq!(kind.to_string(), words);
        }
    }

    #[test]
    fn each_rule_has_words_of_its_own() {
        for (rule, words) in [
            (Rule::RepeatedModifier, "this modifier is there twice"),
            (
                Rule::PermitsWithoutSealed,
                "only a sealed class or interface has `permits`",
            ),
            (
                Rule::ModifierOfComponent,
                "a component of a record has no modifiers",
            ),
            (
                Rule::VariableArityNotLast,
                "only the last one can have a `...`",
            ),
            (
                Rule::ModifiersAlone,
                "a file cannot hold modifiers and nothing that they belong to",
            ),
            (
                Rule::ImportAfterDeclaration,
                "an import cannot come after a declaration",
            ),
            (
                Rule::EscapedCtrlZ,
                "a Ctrl-Z written as a Unicode escape cannot end a file",
            ),
            (
                Rule::UnderscoreAsName,
                "`_` is a keyword, and cannot be a name",
            ),
            (
                Rule::RestrictedTypeName(SyntaxKind::VarKw),
                "`var` cannot be the name of a type",
            ),
            (
                Rule::MemberOfNoClass,
                "only a class or an interface has member types",
            ),
            (
                Rule::ArgumentsOfAnArray,
                "an array type has no type arguments",
            ),
            (
                Rule::SemicolonBeforeImport,
                "a `;` on its own cannot stand before an import",
            ),
        ] {
            assert_eq!(SyntaxErrorKind::Invalid(rule).to_string(), words);
        }
    }

    #[test]
    fn every_token_that_the_grammar_reads_has_words() {
        for &kind in SyntaxKind::ALL {
            if kind.is_token() && !kind.is_skipped() {
                assert_ne!(Found(kind).to_string(), "something else", "{kind:?}");
            }
        }
    }

    #[test]
    fn an_error_becomes_a_diagnostic_at_its_place() {
        let range = TextRange::empty(Offset::new(3));
        let kind = SyntaxErrorKind::TooDeep;
        assert_eq!(
            Diagnostic::from(SyntaxError { range, kind }),
            Diagnostic::error(kind.to_string()).at(range)
        );
    }
}
