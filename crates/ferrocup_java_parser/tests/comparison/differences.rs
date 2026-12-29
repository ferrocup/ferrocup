//! The places where Ferrocup departs from javac on purpose. Any other difference fails the tests.
//!
//! A new entry needs the maintainer's yes. Its rule is in `main.rs`, and recognizes the difference
//! from what the two sides say, never from the name of a file.

use std::ops::RangeInclusive;

/// A known difference from javac.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Difference {
    /// `/**/` is a `/* */` comment with nothing in it (JLS 3.7), and documents nothing. javac gives
    /// it as a documentation comment, and gives it to a declaration. The maintainer decided it.
    EmptyDocumentationComment,
    /// The javac of Java 21 to 27 gives the first declaration of a file, after a `;`, the documentation
    /// comment before that `;`, and one after it only to a field or a method without modifiers. Ferrocup
    /// reads the `;` as it does in the body of a class, where a comment before it documents nothing.
    DocumentationBeforeASemicolon,
    /// The javac of Java 25 to 27 gives a field or a method outside every class the documentation comment
    /// between its modifiers and what follows them, when none is before it. It gives none to one in a
    /// class, and Ferrocup treats the two alike.
    DocumentationAfterModifiers,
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
    /// The javac of Java 8 finds `<>` with an anonymous class only after parsing (JLS 15.9, JEP 213).
    /// The maintainer decided the same.
    InferredAnonymousClass,
    /// The javac of Java 8 to 24 finds a statement before the call of another constructor only after
    /// parsing (JLS 8.8.7, JEP 513). The maintainer decided the same.
    StatementBeforeConstructorCall,
    /// javac's parser takes a field with type arguments before it when `this`, `super`, `class`, `new` or
    /// more type arguments come after it, as in `a.<B>c.<D>e()`. That of Java 8 and 9 also takes one with
    /// a name after it, as in `a.<B>c.d()`. Only a method has them (JLS 15.12).
    TypeArgumentsWithoutCall,
    /// The javac of Java 8 to 13 takes `C + d` in `b instanceof C + d` for the type, and that of Java 8
    /// to 14 `C += d` in `b instanceof C += d`. Each refuses it only after parsing. No production has
    /// either (JLS 15.20.2 and 15.26).
    OperatorAfterTypeTest,
    /// javac's parser takes the `>=` in `b instanceof C<D>=e` for the end of the type arguments and an
    /// `=`. It is one token (JLS 3.5), and no production assigns to a type test (JLS 15.26).
    CloserWithAnEquals,
    /// javac's parser takes annotations before an index after most expressions, as in `a[1] @B [2]`, and
    /// leaves them out of its tree. No production has them (JLS 15.10.3).
    AnnotatedIndex,
    /// javac's parser takes annotations before an expression that is no type and has a `::` after it, as
    /// in `@A b()::c`, up to Java 25, and before a class literal there at every version. Only a type has
    /// them (JLS 15.13).
    AnnotatedExpression,
    /// The javac of each version takes some lambdas as the constant of a label, as in `case (() -> a):`,
    /// and refuses others, by how the parameters are written. No constant is a lambda (JLS 14.11.1 and
    /// 15.29), and a `->` ends a label. A guard is any expression, and is no part of this.
    LambdaInLabel,
    /// The javac of Java 8 to 10 takes some receivers as the parameter of a lambda, as in
    /// `(A a.this) -> b`. Only a method has one (JLS 8.4 and 15.27.1).
    ReceiverOfALambda,
    /// `case a():`, which is a record pattern (JLS 14.30.1). The javac of Java 8 to 18 reads a call, which
    /// no label can have (JLS 14.11.1 and 15.29).
    CallInALabel,
    /// `case a<b> c:`, which is a type pattern (JLS 14.30.1). The javac of Java 8 to 16 reads two
    /// comparisons, the second of a truth value, which no version has (JLS 15.20.1).
    ComparisonInALabel,
    /// A constant that javac takes a part of for a pattern, from Java 17 or 19 on, and refuses: one with a call
    /// or with comparisons, as in `case a() + 1:` and `case a < b ? c > d ? 1 : 2 : 3:`. The second is a
    /// constant (JLS 15.29), which javac is wrong to refuse.
    ConstantLikeAPattern,
    /// A type pattern or a record pattern whose type has a `.` or brackets after type arguments, as in
    /// `case a<b>[] c:`. JLS 14.30.1 has both. The javac of Java 21 to 23 refuses the first, and that of
    /// Java 21 to 26 the second, unless a modifier comes before the type. Inside a record pattern, an
    /// annotation alone does not help.
    TypeOfAPatternInALabel,
    /// A primitive type after `instanceof`, which is the syntax of a preview feature (JEP 532). javac's parser
    /// reads it at every version, or from Java 16 with a name after it, and refuses it later.
    PrimitiveTypeTest,
    /// A pattern in a label with a primitive type, which is the same feature. javac's parser reads it from
    /// Java 21.
    PrimitivePatternInSwitch,
    /// A field outside every class that has brackets after its first name, as in `int a[];`, or that declares
    /// several at Java 25 and gives the first no value. JLS 7.3 and 8.3 have both, and javac's parser refuses them there alone.
    FieldsOutsideAClass,
    /// A comma of a lambda's parameters with no parameter before it, as in `(, a) -> b`, which javac's parser
    /// takes from Java 11 on. No production has it (JLS 15.27.1).
    MissingLambdaParameter,
    /// `a -> b c;`, where javac's parser takes the lambda for the type of a variable. It is no type (JLS
    /// 14.4).
    LambdaAsAType,
    /// `this: a();`. A label is an identifier, and `this` is a keyword (JLS 3.9 and 14.7).
    ThisAsALabel,
    /// `a: b < c = d;`, which the javac of Java 8 takes after a label alone. No variable is before the `=` (JLS
    /// 15.26).
    ComparisonAfterALabel,
    /// `default {}` in a class. An initializer has no modifier but `static` (JLS 8.6 and 8.7).
    DefaultInitializer,
    /// `null` in a label (JLS 14.11.1). javac's parser takes it at every version, and it is refused
    /// after parsing before Java 21.
    CaseNull,
    /// javac's parser takes `var` for a parameter of a lambda with dots or brackets that have an
    /// annotation, as in `(var a @B []) -> c`, and refuses them without one. No such parameter has
    /// either (JLS 15.27.1).
    InferredWithAnnotatedBrackets,
    /// javac's parser refuses brackets after the name of a lambda's first parameter when type arguments
    /// come right before the name, as in `(A<B> c[]) -> d`. JLS 15.27.1 has them, and javac takes the
    /// same after a modifier, and for a later parameter.
    BracketsAfterALambdaParameter,
    /// javac's parser takes brackets after the first parameter of a lambda without types, as in
    /// `(a[], b) -> c`, when another parameter comes after it. Its tree has an array without the type
    /// of its elements. No production has them (JLS 15.27.1).
    BracketsWithoutAName,
    /// The javac of Java 21 to 27 refuses a file whose first declaration is a record with a `;` before it, as
    /// in `; record A() {}`. JLS 7.3 and 7.6 have it, and javac takes a class there, and a record later.
    RecordAfterASemicolon,
    /// The javac of Java 25 to 27 refuses the same of a field or a method, when its type is a class and no
    /// type parameters come first, as in `; A b;` (JLS 7.3, 8.3 and 8.4). It takes one with a primitive type
    /// there, and one after a class.
    MemberAfterASemicolon,
    /// javac makes a modifier of `@deprecated` in a `/** */` comment, and refuses it where no modifier
    /// may be: before an annotated `package` at Java 8 to 15, a component of a record at Java 16 to 26,
    /// and a constant of a label from Java 17 on. A comment changes no program (JLS 3.7).
    DeprecatedInAComment,
    /// The javac of Java 21 and 22 refuses a guard after a record pattern that starts with parentheses
    /// when it finds what may be a lambda or type arguments there, as in `case A(B b) when (c > 1) -> d;`,
    /// because it takes the pattern for a call. JLS 14.11.1 has any expression there.
    GuardAfterARecordPattern,
    /// Three runs of backslashes that some versions of javac count in another way to find where a
    /// Unicode escape starts (JLS 3.3). `docs/design/lexer.md` has which, and Ferrocup counts as the
    /// newest edition says. The maintainer decided it.
    CountOfBackslashes,
    /// The javac of JDK 16 to 24 takes a character literal of a character outside the Basic
    /// Multilingual Plane, and keeps half of it (JLS 3.10.4). The maintainer decided it.
    LargeCharacterLiteral,
    /// The javac of JDK 13 and 14 refuses an empty string whose opening quote is a Unicode escape (JLS
    /// 3.3 and 3.10.5). The maintainer decided it.
    EmptyStringWithEscapedQuote,
    /// The javac of JDK 8 refuses some decimal numbers for their exponent alone, whatever is before it
    /// (JLS 3.10.2). The maintainer decided it.
    ExponentAlone,
}

/// An input that shows a difference, the versions whose answers show it, and how often each does.
type Shown = (&'static str, RangeInclusive<u8>, usize);

impl Difference {
    pub(crate) const ALL: &[Self] = &[
        Self::EmptyDocumentationComment,
        Self::DocumentationBeforeASemicolon,
        Self::DocumentationAfterModifiers,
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
        Self::InferredAnonymousClass,
        Self::StatementBeforeConstructorCall,
        Self::TypeArgumentsWithoutCall,
        Self::OperatorAfterTypeTest,
        Self::CloserWithAnEquals,
        Self::AnnotatedIndex,
        Self::AnnotatedExpression,
        Self::LambdaInLabel,
        Self::ReceiverOfALambda,
        Self::CallInALabel,
        Self::ComparisonInALabel,
        Self::ConstantLikeAPattern,
        Self::TypeOfAPatternInALabel,
        Self::CaseNull,
        Self::MissingLambdaParameter,
        Self::LambdaAsAType,
        Self::ThisAsALabel,
        Self::ComparisonAfterALabel,
        Self::DefaultInitializer,
        Self::FieldsOutsideAClass,
        Self::PrimitiveTypeTest,
        Self::PrimitivePatternInSwitch,
        Self::InferredWithAnnotatedBrackets,
        Self::BracketsAfterALambdaParameter,
        Self::BracketsWithoutAName,
        Self::RecordAfterASemicolon,
        Self::MemberAfterASemicolon,
        Self::DeprecatedInAComment,
        Self::GuardAfterARecordPattern,
        Self::CountOfBackslashes,
        Self::LargeCharacterLiteral,
        Self::EmptyStringWithEscapedQuote,
        Self::ExponentAlone,
    ];

    /// What a report calls it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::EmptyDocumentationComment => "empty-documentation-comment",
            Self::DocumentationBeforeASemicolon => "documentation-before-a-semicolon",
            Self::DocumentationAfterModifiers => "documentation-after-the-modifiers",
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
            Self::InferredAnonymousClass => "inferred-anonymous-class",
            Self::StatementBeforeConstructorCall => "statement-before-a-constructor-call",
            Self::TypeArgumentsWithoutCall => "type-arguments-without-a-call",
            Self::OperatorAfterTypeTest => "operator-after-a-type-test",
            Self::CloserWithAnEquals => "closer-with-an-equals",
            Self::AnnotatedIndex => "annotated-index",
            Self::AnnotatedExpression => "annotated-expression",
            Self::LambdaInLabel => "lambda-in-a-label",
            Self::ReceiverOfALambda => "receiver-of-a-lambda",
            Self::CallInALabel => "call-in-a-label",
            Self::ComparisonInALabel => "comparison-in-a-label",
            Self::ConstantLikeAPattern => "constant-like-a-pattern",
            Self::TypeOfAPatternInALabel => "type-of-a-pattern-in-a-label",
            Self::CaseNull => "case-null",
            Self::MissingLambdaParameter => "missing-lambda-parameter",
            Self::LambdaAsAType => "lambda-as-a-type",
            Self::ThisAsALabel => "this-as-a-label",
            Self::ComparisonAfterALabel => "comparison-after-a-label",
            Self::DefaultInitializer => "default-initializer",
            Self::FieldsOutsideAClass => "fields-outside-a-class",
            Self::PrimitiveTypeTest => "primitive-type-test",
            Self::PrimitivePatternInSwitch => "primitive-pattern-in-a-switch",
            Self::InferredWithAnnotatedBrackets => "inferred-with-annotated-brackets",
            Self::BracketsAfterALambdaParameter => "brackets-after-a-lambda-parameter",
            Self::BracketsWithoutAName => "brackets-without-a-name",
            Self::RecordAfterASemicolon => "record-after-a-semicolon",
            Self::MemberAfterASemicolon => "member-after-a-semicolon",
            Self::DeprecatedInAComment => "deprecated-in-a-comment",
            Self::GuardAfterARecordPattern => "guard-after-a-record-pattern",
            Self::CountOfBackslashes => "count-of-backslashes",
            Self::LargeCharacterLiteral => "large-character-literal",
            Self::EmptyStringWithEscapedQuote => "empty-string-with-an-escaped-quote",
            Self::ExponentAlone => "exponent-alone",
        }
    }

    /// Every hand-written input that has it. It applies to no other.
    pub(crate) fn shown_by(self) -> &'static [Shown] {
        match self {
            Self::EmptyDocumentationComment
            | Self::DocumentationBeforeASemicolon
            | Self::DocumentationAfterModifiers => self.shown_by_documentation(),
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
            Self::PrivateInterfaceMethod => &[("private-method-of-an-interface", 8..=8, 1)],
            Self::StaticMemberOfInnerClass => &[("static-member-of-an-inner-class", 8..=15, 1)],
            Self::LocalEnum => &[("local-enum-with-a-modifier", 8..=15, 1)],
            Self::LocalInterface => &[("local-interface", 8..=15, 1)],
            Self::InferredAnonymousClass => {
                &[("anonymous-class-with-inferred-arguments", 8..=8, 1)]
            }
            Self::StatementBeforeConstructorCall => {
                &[("statement-before-a-constructor-call", 8..=24, 1)]
            }
            Self::TypeArgumentsWithoutCall => &[
                ("type-arguments-before-a-field", 8..=9, 1),
                ("type-arguments-before-a-name-and-others", 8..=27, 1),
            ],
            Self::CloserWithAnEquals => &[("closer-with-an-equals", 8..=27, 1)],
            Self::AnnotatedIndex => &[("annotated-index", 8..=27, 1)],
            Self::AnnotatedExpression => &[
                (
                    "annotations-before-a-primitive-type-with-a-reference",
                    8..=25,
                    1,
                ),
                ("annotations-before-two-references", 8..=25, 1),
                ("annotations-before-a-call-with-a-reference", 8..=25, 1),
                (
                    "annotations-before-a-class-literal-with-a-reference",
                    8..=27,
                    1,
                ),
            ],
            Self::ReceiverOfALambda => &[
                ("receiver-of-a-lambda", 8..=8, 1),
                ("receiver-of-a-lambda-with-a-modifier", 8..=10, 1),
            ],
            Self::InferredWithAnnotatedBrackets => &[
                ("lambda-with-var-and-annotated-brackets", 11..=27, 1),
                ("lambda-with-var-and-annotated-dots", 11..=27, 1),
            ],
            Self::BracketsAfterALambdaParameter => &[
                ("lambda-with-type-arguments-and-later-brackets", 8..=27, 1),
                ("lambda-with-late-brackets-in-an-argument", 8..=27, 1),
                ("annotated-lambda-parameter-with-late-brackets", 8..=27, 1),
                ("lambda-with-late-brackets-after-a-colon", 8..=27, 1),
            ],
            Self::CountOfBackslashes => &[
                ("backslashes-after-a-surrogate", 16..=27, 1),
                ("backslashes-after-an-escaped-one", 16..=16, 1),
                ("backslashes-after-a-star", 8..=15, 1),
            ],
            Self::LargeCharacterLiteral => &[("large-character-literal", 16..=24, 1)],
            Self::EmptyStringWithEscapedQuote => {
                &[("empty-string-with-an-escaped-quote", 13..=14, 1)]
            }
            Self::FieldsOutsideAClass => &[
                ("array-field-outside-a-class", 25..=27, 1),
                ("two-fields-outside-a-class", 25..=25, 1),
            ],
            Self::LambdaInLabel
            | Self::CallInALabel
            | Self::ComparisonInALabel
            | Self::ConstantLikeAPattern
            | Self::TypeOfAPatternInALabel
            | Self::CaseNull
            | Self::MemberOfNoClass
            | Self::ArgumentsOfAnArray
            | Self::ReceiverWithoutThis
            | Self::OperatorAfterTypeTest
            | Self::MissingLambdaParameter
            | Self::LambdaAsAType
            | Self::ThisAsALabel
            | Self::ComparisonAfterALabel
            | Self::DefaultInitializer
            | Self::PrimitiveTypeTest
            | Self::PrimitivePatternInSwitch
            | Self::BracketsWithoutAName
            | Self::RecordAfterASemicolon
            | Self::MemberAfterASemicolon
            | Self::DeprecatedInAComment
            | Self::GuardAfterARecordPattern => self.shown_by_its_reading(),
            Self::ExponentAlone => &[("large-exponent-of-a-small-number", 8..=8, 1)],
        }
    }

    /// The same for what is about documentation comments.
    fn shown_by_documentation(self) -> &'static [Shown] {
        match self {
            Self::EmptyDocumentationComment => &[
                // Its package has one of the two.
                ("empty-documentation-comment", 8..=27, 3),
                ("empty-documentation-before-a-class", 8..=27, 2),
                // From Java 23 the `///` line after it documents the class.
                ("documentation-lines-apart", 8..=22, 2),
                ("documentation-lines-apart", 23..=27, 1),
                ("separators-and-operators", 8..=27, 1),
            ],
            Self::DocumentationBeforeASemicolon => &[
                ("documentation-before-a-semicolon", 21..=27, 1),
                ("documentation-after-a-semicolon", 21..=27, 1),
                ("documentation-around-a-semicolon", 25..=27, 1),
                (
                    "documentation-between-a-semicolon-and-modifiers",
                    25..=27,
                    1,
                ),
                ("documentation-after-a-semicolon-and-modifiers", 25..=27, 1),
            ],
            Self::DocumentationAfterModifiers => &[
                ("documentation-after-the-modifiers", 25..=27, 2),
                ("documentation-after-a-semicolon-and-modifiers", 25..=27, 1),
            ],
            _ => &[],
        }
    }

    /// The same for what javac reads as something else, most of it after an `instanceof` or in a label.
    fn shown_by_its_reading(self) -> &'static [Shown] {
        match self {
            Self::LambdaInLabel => &[
                (
                    "lambda-without-parameters-in-the-parentheses-of-a-label",
                    8..=27,
                    1,
                ),
                ("lambda-in-the-index-of-a-label", 8..=11, 1),
                ("lambda-alone-in-a-label", 8..=11, 1),
                ("lambda-in-the-middle-of-a-label", 8..=11, 1),
                ("lambda-with-types-in-a-label", 8..=16, 1),
                ("lambda-in-the-parentheses-of-a-label", 8..=11, 1),
                ("lambda-without-parameters-in-a-label", 8..=19, 1),
            ],
            Self::CallInALabel => &[
                ("record-pattern-without-components", 8..=18, 1),
                ("record-pattern-without-components-inside", 8..=18, 1),
            ],
            Self::ComparisonInALabel => &[
                ("pattern-with-type-arguments", 8..=16, 1),
                ("comparison-with-a-call-in-a-label", 8..=16, 1),
            ],
            Self::ConstantLikeAPattern => &[
                ("call-in-the-parentheses-of-a-label", 19..=27, 1),
                ("call-with-type-arguments-in-a-label", 17..=27, 1),
                ("operation-on-a-call-in-a-label", 19..=27, 1),
                ("comparisons-around-a-question-mark", 17..=27, 1),
                ("rule-with-comparisons-in-parentheses", 17..=27, 1),
                ("comparisons-and-parentheses", 19..=27, 1),
                ("comparison-before-parentheses", 19..=27, 1),
            ],
            Self::TypeOfAPatternInALabel => &[
                ("pattern-of-an-array-with-type-arguments", 21..=26, 1),
                ("annotated-array-in-a-record-pattern", 21..=26, 1),
                ("pattern-of-an-inner-class-with-type-arguments", 21..=23, 1),
            ],
            Self::CaseNull => &[("null-in-a-label", 8..=20, 1)],
            Self::PrimitiveTypeTest => &[
                ("primitive-type-test", 8..=27, 1),
                ("primitive-type-test-with-a-name", 16..=27, 1),
            ],
            Self::PrimitivePatternInSwitch => &[("primitive-pattern-in-a-label", 21..=27, 1)],
            Self::OperatorAfterTypeTest => &[
                ("operator-after-a-type-test", 8..=13, 1),
                ("assignment-to-a-type-test", 8..=14, 1),
            ],
            Self::MissingLambdaParameter => &[("lambda-with-parameters-missing", 11..=27, 2)],
            Self::LambdaAsAType => &[
                ("lambda-before-a-name", 8..=27, 1),
                ("lambda-with-a-block-before-a-name", 8..=27, 1),
                ("lambda-before-a-name-in-a-resource", 9..=27, 1),
            ],
            Self::ThisAsALabel => &[("this-as-a-label", 8..=27, 1)],
            Self::ComparisonAfterALabel => {
                &[("assignment-to-a-comparison-after-a-label", 8..=8, 1)]
            }
            Self::DefaultInitializer => &[("default-initializer", 8..=27, 1)],
            Self::MemberOfNoClass => &[
                ("member-of-no-class", 8..=27, 2),
                ("fields-outside-a-class-with-no-class", 25..=27, 2),
                ("patterns-with-no-class", 21..=27, 3),
                ("type-tests-with-no-class", 16..=27, 2),
                ("record-pattern-with-no-class", 21..=27, 1),
            ],
            Self::ArgumentsOfAnArray => &[("arguments-of-an-array", 8..=27, 1)],
            Self::ReceiverWithoutThis => &[
                ("receiver-without-this", 8..=10, 1),
                ("later-parameter-with-a-dot", 11..=27, 1),
                ("receiver-with-this-twice", 8..=27, 1),
                ("component-with-a-dot", 16..=27, 1),
                ("catch-parameter-with-a-dot", 11..=27, 1),
                ("lambda-with-a-selected-name", 8..=8, 1),
                ("lambda-with-a-selected-name", 11..=27, 1),
                ("lambda-with-a-selected-name-alone", 11..=20, 1),
            ],
            Self::BracketsWithoutAName => &[
                // Each parameter has an error of Ferrocup's.
                ("brackets-without-a-name", 8..=27, 7),
                // The word cannot name a type from some version on, which is one more.
                ("brackets-without-a-name-after-var", 8..=9, 2),
                ("brackets-without-a-name-after-var", 10..=27, 3),
                ("brackets-without-a-name-after-record", 8..=14, 2),
                ("brackets-without-a-name-after-record", 17..=27, 3),
            ],
            Self::RecordAfterASemicolon => &[
                ("record-after-a-semicolon", 21..=27, 1),
                ("record-after-an-import-and-semicolons", 21..=27, 1),
                ("record-after-a-package-and-a-semicolon", 21..=27, 1),
            ],
            _ => self.shown_by_its_place(),
        }
    }

    /// The same for what javac refuses because of what is before it.
    fn shown_by_its_place(self) -> &'static [Shown] {
        match self {
            Self::MemberAfterASemicolon => &[
                ("field-after-a-semicolon", 25..=27, 1),
                ("method-after-a-semicolon", 25..=27, 1),
            ],
            Self::DeprecatedInAComment => &[
                ("deprecated-in-a-comment-before-a-package", 8..=15, 1),
                ("deprecated-in-a-comment-before-a-component", 16..=26, 1),
                ("deprecated-in-a-comment-before-a-constant", 17..=27, 1),
                ("deprecated-in-a-comment-before-a-name", 17..=27, 1),
            ],
            Self::GuardAfterARecordPattern => &[
                ("guard-that-starts-with-a-cast", 21..=22, 1),
                (
                    "guard-that-starts-with-a-cast-after-a-primitive-type",
                    21..=22,
                    1,
                ),
                (
                    "guard-that-starts-with-a-cast-after-an-annotation",
                    21..=22,
                    1,
                ),
                (
                    "guard-that-starts-with-a-cast-before-a-comparison",
                    21..=22,
                    1,
                ),
                ("guard-that-starts-with-a-cast-of-a-field", 21..=22, 1),
                (
                    "guard-that-starts-with-a-cast-to-a-type-with-arguments",
                    21..=22,
                    1,
                ),
                ("guard-with-a-comparison-in-parentheses", 21..=22, 1),
                ("guard-with-a-lambda-after-a-record-pattern", 21..=22, 1),
            ],
            _ => &[],
        }
    }
}
