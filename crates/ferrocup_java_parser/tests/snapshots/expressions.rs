//! Expressions (JLS 15).

use std::fmt::Write as _;

use expect_test::{Expect, expect};
use ferrocup_java_syntax::{SyntaxElement, SyntaxKind};
use ferrocup_java_version::JavaVersion;

use super::{errors, is_refused_from, parsed, reports, shape};

/// Compares the shapes of expressions, each read as the value of a variable, and their errors, at the
/// newest version.
pub(super) fn have_shapes(expressions: &[&str], expected: &Expect) {
    let mut all = String::new();
    for expression in expressions {
        let text = format!("class A {{ int a = {expression}; }}");
        writeln!(all, "{expression}").unwrap();
        let tree = parsed(&text, JavaVersion::NEWEST).tree;
        let declarator = tree
            .root()
            .descendants()
            .find(|node| node.kind() == SyntaxKind::VariableDeclarator)
            .unwrap();
        let mut is_value = false;
        for child in declarator.children_with_tokens() {
            if is_value && !child.kind().is_skipped() {
                writeln!(all, "  {}", shape(child)).unwrap();
            }
            is_value |= child.kind() == SyntaxKind::Eq;
        }
        for error in errors(&text, JavaVersion::NEWEST).lines() {
            writeln!(all, "  {error}").unwrap();
        }
    }
    expected.assert_eq(&all);
}

#[test]
fn an_operation_holds_all_operands_of_one_precedence() {
    have_shapes(
        &[
            "b + c - d * e / f",
            "b || c && d | e ^ f & g == h",
            "b < c > d <= e",
            "b >> c >>> d << e",
            "b instanceof C == d",
            "b < c instanceof D > e",
            "b instanceof C + d",
            "(b + c) * d",
        ],
        &expect![[r#"
            b + c - d * e / f
              BinaryExpr(NameExpr(b) + NameExpr(c) - BinaryExpr(NameExpr(d) * NameExpr(e) / NameExpr(f)))
            b || c && d | e ^ f & g == h
              BinaryExpr(NameExpr(b) || BinaryExpr(NameExpr(c) && BinaryExpr(NameExpr(d) | BinaryExpr(NameExpr(e) ^ BinaryExpr(NameExpr(f) & BinaryExpr(NameExpr(g) == NameExpr(h)))))))
            b < c > d <= e
              BinaryExpr(NameExpr(b) < NameExpr(c) > NameExpr(d) <= NameExpr(e))
            b >> c >>> d << e
              BinaryExpr(NameExpr(b) > > NameExpr(c) > > > NameExpr(d) << NameExpr(e))
            b instanceof C == d
              BinaryExpr(InstanceofExpr(NameExpr(b) instanceof ClassType(ClassTypePart(C))) == NameExpr(d))
            b < c instanceof D > e
              BinaryExpr(InstanceofExpr(BinaryExpr(NameExpr(b) < NameExpr(c)) instanceof ClassType(ClassTypePart(D))) > NameExpr(e))
            b instanceof C + d
              BinaryExpr(InstanceofExpr(NameExpr(b) instanceof ClassType(ClassTypePart(C))) + NameExpr(d))
            (b + c) * d
              BinaryExpr(ParenExpr(( BinaryExpr(NameExpr(b) + NameExpr(c)) )) * NameExpr(d))
        "#]],
    );
}

#[test]
fn an_assignment_and_a_condition_are_read_from_the_right() {
    have_shapes(
        &[
            "b = c += d >>= e >>>= f",
            "b ? c : d ? e : f",
            "b ? c = d : e",
            "b ? c : d = e",
            "1 = b",
        ],
        &expect![[r#"
            b = c += d >>= e >>>= f
              AssignExpr(NameExpr(b) = AssignExpr(NameExpr(c) += AssignExpr(NameExpr(d) > >= AssignExpr(NameExpr(e) > > >= NameExpr(f)))))
            b ? c : d ? e : f
              ConditionalExpr(NameExpr(b) ? NameExpr(c) : ConditionalExpr(NameExpr(d) ? NameExpr(e) : NameExpr(f)))
            b ? c = d : e
              ConditionalExpr(NameExpr(b) ? AssignExpr(NameExpr(c) = NameExpr(d)) : NameExpr(e))
            b ? c : d = e
              AssignExpr(ConditionalExpr(NameExpr(b) ? NameExpr(c) : NameExpr(d)) = NameExpr(e))
            1 = b
              AssignExpr(LiteralExpr(1) = NameExpr(b))
        "#]],
    );
}

#[test]
fn operators_before_an_operand() {
    have_shapes(
        &["-b", "- -b", "++b", "!~b", "-1", "b - -1", "b-- - --c"],
        &expect![[r#"
            -b
              PrefixExpr(- NameExpr(b))
            - -b
              PrefixExpr(- PrefixExpr(- NameExpr(b)))
            ++b
              PrefixExpr(++ NameExpr(b))
            !~b
              PrefixExpr(! PrefixExpr(~ NameExpr(b)))
            -1
              PrefixExpr(- LiteralExpr(1))
            b - -1
              BinaryExpr(NameExpr(b) - PrefixExpr(- LiteralExpr(1)))
            b-- - --c
              BinaryExpr(ChainExpr(NameExpr(b) PostfixStep(--)) - PrefixExpr(-- NameExpr(c)))
        "#]],
    );
}

#[test]
fn a_cast_is_known_by_what_comes_after_it() {
    have_shapes(
        &[
            "(b) c",
            "(b) -c",
            "(int) -c",
            "(b<c>) -d",
            "(b[]) c",
            "(b & c) d",
            "(b & c) - d",
            "(b & c<d>) -e",
            "(@A b) c",
            "(b) (c)",
            "(b) !c",
            "(b)",
            "(b) ++c",
            "(b<c>.d) - e",
            "(b<c> & d) - e",
            "(int & b) - c",
            "(void & b) c",
        ],
        &expect![[r#"
            (b) c
              CastExpr(( ClassType(ClassTypePart(b)) ) NameExpr(c))
            (b) -c
              BinaryExpr(ParenExpr(( NameExpr(b) )) - NameExpr(c))
            (int) -c
              CastExpr(( PrimitiveType(int) ) PrefixExpr(- NameExpr(c)))
            (b<c>) -d
              CastExpr(( ClassType(ClassTypePart(b TypeArguments(< ClassType(ClassTypePart(c)) >))) ) PrefixExpr(- NameExpr(d)))
            (b[]) c
              CastExpr(( ArrayType(ClassType(ClassTypePart(b)) Dimension([ ])) ) NameExpr(c))
            (b & c) d
              CastExpr(( IntersectionType(ClassType(ClassTypePart(b)) & ClassType(ClassTypePart(c))) ) NameExpr(d))
            (b & c) - d
              BinaryExpr(ParenExpr(( BinaryExpr(NameExpr(b) & NameExpr(c)) )) - NameExpr(d))
            (b & c<d>) -e
              CastExpr(( IntersectionType(ClassType(ClassTypePart(b)) & ClassType(ClassTypePart(c TypeArguments(< ClassType(ClassTypePart(d)) >)))) ) PrefixExpr(- NameExpr(e)))
            (@A b) c
              CastExpr(( ClassType(ClassTypePart(Annotation(@ Name(A)) b)) ) NameExpr(c))
            (b) (c)
              CastExpr(( ClassType(ClassTypePart(b)) ) ParenExpr(( NameExpr(c) )))
            (b) !c
              CastExpr(( ClassType(ClassTypePart(b)) ) PrefixExpr(! NameExpr(c)))
            (b)
              ParenExpr(( NameExpr(b) ))
            (b) ++c
              ChainExpr(ParenExpr(( NameExpr(b) )) PostfixStep(++))
              24..24: expected `;`
            (b<c>.d) - e
              BinaryExpr(ParenExpr(( BinaryExpr(NameExpr(b) < NameExpr(c) >) Error(. d) )) - NameExpr(e))
              23..23: expected an expression
            (b<c> & d) - e
              CastExpr(( IntersectionType(ClassType(ClassTypePart(b TypeArguments(< ClassType(ClassTypePart(c)) >))) & ClassType(ClassTypePart(d))) ) PrefixExpr(- NameExpr(e)))
            (int & b) - c
              BinaryExpr(ParenExpr(( Error(int & b) )) - NameExpr(c))
              19..19: expected an expression
            (void & b) c
              CastExpr(( IntersectionType(VoidType(void) & ClassType(ClassTypePart(b))) ) NameExpr(c))
        "#]],
    );
}

#[test]
fn a_chain_holds_every_step() {
    have_shapes(
        &[
            "b",
            "b.c",
            "b.c(d, e).<F>g()[1].h",
            "b()",
            "this.b",
            "this",
            "A.this.b",
            "super.b()",
            "A.super.b",
            "b++",
            "b++--",
            "\"b\".c()",
            "b.new C().d",
            "new B().c()",
        ],
        &expect![[r#"
            b
              NameExpr(b)
            b.c
              ChainExpr(NameExpr(b) FieldStep(. c))
            b.c(d, e).<F>g()[1].h
              ChainExpr(NameExpr(b) CallStep(. c Arguments(( NameExpr(d) , NameExpr(e) ))) CallStep(. TypeArguments(< ClassType(ClassTypePart(F)) >) g Arguments(( ))) IndexStep([ LiteralExpr(1) ]) FieldStep(. h))
            b()
              CallExpr(b Arguments(( )))
            this.b
              ChainExpr(ThisExpr(this) FieldStep(. b))
            this
              ThisExpr(this)
            A.this.b
              ChainExpr(NameExpr(A) ThisStep(. this) FieldStep(. b))
            super.b()
              ChainExpr(SuperExpr(super) CallStep(. b Arguments(( ))))
            A.super.b
              ChainExpr(NameExpr(A) SuperStep(. super) FieldStep(. b))
            b++
              ChainExpr(NameExpr(b) PostfixStep(++))
            b++--
              ChainExpr(NameExpr(b) PostfixStep(++) PostfixStep(--))
            "b".c()
              ChainExpr(LiteralExpr("b") CallStep(. c Arguments(( ))))
            b.new C().d
              ChainExpr(NameExpr(b) NewStep(. NewExpr(new ClassType(ClassTypePart(C)) Arguments(( )))) FieldStep(. d))
            new B().c()
              ChainExpr(NewExpr(new ClassType(ClassTypePart(B)) Arguments(( ))) CallStep(. c Arguments(( ))))
        "#]],
    );
}

#[test]
fn class_literals() {
    have_shapes(
        &[
            "int.class",
            "int[][].class",
            "void.class",
            "b.c.class",
            "b[].class",
            "b.class.c()",
            "var[].class",
            "b<c>.class",
            "b @A [].class",
        ],
        &expect![[r#"
            int.class
              ClassLiteralExpr(PrimitiveType(int) . class)
            int[][].class
              ClassLiteralExpr(ArrayType(PrimitiveType(int) Dimension([ ]) Dimension([ ])) . class)
            void.class
              ClassLiteralExpr(VoidType(void) . class)
            b.c.class
              ClassLiteralExpr(ClassType(ClassTypePart(b) . ClassTypePart(c)) . class)
            b[].class
              ClassLiteralExpr(ArrayType(ClassType(ClassTypePart(b)) Dimension([ ])) . class)
            b.class.c()
              ChainExpr(ClassLiteralExpr(ClassType(ClassTypePart(b)) . class) CallStep(. c Arguments(( ))))
            var[].class
              ClassLiteralExpr(ArrayType(ClassType(ClassTypePart(var)) Dimension([ ])) . class)
            b<c>.class
              BinaryExpr(NameExpr(b) < NameExpr(c) >)
              22..22: expected an expression
              28..28: expected a name
            b @A [].class
              ClassLiteralExpr(ArrayType(ClassType(ClassTypePart(b)) Dimension(Annotation(@ Name(A)) [ ])) . class)
              18..19: the type before `.class` cannot have annotations
        "#]],
    );
}

#[test]
fn objects_and_arrays() {
    have_shapes(
        &[
            "new B(1)",
            "new <C>B.@D E<>(f)",
            "new B() { int c; }",
            "b.new <C>D<E>() {}",
            "new int[1][b][]",
            "new @A B @C [1] @D []",
            "new int[] {1, {2}, }",
            "new <C>B[1]",
            "new <C>[1]",
            "new <[1]",
        ],
        &expect![[r#"
            new B(1)
              NewExpr(new ClassType(ClassTypePart(B)) Arguments(( LiteralExpr(1) )))
            new <C>B.@D E<>(f)
              NewExpr(new TypeArguments(< ClassType(ClassTypePart(C)) >) ClassType(ClassTypePart(B) . ClassTypePart(Annotation(@ Name(D)) E TypeArguments(< >))) Arguments(( NameExpr(f) )))
            new B() { int c; }
              NewExpr(new ClassType(ClassTypePart(B)) Arguments(( )) ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(c) ;) }))
            b.new <C>D<E>() {}
              ChainExpr(NameExpr(b) NewStep(. NewExpr(new TypeArguments(< ClassType(ClassTypePart(C)) >) ClassType(ClassTypePart(D TypeArguments(< ClassType(ClassTypePart(E)) >))) Arguments(( )) ClassBody({ }))))
            new int[1][b][]
              ArrayCreationExpr(new PrimitiveType(int) DimensionExpr([ LiteralExpr(1) ]) DimensionExpr([ NameExpr(b) ]) Dimension([ ]))
            new @A B @C [1] @D []
              ArrayCreationExpr(new ClassType(ClassTypePart(Annotation(@ Name(A)) B)) DimensionExpr(Annotation(@ Name(C)) [ LiteralExpr(1) ]) Dimension(Annotation(@ Name(D)) [ ]))
            new int[] {1, {2}, }
              ArrayCreationExpr(new PrimitiveType(int) Dimension([ ]) ArrayInitializer({ LiteralExpr(1) , ArrayInitializer({ LiteralExpr(2) }) , }))
            new <C>B[1]
              ArrayCreationExpr(new Error(TypeArguments(< ClassType(ClassTypePart(C)) >)) ClassType(ClassTypePart(B)) DimensionExpr([ LiteralExpr(1) ]))
              22..23: type arguments cannot stand before the type of an array
            new <C>[1]
              ChainExpr(NewExpr(new TypeArguments(< ClassType(ClassTypePart(C)) >)) IndexStep([ LiteralExpr(1) ]))
              25..25: expected a type
            new <[1]
              NewExpr(new TypeArguments(< Error([ 1 ])))
              23..24: expected a type, found `[`
        "#]],
    );
}

#[test]
fn mistakes_in_what_is_created() {
    have_shapes(
        &[
            "new",
            "new B",
            "new B<>.C()",
            "new int()",
            "b.new C.D()",
            "b.new int[1]",
            "b.new C[1]",
            "new int[]",
            "new int[1] {}",
            "new int[][1]",
            "new B<>[1]",
            "new <C>B[1]",
            "new <C>int[1]",
        ],
        &expect![[r#"
            new
              NewExpr(new)
              21..21: expected a type
            new B
              NewExpr(new ClassType(ClassTypePart(B)))
              23..23: expected `(`
            new B<>.C()
              NewExpr(new ClassType(ClassTypePart(B TypeArguments(< >)) . ClassTypePart(C)) Arguments(( )))
              25..25: expected `(`
            new int()
              ArrayCreationExpr(new PrimitiveType(int))
              25..25: expected `[`
            b.new C.D()
              ChainExpr(NameExpr(b) NewStep(. NewExpr(new ClassType(ClassTypePart(C)))) CallStep(. D Arguments(( ))))
              25..25: expected `(`
            b.new int[1]
              ChainExpr(NameExpr(b) NewStep(. NewExpr(new)))
              23..23: expected a type
              28..28: expected `]`
            b.new C[1]
              ChainExpr(NameExpr(b) NewStep(. NewExpr(new ClassType(ClassTypePart(C)))) IndexStep([ LiteralExpr(1) ]))
              25..25: expected `(`
            new int[]
              ArrayCreationExpr(new PrimitiveType(int) Dimension([ ]))
              25..26: a new array needs a length, or its values
            new int[1] {}
              ArrayCreationExpr(new PrimitiveType(int) DimensionExpr([ LiteralExpr(1) ]) ArrayInitializer({ }))
              29..30: a new array cannot have both a length and values
            new int[][1]
              ArrayCreationExpr(new PrimitiveType(int) Dimension([ ]) Dimension([))
              28..28: expected `]`
            new B<>[1]
              ArrayCreationExpr(new ClassType(ClassTypePart(B TypeArguments(< >))) DimensionExpr([ LiteralExpr(1) ]))
              23..24: an array cannot be created with `<>`
            new <C>B[1]
              ArrayCreationExpr(new Error(TypeArguments(< ClassType(ClassTypePart(C)) >)) ClassType(ClassTypePart(B)) DimensionExpr([ LiteralExpr(1) ]))
              22..23: type arguments cannot stand before the type of an array
            new <C>int[1]
              ArrayCreationExpr(new Error(TypeArguments(< ClassType(ClassTypePart(C)) >)) PrimitiveType(int) DimensionExpr([ LiteralExpr(1) ]))
              22..23: type arguments cannot stand before the type of an array
        "#]],
    );
}

#[test]
fn mistakes_in_a_chain() {
    have_shapes(
        &[
            "b.",
            "b.<C>d",
            "b.<C>d.e()",
            "b.<>c()",
            "<B>c()",
            "super",
            "super[0]",
            "b().this",
            "b().super.c()",
            "b[1] @C [2]",
            "b.<C>d.class",
            "b[]",
            "b[",
            "b(c,)",
            "b(c d)",
            "b()()",
            "yield(1)",
        ],
        &expect![[r#"
            b.
              ChainExpr(NameExpr(b) FieldStep(.))
              20..20: expected a name
            b.<C>d
              ChainExpr(NameExpr(b) FieldStep(. Error(TypeArguments(< ClassType(ClassTypePart(C)) >)) d))
              20..21: type arguments here need the call of a method
            b.<C>d.e()
              ChainExpr(NameExpr(b) FieldStep(. Error(TypeArguments(< ClassType(ClassTypePart(C)) >)) d) CallStep(. e Arguments(( ))))
              20..21: type arguments here need the call of a method
            b.<>c()
              ChainExpr(NameExpr(b) CallStep(. TypeArguments(< >) c Arguments(( ))))
              21..21: expected a type
            <B>c()
              ConstructorCallExpr(TypeArguments(< ClassType(ClassTypePart(B)) >))
              21..21: expected `this`
            super
              ChainExpr(SuperExpr(super))
              23..23: expected `.`
            super[0]
              ChainExpr(SuperExpr(super) IndexStep([ LiteralExpr(0) ]))
              23..23: expected `.`
            b().this
              ChainExpr(CallExpr(b Arguments(( ))) ThisStep(. this))
              22..26: only the name of a class can stand before this
            b().super.c()
              ChainExpr(CallExpr(b Arguments(( ))) SuperStep(. super) CallStep(. c Arguments(( ))))
              22..27: only the name of a class can stand before this
            b[1] @C [2]
              ChainExpr(NameExpr(b) IndexStep([ LiteralExpr(1) ]) IndexStep(Error(Annotation(@ Name(C))) [ LiteralExpr(2) ]))
              23..24: an index cannot have annotations
            b.<C>d.class
              ChainExpr(NameExpr(b) FieldStep(. Error(TypeArguments(< ClassType(ClassTypePart(C)) >)) d Error(. class)))
              20..21: type arguments here need the call of a method
            b[]
              ClassLiteralExpr(ArrayType(ClassType(ClassTypePart(b)) Dimension([ ])))
              21..21: expected `.`
            b[
              ChainExpr(NameExpr(b) IndexStep([))
              20..20: expected an expression
            b(c,)
              CallExpr(b Arguments(( NameExpr(c) , )))
              22..22: expected an expression
            b(c d)
              CallExpr(b Arguments(( NameExpr(c) NameExpr(d) )))
              21..21: expected `,`
            b()()
              CallExpr(b Arguments(( )))
              21..21: expected `;`
            yield(1)
              CallExpr(yield Arguments(( LiteralExpr(1) )))
              18..23: a call of a method named `yield` needs something before it, as in `this.yield()`
        "#]],
    );
}

#[test]
fn a_wildcard_is_no_type_argument_of_a_call() {
    reports(
        &[
            "class A { { a.<?>b(); this.<@B ? extends C>d(); super.<E, ? super F>g(); } }",
            "class A { A() { <?>this(); } A(B b) { b.<?>super(); } A(C c) { <?>super(); } }",
            "class A { B a = C::<?>d; B b = C::<?>new; }",
            "class A { B a = new <?>B(); B b = c.new <?>B(); B d = c.new B<?>(); B e = c.new B<?>() { }; }",
            "class A { { switch (a) { case b.<?>c(): } } }",
        ],
        &expect![[r#"
            class A { { a.<?>b(); this.<@B ? extends C>d(); super.<E, ? super F>g(); } }
            15..16: a type argument here cannot be a wildcard
            31..32: a type argument here cannot be a wildcard
            58..59: a type argument here cannot be a wildcard

            class A { A() { <?>this(); } A(B b) { b.<?>super(); } A(C c) { <?>super(); } }
            17..18: a type argument here cannot be a wildcard
            41..42: a type argument here cannot be a wildcard
            64..65: a type argument here cannot be a wildcard

            class A { B a = C::<?>d; B b = C::<?>new; }
            20..21: a type argument here cannot be a wildcard
            35..36: a type argument here cannot be a wildcard

            class A { B a = new <?>B(); B b = c.new <?>B(); B d = c.new B<?>(); B e = c.new B<?>() { }; }
            21..22: a type argument here cannot be a wildcard
            41..42: a type argument here cannot be a wildcard
            62..63: a type argument here cannot be a wildcard
            82..83: a type argument here cannot be a wildcard

            class A { { switch (a) { case b.<?>c(): } } }
            33..34: a type argument here cannot be a wildcard

        "#]],
    );
    for text in [
        // javac refuses the first two only after its parser took them (JLS 15.9).
        "class A { B a = new B<?>(); }",
        "class A { B a = new C<?>.B<D, ? extends E>() { }; }",
        "class A { { a.<B<?>>c(); a.new B<C<?>>(); new <B<?>>C(); } }",
        "class A { B a = C::<D<?>>e; B b = C<?>::d; boolean c = a instanceof B<?>; }",
    ] {
        assert_eq!(parsed(text, JavaVersion::NEWEST).errors, [], "{text}");
    }
}

#[test]
fn mistakes_in_an_operation() {
    have_shapes(
        &[
            "b +",
            "+",
            "b ? c",
            "b ? : c",
            "b =",
            "b > > c",
            "b >> = c",
            "b instanceof",
            "b instanceof C<D>=e",
            "()",
            "(b, c)",
            "(b",
            "(void) b",
        ],
        &expect![[r#"
            b +
              BinaryExpr(NameExpr(b) +)
              21..21: expected an expression
            +
              PrefixExpr(+)
              19..19: expected an expression
            b ? c
              ConditionalExpr(NameExpr(b) ? NameExpr(c))
              23..23: expected `:`
            b ? : c
              ConditionalExpr(NameExpr(b) ? : NameExpr(c))
              21..21: expected an expression
            b =
              AssignExpr(NameExpr(b) =)
              21..21: expected an expression
            b > > c
              BinaryExpr(NameExpr(b) > > NameExpr(c))
              21..21: expected an expression
            b >> = c
              AssignExpr(BinaryExpr(NameExpr(b) > >) = NameExpr(c))
              22..22: expected an expression
            b instanceof
              InstanceofExpr(NameExpr(b) instanceof)
              30..30: expected a type
            b instanceof C<D>=e
              BinaryExpr(InstanceofExpr(NameExpr(b) instanceof ClassType(ClassTypePart(C TypeArguments(< ClassType(ClassTypePart(D)))))) >= NameExpr(e))
              34..36: a `>=` cannot end type arguments
            ()
              ParenExpr(( ))
              19..19: expected an expression
            (b, c)
              ParenExpr(( NameExpr(b) Error(, c) ))
              20..21: expected `)`, found `,`
            (b
              ParenExpr(( NameExpr(b))
              20..20: expected `)`
            (void) b
              CastExpr(( VoidType(void) ) NameExpr(b))
        "#]],
    );
}

#[test]
fn a_number_out_of_range_is_reported_where_it_is() {
    have_shapes(
        &[
            "2147483648",
            "-2147483648",
            "- /**/ 2147483648",
            "-(2147483648)",
            "+2147483648",
            "b - 2147483648",
            "-2147483649",
            "9223372036854775808L",
            "-9223372036854775808L",
            "0x100000000",
            "1e400",
            "1e-400",
        ],
        &expect![[r#"
            2147483648
              LiteralExpr(2147483648)
              18..28: this number is too large for its type, unless a minus is before it
            -2147483648
              PrefixExpr(- LiteralExpr(2147483648))
            - /**/ 2147483648
              PrefixExpr(- LiteralExpr(2147483648))
            -(2147483648)
              PrefixExpr(- ParenExpr(( LiteralExpr(2147483648) )))
              20..30: this number is too large for its type, unless a minus is before it
            +2147483648
              PrefixExpr(+ LiteralExpr(2147483648))
              19..29: this number is too large for its type, unless a minus is before it
            b - 2147483648
              BinaryExpr(NameExpr(b) - LiteralExpr(2147483648))
              22..32: this number is too large for its type, unless a minus is before it
            -2147483649
              PrefixExpr(- LiteralExpr(2147483649))
              19..29: this number is too large for its type
            9223372036854775808L
              LiteralExpr(9223372036854775808L)
              18..38: this number is too large for its type, unless a minus is before it
            -9223372036854775808L
              PrefixExpr(- LiteralExpr(9223372036854775808L))
            0x100000000
              LiteralExpr(0x100000000)
              18..29: this number is too large for its type
            1e400
              LiteralExpr(1e400)
              18..23: this number is too large for its type
            1e-400
              LiteralExpr(1e-400)
              18..24: this number is too small for its type, and would be zero
        "#]],
    );
}

#[test]
fn only_some_expressions_are_statements() {
    reports(
        &[
            "class A { { a(); a++; --a; a = b; new A(); a.new B(); } }",
            "class A { { a + b(); } }",
            "class A { { a; } }",
            "class A { { a.b; } }",
            "class A { { (a()); } }",
            "class A { { (A) a(); } }",
            "class A { { new A[1]; } }",
            "class A { { int.class; } }",
            "class A { { -a++; } }",
        ],
        &expect![[r#"
            class A { { a(); a++; --a; a = b; new A(); a.new B(); } }

            class A { { a + b(); } }
            12..13: this expression cannot be a statement

            class A { { a; } }
            12..13: this expression cannot be a statement

            class A { { a.b; } }
            12..13: this expression cannot be a statement

            class A { { (a()); } }
            12..13: this expression cannot be a statement

            class A { { (A) a(); } }
            12..13: this expression cannot be a statement

            class A { { new A[1]; } }
            12..15: this expression cannot be a statement

            class A { { int.class; } }
            12..15: this expression cannot be a statement

            class A { { -a++; } }
            12..13: this expression cannot be a statement

        "#]],
    );
}

#[test]
fn a_constructor_can_call_another() {
    reports(
        &[
            "class A { A() { this(); } }",
            "class A { A() { a.super(1); } }",
            "class A { A() { a(); super(); } }",
            "class A { void a() { ; this(); } }",
        ],
        &expect![[r#"
            class A { A() { this(); } }

            class A { A() { a.super(1); } }

            class A { A() { a(); super(); } }

            class A { void a() { ; this(); } }

        "#]],
    );
}

#[test]
fn a_yield_and_parentheses_are_a_statement_when_what_follows_cannot_be_a_call() {
    let is_yield = |code: &str, version| {
        let text = format!("class A {{ {{ {code} }} }}");
        let tree = parsed(&text, version).tree;
        shape(SyntaxElement::Node(tree.root())).contains("YieldStmt")
    };
    for code in ["yield (a) + b;", "yield ((a));", "yield (a b);"] {
        assert!(is_yield(code, JavaVersion::JAVA_14), "{code}");
        assert!(!is_yield(code, JavaVersion::JAVA_13), "{code}");
    }
    for code in ["yield (a, b);", "yield ();"] {
        assert!(!is_yield(code, JavaVersion::NEWEST), "{code}");
    }
    for code in [
        "yield (new A<B, C>());",
        "yield (A<B, C<D>>) e;",
        "yield (A<B<C<D>>, E>) f;",
        "yield (A<B<C<D<E>>>, F>) g;",
        "yield (() -> { A<B, C> d; });",
        "yield (new boolean[]{a < b, c});",
        "yield (new int[]{a < b ? 1 : 2, c >= d ? 1 : 2, e});",
    ] {
        assert!(!is_yield(code, JavaVersion::JAVA_22), "{code}");
        assert!(is_yield(code, JavaVersion::JAVA_23), "{code}");
    }
    // A `>` comes before a comma.
    for code in [
        "yield (A<B<C>, D>) e;",
        "yield (A<B, C<D>, E>) f;",
        "yield (A<B<C<D> >, E>) f;",
        "yield (A<B<C<D<E<F>>>>, G>) h;",
        "yield (new A<B<C>, D>());",
        "yield (() -> { A<B<C>, D> e; });",
        "yield (new int[]{a < b ? 1 : 2, c > d ? 1 : 2, e});",
    ] {
        assert!(!is_yield(code, JavaVersion::NEWEST), "{code}");
    }
}

#[test]
fn forms_that_some_versions_refuse() {
    is_refused_from("class A { int a = _; }", JavaVersion::JAVA_9);
    is_refused_from("class A { int a = b._(); }", JavaVersion::JAVA_9);
    is_refused_from("class A { int a = yield(1); }", JavaVersion::JAVA_14);
    is_refused_from("class A { int a = (var) b; }", JavaVersion::JAVA_10);
    for (text, first) in [
        ("class A { A a = new A<>() {}; }", JavaVersion::JAVA_9),
        ("class A { A() { a(); this(1); } }", JavaVersion::JAVA_25),
        (
            "class A { int a = b instanceof C + d; }",
            JavaVersion::JAVA_14,
        ),
        (
            "class A { int a = b instanceof C += d; }",
            JavaVersion::JAVA_15,
        ),
        (
            "class A { int a = b instanceof C<D>>=e; }",
            JavaVersion::JAVA_15,
        ),
        ("class A { int a = (A & void) b; }", JavaVersion::JAVA_9),
    ] {
        for version in JavaVersion::all() {
            let is_accepted = parsed(text, version).errors.is_empty();
            assert_eq!(is_accepted, version >= first, "{text} at {version}");
        }
    }
}
