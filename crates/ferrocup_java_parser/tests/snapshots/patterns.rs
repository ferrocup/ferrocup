//! Patterns after an `instanceof` and in the labels of a `switch` (JLS 14.11.1, 14.30 and 15.20.2).

use std::fmt::Write as _;

use expect_test::{Expect, expect};
use ferrocup_java_parser::{Construct, SyntaxErrorKind};
use ferrocup_java_syntax::{SyntaxElement, SyntaxKind};
use ferrocup_java_version::JavaVersion;

use super::expressions::have_shapes;
use super::{errors, parsed, shape};

/// Compares the shapes of labels of a `switch`, and their errors, at the newest version.
fn labels_have_shapes(labels: &[&str], expected: &Expect) {
    let mut all = String::new();
    for label in labels {
        let text = format!("class A {{ {{ switch (a) {{ {label}: }} }} }}");
        writeln!(all, "{label}").unwrap();
        let tree = parsed(&text, JavaVersion::NEWEST).tree;
        let node = tree
            .root()
            .descendants()
            .find(|node| node.kind() == SyntaxKind::SwitchLabel)
            .unwrap();
        writeln!(all, "  {}", shape(SyntaxElement::Node(node))).unwrap();
        for error in errors(&text, JavaVersion::NEWEST).lines() {
            writeln!(all, "  {error}").unwrap();
        }
    }
    expected.assert_eq(&all);
}

#[test]
fn a_type_test_with_a_pattern() {
    have_shapes(
        &[
            "b instanceof C",
            "b instanceof @D C",
            "b instanceof C c",
            "b instanceof final @D C c",
            "b instanceof C<D>[] c",
            "b instanceof C _ && d",
            "b instanceof C(D d, _)",
            "b instanceof C<D>.E(var f, G(_))",
            "b instanceof C()",
        ],
        &expect![[r#"
            b instanceof C
              InstanceofExpr(NameExpr(b) instanceof ClassType(ClassTypePart(C)))
            b instanceof @D C
              InstanceofExpr(NameExpr(b) instanceof ClassType(ClassTypePart(Annotation(@ Name(D)) C)))
            b instanceof C c
              InstanceofExpr(NameExpr(b) instanceof TypePattern(ClassType(ClassTypePart(C)) c))
            b instanceof final @D C c
              InstanceofExpr(NameExpr(b) instanceof TypePattern(Modifiers(final Annotation(@ Name(D))) ClassType(ClassTypePart(C)) c))
            b instanceof C<D>[] c
              InstanceofExpr(NameExpr(b) instanceof TypePattern(ArrayType(ClassType(ClassTypePart(C TypeArguments(< ClassType(ClassTypePart(D)) >))) Dimension([ ])) c))
            b instanceof C _ && d
              BinaryExpr(InstanceofExpr(NameExpr(b) instanceof TypePattern(ClassType(ClassTypePart(C)) Underscore:_)) && NameExpr(d))
            b instanceof C(D d, _)
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(ClassType(ClassTypePart(C)) ComponentPatterns(( TypePattern(ClassType(ClassTypePart(D)) d) , UnnamedPattern(Underscore:_) ))))
            b instanceof C<D>.E(var f, G(_))
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(ClassType(ClassTypePart(C TypeArguments(< ClassType(ClassTypePart(D)) >)) . ClassTypePart(E)) ComponentPatterns(( TypePattern(VarType(VarKw:var) f) , RecordPattern(ClassType(ClassTypePart(G)) ComponentPatterns(( UnnamedPattern(Underscore:_) ))) ))))
            b instanceof C()
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(ClassType(ClassTypePart(C)) ComponentPatterns(( ))))
        "#]],
    );
}

#[test]
fn a_pattern_that_is_wrong() {
    have_shapes(
        &[
            "b instanceof static C c",
            "b instanceof final C",
            "b instanceof C c[]",
            "b instanceof C _[]",
            "b instanceof var c",
            "b instanceof var",
            "b instanceof final C(D d)",
            "b instanceof @E C(D d)",
            "b instanceof C.@E D(F f)",
            "b instanceof C(D d) e",
            "b instanceof C(1)",
            "b instanceof C(D)",
            "b instanceof C(D d,)",
            "b instanceof C(D... d)",
            "b instanceof (C c)",
            "b instanceof _",
            "b instanceof final _",
            "b instanceof C<@E D>(F f)",
            "b instanceof C(_ d)",
            "b instanceof",
        ],
        &expect![[r#"
            b instanceof static C c
              InstanceofExpr(NameExpr(b) instanceof TypePattern(Modifiers(static) ClassType(ClassTypePart(C)) c))
              31..37: a pattern has no modifier but `final`
            b instanceof final C
              InstanceofExpr(NameExpr(b) instanceof TypePattern(Modifiers(final) ClassType(ClassTypePart(C))))
              38..38: expected a name
            b instanceof C c[]
              InstanceofExpr(NameExpr(b) instanceof TypePattern(ClassType(ClassTypePart(C)) c))
              34..34: expected `;`
            b instanceof C _[]
              InstanceofExpr(NameExpr(b) instanceof TypePattern(ClassType(ClassTypePart(C)) Underscore:_))
              34..34: expected `;`
            b instanceof var c
              InstanceofExpr(NameExpr(b) instanceof TypePattern(ClassType(ClassTypePart(var)) c))
              31..34: `var` cannot be the name of a type
            b instanceof var
              InstanceofExpr(NameExpr(b) instanceof ClassType(ClassTypePart(var)))
              31..34: `var` cannot be the name of a type
            b instanceof final C(D d)
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(Error(Modifiers(final)) ClassType(ClassTypePart(C)) ComponentPatterns(( TypePattern(ClassType(ClassTypePart(D)) d) ))))
              31..36: a record pattern has no modifiers and no annotations
            b instanceof @E C(D d)
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(Error(Modifiers(Annotation(@ Name(E)))) ClassType(ClassTypePart(C)) ComponentPatterns(( TypePattern(ClassType(ClassTypePart(D)) d) ))))
              31..32: a record pattern has no modifiers and no annotations
            b instanceof C.@E D(F f)
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(ClassType(ClassTypePart(C) . ClassTypePart(Annotation(@ Name(E)) D)) ComponentPatterns(( TypePattern(ClassType(ClassTypePart(F)) f) ))))
              31..32: a record pattern has no modifiers and no annotations
            b instanceof C(D d) e
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(ClassType(ClassTypePart(C)) ComponentPatterns(( TypePattern(ClassType(ClassTypePart(D)) d) ))))
              37..37: expected `;`
            b instanceof C(1)
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(ClassType(ClassTypePart(C)) ComponentPatterns(( Error(1) ))))
              33..34: expected a pattern, found a number
            b instanceof C(D)
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(ClassType(ClassTypePart(C)) ComponentPatterns(( TypePattern(ClassType(ClassTypePart(D))) ))))
              34..34: expected a name
            b instanceof C(D d,)
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(ClassType(ClassTypePart(C)) ComponentPatterns(( TypePattern(ClassType(ClassTypePart(D)) d) , ))))
              37..37: expected a pattern
            b instanceof C(D... d)
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(ClassType(ClassTypePart(C)) ComponentPatterns(( TypePattern(ClassType(ClassTypePart(D))) Error(... d) ))))
              34..34: expected a name
            b instanceof (C c)
              InstanceofExpr(NameExpr(b) instanceof)
              30..30: expected a type
            b instanceof _
              InstanceofExpr(NameExpr(b) instanceof ClassType(ClassTypePart(Underscore:_)))
              31..32: `_` is a keyword, and cannot be a name
            b instanceof final _
              InstanceofExpr(NameExpr(b) instanceof TypePattern(Modifiers(final) ClassType(ClassTypePart(Underscore:_))))
              37..38: `_` is a keyword, and cannot be a name
              38..38: expected a name
            b instanceof C<@E D>(F f)
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(ClassType(ClassTypePart(C TypeArguments(< ClassType(ClassTypePart(Annotation(@ Name(E)) D)) >))) ComponentPatterns(( TypePattern(ClassType(ClassTypePart(F)) f) ))))
              31..32: a record pattern has no modifiers and no annotations
            b instanceof C(_ d)
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(ClassType(ClassTypePart(C)) ComponentPatterns(( UnnamedPattern(Underscore:_) TypePattern(ClassType(ClassTypePart(d))) ))))
              34..34: expected `,`
              36..36: expected a name
            b instanceof
              InstanceofExpr(NameExpr(b) instanceof)
              30..30: expected a type
        "#]],
    );
}

/// `void` is no type (JLS 4.1), and neither brackets nor a name after it make it one. javac's parser
/// refuses each of these, at 8, 17 and 27.
#[test]
fn a_type_ends_after_void() {
    have_shapes(
        &[
            "b instanceof void[](C c)",
            "b instanceof void[]()",
            "b instanceof void @D [](C c)",
            "b instanceof @D void[](C c)",
            "b instanceof final void[](C c)",
            "b instanceof void.C(D d)",
            "b instanceof void.C d",
            "b instanceof void[] c",
            "b instanceof C(void[](D d))",
            "b instanceof C(void.D(E e))",
        ],
        &expect![[r#"
            b instanceof void[](C c)
              InstanceofExpr(NameExpr(b) instanceof VoidType(void))
              35..35: expected `;`
            b instanceof void[]()
              InstanceofExpr(NameExpr(b) instanceof VoidType(void))
              35..35: expected `;`
            b instanceof void @D [](C c)
              InstanceofExpr(NameExpr(b) instanceof VoidType(void))
              35..35: expected `;`
              38..38: expected a declaration
            b instanceof @D void[](C c)
              InstanceofExpr(NameExpr(b) instanceof VoidType(Annotation(@ Name(D)) void))
              38..38: expected `;`
            b instanceof final void[](C c)
              InstanceofExpr(NameExpr(b) instanceof TypePattern(Modifiers(final) VoidType(void)))
              41..41: expected a name
            b instanceof void.C(D d)
              InstanceofExpr(NameExpr(b) instanceof VoidType(void))
              35..35: expected `;`
            b instanceof void.C d
              InstanceofExpr(NameExpr(b) instanceof VoidType(void))
              35..35: expected `;`
            b instanceof void[] c
              InstanceofExpr(NameExpr(b) instanceof VoidType(void))
              35..35: expected `;`
            b instanceof C(void[](D d))
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(ClassType(ClassTypePart(C)) ComponentPatterns(( TypePattern(VoidType(void)) Error([ ] ( D d )) ))))
              37..37: expected a name
            b instanceof C(void.D(E e))
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(ClassType(ClassTypePart(C)) ComponentPatterns(( TypePattern(VoidType(void)) Error(. D ( E e )) ))))
              37..37: expected a name
        "#]],
    );
    labels_have_shapes(
        &[
            "case void[](B b)",
            "case void.B(C c)",
            "case void[] b",
            "case B(void[](C c))",
        ],
        &expect![[r#"
            case void[](B b)
              SwitchLabel(case)
              29..29: expected an expression
            case void.B(C c)
              SwitchLabel(case)
              29..29: expected an expression
            case void[] b
              SwitchLabel(case)
              29..29: expected an expression
            case B(void[](C c))
              SwitchLabel(case CallExpr(B Arguments(( Error(void [ ] ( C c )) ))))
              32..36: expected an expression, found `void`
        "#]],
    );
}

#[test]
fn sealed_is_a_modifier_before_a_pattern() {
    have_shapes(
        &[
            "b instanceof final sealed @C [](D d)",
            "b instanceof default sealed @C [](D d)",
            "b instanceof @C sealed @D [](E e)",
            "b instanceof C(final sealed @D [](E e))",
            "b instanceof final sealed @C D(E e)",
            "b instanceof final non-sealed @C D(E e)",
            "b instanceof final sealed @C D d",
            "b instanceof sealed @C D d",
            "b instanceof sealed @C []",
            "b instanceof final sealed c",
        ],
        &expect![[r#"
            b instanceof final sealed @C [](D d)
              InstanceofExpr(NameExpr(b) instanceof TypePattern(Modifiers(final SealedKw:sealed Annotation(@ Name(C)))))
              31..36: a pattern has no modifier but `final`
            b instanceof default sealed @C [](D d)
              InstanceofExpr(NameExpr(b) instanceof TypePattern(Modifiers(default SealedKw:sealed Annotation(@ Name(C)))))
              31..38: a pattern has no modifier but `final`
            b instanceof @C sealed @D [](E e)
              InstanceofExpr(NameExpr(b) instanceof TypePattern(Modifiers(Annotation(@ Name(C)) SealedKw:sealed Annotation(@ Name(D)))))
              31..32: a pattern has no modifier but `final`
            b instanceof C(final sealed @D [](E e))
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(ClassType(ClassTypePart(C)) ComponentPatterns(( TypePattern(Modifiers(final SealedKw:sealed Annotation(@ Name(D)))) Error([ ] ( E e )) ))))
              33..38: a pattern has no modifier but `final`
            b instanceof final sealed @C D(E e)
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(Error(Modifiers(final SealedKw:sealed Annotation(@ Name(C)))) ClassType(ClassTypePart(D)) ComponentPatterns(( TypePattern(ClassType(ClassTypePart(E)) e) ))))
              31..36: a record pattern has no modifiers and no annotations
            b instanceof final non-sealed @C D(E e)
              InstanceofExpr(NameExpr(b) instanceof RecordPattern(Error(Modifiers(final NonSealedKw:non NonSealedKw:- NonSealedKw:sealed Annotation(@ Name(C)))) ClassType(ClassTypePart(D)) ComponentPatterns(( TypePattern(ClassType(ClassTypePart(E)) e) ))))
              31..36: a record pattern has no modifiers and no annotations
            b instanceof final sealed @C D d
              InstanceofExpr(NameExpr(b) instanceof TypePattern(Modifiers(final SealedKw:sealed Annotation(@ Name(C))) ClassType(ClassTypePart(D)) d))
              31..36: a pattern has no modifier but `final`
            b instanceof sealed @C D d
              InstanceofExpr(NameExpr(b) instanceof TypePattern(Modifiers(SealedKw:sealed Annotation(@ Name(C))) ClassType(ClassTypePart(D)) d))
              31..37: a pattern has no modifier but `final`
            b instanceof sealed @C []
              InstanceofExpr(NameExpr(b) instanceof TypePattern(Modifiers(SealedKw:sealed Annotation(@ Name(C)))))
              31..37: a pattern has no modifier but `final`
            b instanceof final sealed c
              InstanceofExpr(NameExpr(b) instanceof TypePattern(Modifiers(final) ClassType(ClassTypePart(sealed)) c))
              37..43: `sealed` cannot be the name of a type
        "#]],
    );
    labels_have_shapes(
        &[
            "case final sealed @B [](C c)",
            "case sealed @B C c",
            "case sealed @B []::new",
            "case C(sealed @B [] d)",
            "case c(sealed @B []::new)",
        ],
        &expect![[r#"
            case final sealed @B [](C c)
              SwitchLabel(case TypePattern(Modifiers(final SealedKw:sealed Annotation(@ Name(B)))))
              30..35: a pattern has no modifier but `final`
            case sealed @B C c
              SwitchLabel(case TypePattern(Modifiers(SealedKw:sealed Annotation(@ Name(B))) ClassType(ClassTypePart(C)) c))
              30..36: a pattern has no modifier but `final`
            case sealed @B []::new
              SwitchLabel(case TypePattern(Modifiers(SealedKw:sealed Annotation(@ Name(B)))))
              30..36: a pattern has no modifier but `final`
            case C(sealed @B [] d)
              SwitchLabel(case RecordPattern(ClassType(ClassTypePart(C)) ComponentPatterns(( TypePattern(Modifiers(SealedKw:sealed Annotation(@ Name(B)))) Error([ ] d) ))))
              32..38: a pattern has no modifier but `final`
            case c(sealed @B []::new)
              SwitchLabel(case CallExpr(c Arguments(( ChainExpr(ArrayType(ClassType(ClassTypePart(sealed)) Dimension(Annotation(@ Name(B)) [ ])) MethodRefStep(:: new)) ))))
        "#]],
    );
}

/// With an annotation and brackets after it, `sealed` is a type where the javac of the version reads one, and
/// `non-` before it is a name and an operator.
#[test]
fn sealed_is_a_type_before_annotated_brackets_up_to_a_version() {
    for (text, versions) in [
        (
            "class A { boolean a = b instanceof sealed @C []; }",
            JavaVersion::OLDEST..=JavaVersion::JAVA_15,
        ),
        (
            // Before Java 14 an operator cannot come after the type.
            "class A { boolean a = b instanceof non-sealed @C []::new; }",
            JavaVersion::JAVA_14..=JavaVersion::JAVA_15,
        ),
        (
            "class A { { switch (a) { case sealed @B []::new: } } }",
            JavaVersion::OLDEST..=JavaVersion::JAVA_16,
        ),
        (
            "class A { { switch (a) { case non-sealed @B []::new: } } }",
            JavaVersion::OLDEST..=JavaVersion::JAVA_16,
        ),
        (
            "class A { { switch (a) { case b(sealed @C []::new): } } }",
            JavaVersion::OLDEST..=JavaVersion::NEWEST,
        ),
        (
            "class A { { switch (a) { case b(non-sealed @C []::new): } } }",
            JavaVersion::OLDEST..=JavaVersion::NEWEST,
        ),
    ] {
        for version in JavaVersion::all() {
            let is_accepted = parsed(text, version).errors.is_empty();
            assert_eq!(
                is_accepted,
                versions.contains(&version),
                "{text} at {version}"
            );
        }
    }
}

#[test]
fn a_label_with_patterns() {
    labels_have_shapes(
        &[
            "case B b",
            "case final B b, C c when d",
            "case B(C c, _) when c",
            "case B()",
            "case null, default",
            "case 1, null",
            "case _ when b",
            "case b",
            "case b(c)",
            "case b < c",
            "case b < c & d > e",
            "case b < c ? d > e ? 1 : 2 : 3",
            "case b<?> c",
            "case b<@C ?> d",
            "case b<c> d",
            "case b().c",
            "default",
        ],
        &expect![[r#"
            case B b
              SwitchLabel(case TypePattern(ClassType(ClassTypePart(B)) b))
            case final B b, C c when d
              SwitchLabel(case TypePattern(Modifiers(final) ClassType(ClassTypePart(B)) b) , TypePattern(ClassType(ClassTypePart(C)) c) Guard(WhenKw:when NameExpr(d)))
            case B(C c, _) when c
              SwitchLabel(case RecordPattern(ClassType(ClassTypePart(B)) ComponentPatterns(( TypePattern(ClassType(ClassTypePart(C)) c) , UnnamedPattern(Underscore:_) ))) Guard(WhenKw:when NameExpr(c)))
            case B()
              SwitchLabel(case RecordPattern(ClassType(ClassTypePart(B)) ComponentPatterns(( ))))
            case null, default
              SwitchLabel(case LiteralExpr(null) , CaseDefault(default))
            case 1, null
              SwitchLabel(case LiteralExpr(1) , LiteralExpr(null))
            case _ when b
              SwitchLabel(case UnnamedPattern(Underscore:_) Guard(WhenKw:when NameExpr(b)))
            case b
              SwitchLabel(case NameExpr(b))
            case b(c)
              SwitchLabel(case CallExpr(b Arguments(( NameExpr(c) ))))
            case b < c
              SwitchLabel(case BinaryExpr(NameExpr(b) < NameExpr(c)))
            case b < c & d > e
              SwitchLabel(case BinaryExpr(BinaryExpr(NameExpr(b) < NameExpr(c)) & BinaryExpr(NameExpr(d) > NameExpr(e))))
            case b < c ? d > e ? 1 : 2 : 3
              SwitchLabel(case ConditionalExpr(BinaryExpr(NameExpr(b) < NameExpr(c)) ? ConditionalExpr(BinaryExpr(NameExpr(d) > NameExpr(e)) ? LiteralExpr(1) : LiteralExpr(2)) : LiteralExpr(3)))
            case b<?> c
              SwitchLabel(case TypePattern(ClassType(ClassTypePart(b TypeArguments(< Wildcard(?) >))) c))
            case b<@C ?> d
              SwitchLabel(case TypePattern(ClassType(ClassTypePart(b TypeArguments(< Wildcard(Annotation(@ Name(C)) ?) >))) d))
            case b<c> d
              SwitchLabel(case TypePattern(ClassType(ClassTypePart(b TypeArguments(< ClassType(ClassTypePart(c)) >))) d))
            case b().c
              SwitchLabel(case ChainExpr(CallExpr(b Arguments(( ))) FieldStep(. c)))
            default
              SwitchLabel(default)
        "#]],
    );
}

#[test]
fn a_when_is_a_name_or_a_guard() {
    labels_have_shapes(
        &[
            "case when",
            "case B when",
            "case when b",
            "case B when when c",
            "case B b when when",
            "case when.b",
            "case when + 1",
        ],
        &expect![[r#"
            case when
              SwitchLabel(case NameExpr(when))
            case B when
              SwitchLabel(case TypePattern(ClassType(ClassTypePart(B)) when))
            case when b
              SwitchLabel(case TypePattern(ClassType(ClassTypePart(when)) b))
            case B when when c
              SwitchLabel(case TypePattern(ClassType(ClassTypePart(B)) when) Guard(WhenKw:when NameExpr(c)))
            case B b when when
              SwitchLabel(case TypePattern(ClassType(ClassTypePart(B)) b) Guard(WhenKw:when NameExpr(when)))
            case when.b
              SwitchLabel(case ChainExpr(NameExpr(when) FieldStep(. b)))
            case when + 1
              SwitchLabel(case BinaryExpr(NameExpr(when) + LiteralExpr(1)))
        "#]],
    );
}

#[test]
fn a_label_that_is_wrong() {
    labels_have_shapes(
        &[
            "case 1 when b",
            "case null when b",
            "case null, default when b",
            "default when b",
            "case B b when",
            "case B b when c, D d",
            "case default",
            "case 1, default",
            "case null, 1, default",
            "case var b",
            "case final B(C c)",
            "case B(c, D d)",
            "case B(D d, c)",
            "case (B b)",
            "case _",
            "case b, _",
            "case B b,",
            "case B b && c",
        ],
        &expect![[r#"
            case 1 when b
              SwitchLabel(case LiteralExpr(1) Guard(WhenKw:when NameExpr(b)))
              32..36: only a pattern can have a `when` after it
            case null when b
              SwitchLabel(case LiteralExpr(null) Guard(WhenKw:when NameExpr(b)))
              35..39: only a pattern can have a `when` after it
            case null, default when b
              SwitchLabel(case LiteralExpr(null) , CaseDefault(default) Guard(WhenKw:when NameExpr(b)))
              44..48: only a pattern can have a `when` after it
            default when b
              SwitchLabel(default)
              32..32: expected `:`
            case B b when
              SwitchLabel(case TypePattern(ClassType(ClassTypePart(B)) b) Guard(WhenKw:when))
              38..38: expected an expression
            case B b when c, D d
              SwitchLabel(case TypePattern(ClassType(ClassTypePart(B)) b) Guard(WhenKw:when NameExpr(c)))
              40..40: expected `:`
            case default
              SwitchLabel(case CaseDefault(default))
              30..37: a `default` in a `case` can only come right after `null`
            case 1, default
              SwitchLabel(case LiteralExpr(1) , CaseDefault(default))
              33..40: a `default` in a `case` can only come right after `null`
            case null, 1, default
              SwitchLabel(case LiteralExpr(null) , LiteralExpr(1) , CaseDefault(default))
              39..46: a `default` in a `case` can only come right after `null`
            case var b
              SwitchLabel(case TypePattern(ClassType(ClassTypePart(var)) b))
              30..33: `var` cannot be the name of a type
            case final B(C c)
              SwitchLabel(case RecordPattern(Error(Modifiers(final)) ClassType(ClassTypePart(B)) ComponentPatterns(( TypePattern(ClassType(ClassTypePart(C)) c) ))))
              30..35: a record pattern has no modifiers and no annotations
            case B(c, D d)
              SwitchLabel(case CallExpr(B Arguments(( NameExpr(c) , NameExpr(D) NameExpr(d) ))))
              36..36: expected `,`
            case B(D d, c)
              SwitchLabel(case RecordPattern(ClassType(ClassTypePart(B)) ComponentPatterns(( TypePattern(ClassType(ClassTypePart(D)) d) , TypePattern(ClassType(ClassTypePart(c))) ))))
              38..38: expected a name
            case (B b)
              SwitchLabel(case ParenExpr(( NameExpr(B) Error(b) )))
              33..34: expected `)`, found a name
            case _
              SwitchLabel(case NameExpr(Underscore:_))
              30..31: `_` is a keyword, and cannot be a name
            case b, _
              SwitchLabel(case NameExpr(b) , NameExpr(Underscore:_))
              33..34: `_` is a keyword, and cannot be a name
            case B b,
              SwitchLabel(case TypePattern(ClassType(ClassTypePart(B)) b) ,)
              34..34: expected an expression
            case B b && c
              SwitchLabel(case TypePattern(ClassType(ClassTypePart(B)) b))
              33..33: expected `:`
        "#]],
    );
}

#[test]
fn a_pattern_in_a_label_is_read_so_at_every_version() {
    // The javac of older versions reads a call and two comparisons.
    for label in ["b()", "b<c> d", "b(c.d())"] {
        let text = format!("class A {{ {{ switch (a) {{ case {label}: }} }} }}");
        for version in JavaVersion::all() {
            let tree = parsed(&text, version).tree;
            let is_pattern = shape(SyntaxElement::Node(tree.root())).contains("Pattern(");
            assert!(is_pattern, "{label} at {version}");
        }
    }
}

#[test]
fn a_primitive_type_is_a_preview_feature_at_every_version() {
    for (test, kinds) in [
        ("a instanceof int", "PrimitiveTypeTest"),
        ("a instanceof @B int", "PrimitiveTypeTest"),
        ("a instanceof int b", "PrimitiveTypeTest"),
        (
            "a instanceof final int b && c instanceof long d",
            "PrimitiveTypeTest",
        ),
        (
            "switch (a) { case int b -> 1; case long c -> 2; }",
            "PrimitivePatternInSwitch",
        ),
        (
            "switch (a) { case @B int b when c -> 1; }",
            "PrimitivePatternInSwitch",
        ),
        ("a instanceof int[]", ""),
        ("a instanceof int[] b", ""),
        ("a instanceof B(int c)", ""),
        ("switch (a) { case int[] b -> 1; }", ""),
        ("switch (a) { case B(int c) -> 1; }", ""),
    ] {
        let text = format!("class A {{ Object a = {test}; }}");
        for version in JavaVersion::all() {
            let errors = parsed(&text, version).errors.into_iter();
            let errors = errors.filter_map(|error| match error.kind {
                // An array of a primitive type is of a feature that a version has.
                SyntaxErrorKind::NeedsVersion { construct, .. } => (construct
                    != Construct::SwitchExpression
                    && construct != Construct::SwitchRule
                    && !kinds.is_empty())
                .then(|| format!("{construct:?}")),
                SyntaxErrorKind::Preview { construct } => Some(format!("{construct:?}")),
                _ => panic!("{error:?}"),
            });
            assert_eq!(
                errors.collect::<Vec<_>>().join(" "),
                kinds,
                "{test} at {version}"
            );
        }
    }
}

#[test]
fn a_pattern_needs_a_version() {
    for (text, first) in [
        (
            "class A { boolean a = b instanceof C c; }",
            JavaVersion::JAVA_16,
        ),
        (
            "class A { boolean a = b instanceof final C c; }",
            JavaVersion::JAVA_16,
        ),
        (
            "class A { boolean a = b instanceof C(D d); }",
            JavaVersion::JAVA_21,
        ),
        (
            "class A { boolean a = b instanceof C _; }",
            JavaVersion::JAVA_22,
        ),
        (
            "class A { { switch (a) { case B b: } } }",
            JavaVersion::JAVA_21,
        ),
        (
            "class A { { switch (a) { case null: } } }",
            JavaVersion::JAVA_21,
        ),
        (
            "class A { { switch (a) { case B(C _): } } }",
            JavaVersion::JAVA_22,
        ),
        (
            "class A { { switch (a) { case _ when b: } } }",
            JavaVersion::JAVA_22,
        ),
    ] {
        for version in JavaVersion::all() {
            let is_accepted = parsed(text, version).errors.is_empty();
            assert_eq!(is_accepted, version >= first, "{text} at {version}");
        }
    }
}
