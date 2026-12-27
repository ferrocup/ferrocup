//! What can be wrong with the syntax of a file, and how each is worded.

use std::fmt;

use ferrocup_diagnostics::Diagnostic;
use ferrocup_java_lexer::{LexErrorKind, NumberError};
use ferrocup_java_syntax::SyntaxKind;
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use crate::{Construct, PreviewConstruct};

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
    /// The syntax of a preview feature, at every Java version. Each construct is reported once in a file, at its
    /// first use.
    Preview {
        /// What it is.
        construct: PreviewConstruct,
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
    /// What a variable starts with.
    Initializer,
    /// The body of a method, or the `;` in its place.
    MethodBody,
    /// A statement.
    Statement,
    /// A label of a `switch`.
    SwitchLabel,
    /// What comes after the `->` of a `switch`.
    RuleBody,
    /// A resource of a `try`.
    Resource,
    /// A constant of an enum.
    EnumConstant,
    /// A directive of a module (JLS 7.7).
    Directive,
    /// In a record pattern (JLS 14.30.1).
    Pattern,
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
    /// A number has no value of its type, or is too large without the unary minus that would fit it in
    /// (JLS 3.10.1 and 3.10.2).
    Number(NumberError),
    /// Annotations are on the type before a `.class`, which has none (JLS 15.8.2).
    AnnotatedClassLiteral,
    /// `.this` or `.super` comes after something that is no name of a class (JLS 15.8.4 and 15.11.2).
    NotAfterAClass,
    /// Type arguments stand after a `.`, and no call of a method comes after them (JLS 15.12).
    TypeArgumentsWithoutCall,
    /// A wildcard is a type argument of a call, of a constructor, of a method reference or of the class of an
    /// inner object (JLS 8.8.7.1, 15.9, 15.12 and 15.13).
    ExplicitWildcard,
    /// From Java 14 on, a method named `yield` cannot be called by its name alone (JLS 3.9 and 15.12).
    CallOfYield,
    /// Before Java 15, an operator comes right after an `instanceof` that cannot take it as an operand
    /// (JLS 15.20.2 and 15.26).
    OperatorAfterTypeTest,
    /// Type arguments end in `>=`, which is one token (JLS 3.5).
    TypeArgumentsBeforeEquals,
    /// Annotations stand before an index (JLS 15.10.3).
    AnnotatedIndex,
    /// A declaration of a module is not the only one of its file, or a `;` comes before it (JLS 7.3).
    ModuleNotAlone,
    /// A file with a package has a field or a method outside every class (JLS 7.3).
    PackageOfCompactSourceFile,
    /// A declaration of a module has a modifier (JLS 7.7).
    ModifierOfModule,
    /// A pattern has a modifier other than `final` (JLS 14.30.1).
    ModifierOfPattern,
    /// A record pattern has a modifier, or its type an annotation (JLS 14.30.1).
    ModifierOfRecordPattern,
    /// A guard comes after a constant (JLS 14.11.1).
    GuardWithoutPattern,
    /// A `default` in a `case` does not come right after a `null` (JLS 14.11.1).
    DefaultInCase,
    /// Annotations stand before an expression that is no type of a method reference (JLS 15.13).
    AnnotatedExpression,
    /// A lambda stands in the label of a `switch`, where a `->` ends the label (JLS 14.11.1).
    LambdaInLabel,
    /// The parameters of a lambda are not all written in one way (JLS 15.27.1).
    MixedLambdaParameters,
    /// A new array has neither a length nor values (JLS 15.10.1).
    ArrayWithoutLength,
    /// A new array has both a length and values (JLS 15.10.1).
    ArrayWithLengthAndValues,
    /// The elements of a new array have a type with `<>` (JLS 15.10.1).
    ArrayOfInferred,
    /// Type arguments stand between `new` and the type of an array's elements (JLS 15.10.1).
    ArrayWithTypeArguments,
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
    /// Only a constructor has no type before its name, and its name is that of its class (JLS 8.4
    /// and 8.8).
    MethodWithoutType,
    /// A field of a record that is not one of its components is `static` (JLS 8.10.3).
    InstanceFieldInRecord,
    /// A record has no initializer but `static` ones (JLS 8.10.4).
    InitializerInRecord,
    /// An interface has no initializer (JLS 9.1.5).
    InitializerInInterface,
    /// An initializer has no modifier but one `static` (JLS 8.6 and 8.7).
    ModifierOfInitializer,
    /// A parameter has no modifier but `final` and annotations (JLS 8.4.1).
    ModifierOfParameter,
    /// A parameter has a `...` or brackets after its name, and not both (JLS 8.4.1).
    VariableArityWithBrackets,
    /// The receiver of a method is one object, with no `...` before it and no brackets after it (JLS
    /// 8.4).
    ReceiverAsArray,
    /// A parameter with a `.` in its name is a receiver, which ends in its only `this` (JLS 8.4).
    /// javac's parser accepts some that do not.
    ReceiverWithoutThis,
    /// A receiver is the first parameter (JLS 8.4).
    ReceiverNotFirst,
    /// A component of a record has no modifier but annotations (JLS 8.10.1).
    ModifierOfComponent,
    /// Only the last parameter, or the last component of a record, has a `...` (JLS 8.4.1 and 8.10.1).
    VariableArityNotLast,
    /// Only some expressions are a statement (JLS 14.8).
    NotAStatement,
    /// A declaration stands in a block, and not where a statement holds another (JLS 14.5).
    DeclarationAsBody,
    /// A `try` has a `catch`, a `finally` or a resource (JLS 14.20).
    TryAlone,
    /// A resource is declared, or is a variable or a field (JLS 14.20.3).
    NotAResource,
    /// A variable in the parentheses of a `for` or a `try` has no modifier but `final` and annotations
    /// (JLS 14.4 and 14.20.3).
    ModifierOfVariable,
    /// A class or an interface in a block is not sealed, and not `non-sealed` (JLS 14.3).
    SealedLocalClass,
    /// A variable that is declared with `var` has no brackets (JLS 14.4).
    InferredWithBrackets,
    /// `var` declares one variable (JLS 14.4).
    InferredWithOthers,
    /// A variable without a name has no brackets (JLS 14.4).
    UnnamedWithBrackets,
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
            Self::Preview { construct } => write!(
                f,
                "{construct} is a preview feature, which Ferrocup does not support"
            ),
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
            Self::Initializer => f.write_str("a value for the variable"),
            Self::MethodBody => f.write_str("a body or `;`"),
            Self::Statement => f.write_str("a statement"),
            Self::SwitchLabel => f.write_str("`case` or `default`"),
            Self::RuleBody => f.write_str("an expression, a block or a `throw`"),
            Self::Resource => f.write_str("a resource"),
            Self::EnumConstant => f.write_str("a constant of the enum"),
            Self::Pattern => f.write_str("a pattern"),
            Self::Directive => f.write_str("a directive of the module"),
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
            Self::Number(error) => return error.fmt(f),
            Self::AnnotatedClassLiteral => "the type before `.class` cannot have annotations",
            Self::NotAfterAClass => "only the name of a class can stand before this",
            Self::ExplicitWildcard => "a type argument here cannot be a wildcard",
            Self::TypeArgumentsWithoutCall => "type arguments here need the call of a method",
            Self::CallOfYield => {
                "a call of a method named `yield` needs something before it, as in `this.yield()`"
            }
            Self::TypeArgumentsBeforeEquals => "a `>=` cannot end type arguments",
            Self::ModuleNotAlone => "a module declaration must be the only declaration of its file",
            Self::PackageOfCompactSourceFile => "a file with a package cannot have a field or a method outside a class",
            Self::ModifierOfModule => "a module has no modifier but `open`",
            Self::ModifierOfPattern => "a pattern has no modifier but `final`",
            Self::ModifierOfRecordPattern => "a record pattern has no modifiers and no annotations",
            Self::GuardWithoutPattern => "only a pattern can have a `when` after it",
            Self::DefaultInCase => "a `default` in a `case` can only come right after `null`",
            Self::AnnotatedExpression => {
                "annotations here can only be on the type of a method reference"
            }
            Self::LambdaInLabel => "a lambda cannot stand in the label of a `switch`",
            Self::MixedLambdaParameters => {
                "the parameters of a lambda must all have a type, all have `var`, or all have neither"
            }
            Self::AnnotatedIndex => "an index cannot have annotations",
            Self::OperatorAfterTypeTest => {
                "an `instanceof` before this operator needs parentheses around it"
            }
            Self::ArrayWithoutLength => "a new array needs a length, or its values",
            Self::ArrayWithLengthAndValues => "a new array cannot have both a length and values",
            Self::ArrayOfInferred => "an array cannot be created with `<>`",
            Self::ArrayWithTypeArguments => {
                "type arguments cannot stand before the type of an array"
            }
            Self::MemberOfNoClass => "only a class or an interface has member types",
            Self::ArgumentsOfAnArray => "an array type has no type arguments",
            Self::RepeatedModifier => "this modifier is there twice",
            Self::PermitsWithoutSealed => "only a sealed class or interface has `permits`",
            Self::MethodWithoutType => {
                "a method needs a return type, and a constructor has the name of its class"
            }
            Self::InstanceFieldInRecord => "a field declared in a record must be static",
            Self::InitializerInRecord => "a record can only have static initializers",
            Self::InitializerInInterface => "an interface cannot have an initializer",
            Self::ModifierOfInitializer => "an initializer has no modifier but `static`",
            Self::ModifierOfParameter => "a parameter has no modifier but `final`",
            Self::VariableArityWithBrackets => {
                "a parameter with a `...` cannot have brackets after its name"
            }
            Self::ReceiverAsArray => "`this` cannot be an array as a parameter",
            Self::ReceiverWithoutThis => "a parameter with a `.` in its name must end in `this`",
            Self::ReceiverNotFirst => "`this` can only be the first parameter of a method",
            Self::ModifierOfComponent => "a component of a record has no modifiers",
            Self::VariableArityNotLast => "only the last one can have a `...`",
            Self::NotAStatement => "this expression cannot be a statement",
            Self::DeclarationAsBody => "a declaration can only stand in a block",
            Self::TryAlone => "a `try` needs a `catch`, a `finally` or a resource",
            Self::NotAResource => "only a variable can be a resource",
            Self::ModifierOfVariable => "this variable can have no modifier but `final`",
            Self::SealedLocalClass => "a class in a block cannot be sealed",
            Self::InferredWithBrackets => {
                "a variable that is declared with `var` cannot have brackets"
            }
            Self::InferredWithOthers => "`var` can only declare one variable",
            Self::UnnamedWithBrackets => "a variable without a name cannot have brackets",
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
                SyntaxErrorKind::Preview {
                    construct: PreviewConstruct::PrimitiveTypeTest,
                },
                "a primitive type after `instanceof` is a preview feature, which Ferrocup does not support",
            ),
            (
                SyntaxErrorKind::Preview {
                    construct: PreviewConstruct::PrimitivePatternInSwitch,
                },
                "a primitive type in a pattern of a `switch` is a preview feature, which Ferrocup does not support",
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
                expected(Expected::Initializer, None),
                "expected a value for the variable",
            ),
            (
                expected(Expected::MethodBody, None),
                "expected a body or `;`",
            ),
            (expected(Expected::Statement, None), "expected a statement"),
            (
                expected(Expected::SwitchLabel, None),
                "expected `case` or `default`",
            ),
            (
                expected(Expected::RuleBody, None),
                "expected an expression, a block or a `throw`",
            ),
            (expected(Expected::Resource, None), "expected a resource"),
            (
                expected(Expected::EnumConstant, None),
                "expected a constant of the enum",
            ),
            (expected(Expected::Pattern, None), "expected a pattern"),
            (
                expected(Expected::Directive, None),
                "expected a directive of the module",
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
                Rule::MethodWithoutType,
                "a method needs a return type, and a constructor has the name of its class",
            ),
            (
                Rule::InstanceFieldInRecord,
                "a field declared in a record must be static",
            ),
            (
                Rule::InitializerInRecord,
                "a record can only have static initializers",
            ),
            (
                Rule::InitializerInInterface,
                "an interface cannot have an initializer",
            ),
            (
                Rule::ModifierOfInitializer,
                "an initializer has no modifier but `static`",
            ),
            (
                Rule::ModifierOfParameter,
                "a parameter has no modifier but `final`",
            ),
            (
                Rule::VariableArityWithBrackets,
                "a parameter with a `...` cannot have brackets after its name",
            ),
            (
                Rule::ReceiverAsArray,
                "`this` cannot be an array as a parameter",
            ),
            (
                Rule::ReceiverNotFirst,
                "`this` can only be the first parameter of a method",
            ),
            (
                Rule::ReceiverWithoutThis,
                "a parameter with a `.` in its name must end in `this`",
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
    fn each_rule_of_a_file_has_words_of_its_own() {
        for (rule, words) in [
            (
                Rule::ModuleNotAlone,
                "a module declaration must be the only declaration of its file",
            ),
            (
                Rule::PackageOfCompactSourceFile,
                "a file with a package cannot have a field or a method outside a class",
            ),
            (
                Rule::ModifierOfModule,
                "a module has no modifier but `open`",
            ),
        ] {
            assert_eq!(SyntaxErrorKind::Invalid(rule).to_string(), words);
        }
    }

    #[test]
    fn each_rule_of_expressions_has_words_of_its_own() {
        for (rule, words) in [
            (
                Rule::Number(NumberError::TooLarge),
                "this number is too large for its type",
            ),
            (
                Rule::AnnotatedClassLiteral,
                "the type before `.class` cannot have annotations",
            ),
            (
                Rule::NotAfterAClass,
                "only the name of a class can stand before this",
            ),
            (
                Rule::ExplicitWildcard,
                "a type argument here cannot be a wildcard",
            ),
            (
                Rule::TypeArgumentsWithoutCall,
                "type arguments here need the call of a method",
            ),
            (
                Rule::CallOfYield,
                "a call of a method named `yield` needs something before it, as in `this.yield()`",
            ),
            (
                Rule::TypeArgumentsBeforeEquals,
                "a `>=` cannot end type arguments",
            ),
            (
                Rule::ModifierOfPattern,
                "a pattern has no modifier but `final`",
            ),
            (
                Rule::ModifierOfRecordPattern,
                "a record pattern has no modifiers and no annotations",
            ),
            (
                Rule::GuardWithoutPattern,
                "only a pattern can have a `when` after it",
            ),
            (
                Rule::DefaultInCase,
                "a `default` in a `case` can only come right after `null`",
            ),
            (
                Rule::AnnotatedExpression,
                "annotations here can only be on the type of a method reference",
            ),
            (
                Rule::LambdaInLabel,
                "a lambda cannot stand in the label of a `switch`",
            ),
            (
                Rule::MixedLambdaParameters,
                "the parameters of a lambda must all have a type, all have `var`, or all have neither",
            ),
            (Rule::AnnotatedIndex, "an index cannot have annotations"),
            (
                Rule::OperatorAfterTypeTest,
                "an `instanceof` before this operator needs parentheses around it",
            ),
            (
                Rule::ArrayWithoutLength,
                "a new array needs a length, or its values",
            ),
            (
                Rule::ArrayWithLengthAndValues,
                "a new array cannot have both a length and values",
            ),
            (
                Rule::ArrayOfInferred,
                "an array cannot be created with `<>`",
            ),
            (
                Rule::ArrayWithTypeArguments,
                "type arguments cannot stand before the type of an array",
            ),
        ] {
            assert_eq!(SyntaxErrorKind::Invalid(rule).to_string(), words);
        }
    }

    #[test]
    fn each_rule_of_statements_has_words_of_its_own() {
        for (rule, words) in [
            (Rule::NotAStatement, "this expression cannot be a statement"),
            (
                Rule::DeclarationAsBody,
                "a declaration can only stand in a block",
            ),
            (
                Rule::TryAlone,
                "a `try` needs a `catch`, a `finally` or a resource",
            ),
            (Rule::NotAResource, "only a variable can be a resource"),
            (
                Rule::ModifierOfVariable,
                "this variable can have no modifier but `final`",
            ),
            (
                Rule::SealedLocalClass,
                "a class in a block cannot be sealed",
            ),
            (
                Rule::InferredWithBrackets,
                "a variable that is declared with `var` cannot have brackets",
            ),
            (
                Rule::InferredWithOthers,
                "`var` can only declare one variable",
            ),
            (
                Rule::UnnamedWithBrackets,
                "a variable without a name cannot have brackets",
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
