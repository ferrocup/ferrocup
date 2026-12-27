//! Lambdas, method references and `switch` expressions (JLS 15.13, 15.27 and 15.28).

use expect_test::expect;
use ferrocup_java_version::JavaVersion;

use super::expressions::have_shapes;
use super::{is_refused_from, parsed, reports};

#[test]
fn a_lambda_is_the_last_operand_of_what_is_around_it() {
    have_shapes(
        &[
            "b -> c",
            "(b, c) -> { }",
            "() -> b -> c",
            "(final B b, C... c) -> d",
            "(var b) -> c",
            "(_, _) -> b",
            "b + (c) -> d",
            "(B) c -> d",
            "b ? c -> d : (e) -> f",
            "b -> c ? d : e",
            "b(c -> d, e)",
            "b -> { }.c()",
        ],
        &expect![[r#"
            b -> c
              LambdaExpr(InferredParameter(b) -> NameExpr(c))
            (b, c) -> { }
              LambdaExpr(LambdaParameters(( InferredParameter(b) , InferredParameter(c) )) -> Block({ }))
            () -> b -> c
              LambdaExpr(LambdaParameters(( )) -> LambdaExpr(InferredParameter(b) -> NameExpr(c)))
            (final B b, C... c) -> d
              LambdaExpr(LambdaParameters(( Parameter(Modifiers(final) ClassType(ClassTypePart(B)) b) , Parameter(ClassType(ClassTypePart(C)) VariableArity(...) c) )) -> NameExpr(d))
            (var b) -> c
              LambdaExpr(LambdaParameters(( Parameter(VarType(VarKw:var) b) )) -> NameExpr(c))
            (_, _) -> b
              LambdaExpr(LambdaParameters(( InferredParameter(Underscore:_) , InferredParameter(Underscore:_) )) -> NameExpr(b))
            b + (c) -> d
              BinaryExpr(NameExpr(b) + LambdaExpr(LambdaParameters(( InferredParameter(c) )) -> NameExpr(d)))
            (B) c -> d
              CastExpr(( ClassType(ClassTypePart(B)) ) LambdaExpr(InferredParameter(c) -> NameExpr(d)))
            b ? c -> d : (e) -> f
              ConditionalExpr(NameExpr(b) ? LambdaExpr(InferredParameter(c) -> NameExpr(d)) : LambdaExpr(LambdaParameters(( InferredParameter(e) )) -> NameExpr(f)))
            b -> c ? d : e
              LambdaExpr(InferredParameter(b) -> ConditionalExpr(NameExpr(c) ? NameExpr(d) : NameExpr(e)))
            b(c -> d, e)
              CallExpr(b Arguments(( LambdaExpr(InferredParameter(c) -> NameExpr(d)) , NameExpr(e) )))
            b -> { }.c()
              ChainExpr(LambdaExpr(InferredParameter(b) -> Block({ })) CallStep(. c Arguments(( ))))
        "#]],
    );
}

#[test]
fn a_lambda_that_is_wrong() {
    have_shapes(
        &[
            "(b, int c) -> d",
            "(int b, c, d) -> e",
            "(var b, int c) -> d",
            "(var... b) -> c",
            "(var b[]) -> c",
            "(var[] b) -> c",
            "(B... b, C c) -> d",
            "(static B b) -> c",
            "(final b) -> c",
            "(B this) -> c",
            "(B b.this) -> c",
            "(b.c) -> d",
            "(int) -> b",
            "(1) -> b",
            "((b)) -> c",
            "(b,) -> c",
            "(int _[]) -> b",
            "b -> ",
            "b -> return c",
            "b() -> c",
            "b -> { }.this",
            "(var b @C []) -> d",
            "(var @B ... c) -> d",
        ],
        &expect![[r#"
            (b, int c) -> d
              LambdaExpr(LambdaParameters(( InferredParameter(b) , Parameter(PrimitiveType(int) c) )) -> NameExpr(d))
              22..25: the parameters of a lambda must all have a type, all have `var`, or all have neither
            (int b, c, d) -> e
              LambdaExpr(LambdaParameters(( Parameter(PrimitiveType(int) b) , InferredParameter(c) , InferredParameter(d) )) -> NameExpr(e))
              26..27: the parameters of a lambda must all have a type, all have `var`, or all have neither
              29..30: the parameters of a lambda must all have a type, all have `var`, or all have neither
            (var b, int c) -> d
              LambdaExpr(LambdaParameters(( Parameter(VarType(VarKw:var) b) , Parameter(PrimitiveType(int) c) )) -> NameExpr(d))
              26..29: the parameters of a lambda must all have a type, all have `var`, or all have neither
            (var... b) -> c
              LambdaExpr(LambdaParameters(( Parameter(VarType(VarKw:var) VariableArity(...) b) )) -> NameExpr(c))
              22..25: a variable that is declared with `var` cannot have brackets
            (var b[]) -> c
              LambdaExpr(LambdaParameters(( Parameter(VarType(VarKw:var) b Dimension([ ])) )) -> NameExpr(c))
              24..25: a variable that is declared with `var` cannot have brackets
            (var[] b) -> c
              LambdaExpr(LambdaParameters(( Parameter(ArrayType(ClassType(ClassTypePart(var)) Dimension([ ])) b) )) -> NameExpr(c))
              19..22: a variable that is declared with `var` cannot have brackets
            (B... b, C c) -> d
              LambdaExpr(LambdaParameters(( Parameter(ClassType(ClassTypePart(B)) VariableArity(...) b) , Parameter(ClassType(ClassTypePart(C)) c) )) -> NameExpr(d))
              20..23: only the last one can have a `...`
            (static B b) -> c
              LambdaExpr(LambdaParameters(( Parameter(Modifiers(static) ClassType(ClassTypePart(B)) b) )) -> NameExpr(c))
              19..25: a parameter has no modifier but `final`
            (final b) -> c
              LambdaExpr(LambdaParameters(( Parameter(Modifiers(final) ClassType(ClassTypePart(b))) )) -> NameExpr(c))
              26..26: expected a name
            (B this) -> c
              LambdaExpr(LambdaParameters(( Parameter(ClassType(ClassTypePart(B)) Error(this)) )) -> NameExpr(c))
              21..25: `this` can only be the first parameter of a method
            (B b.this) -> c
              LambdaExpr(LambdaParameters(( Parameter(ClassType(ClassTypePart(B)) Error(b . this)) )) -> NameExpr(c))
              21..22: `this` can only be the first parameter of a method
            (b.c) -> d
              LambdaExpr(LambdaParameters(( InferredParameter(Error(b . c)) )) -> NameExpr(d))
              19..20: a parameter with a `.` in its name must end in `this`
            (int) -> b
              LambdaExpr(LambdaParameters(( Parameter(PrimitiveType(int)) )) -> NameExpr(b))
              22..22: expected a name
            (1) -> b
              LambdaExpr(LambdaParameters(( Error(1) )) -> NameExpr(b))
              19..20: expected a type, found a number
            ((b)) -> c
              LambdaExpr(LambdaParameters(( Error(( b )) )) -> NameExpr(c))
              19..20: expected a type, found `(`
            (b,) -> c
              LambdaExpr(LambdaParameters(( InferredParameter(b) , )) -> NameExpr(c))
              21..21: expected a type
            (int _[]) -> b
              LambdaExpr(LambdaParameters(( Parameter(PrimitiveType(int) Underscore:_ Dimension([ ])) )) -> NameExpr(b))
              24..25: a variable without a name cannot have brackets
            b -> 
              LambdaExpr(InferredParameter(b) ->)
              22..22: expected an expression
            b -> return c
              LambdaExpr(InferredParameter(b) ->)
              22..22: expected an expression
            b() -> c
              CallExpr(b Arguments(( )))
              21..21: expected `;`
            b -> { }.this
              ChainExpr(LambdaExpr(InferredParameter(b) -> Block({ })) ThisStep(. this))
              27..31: only the name of a class can stand before this
            (var b @C []) -> d
              LambdaExpr(LambdaParameters(( Parameter(VarType(VarKw:var) b Dimension(Annotation(@ Name(C)) [ ])) )) -> NameExpr(d))
              25..26: a variable that is declared with `var` cannot have brackets
            (var @B ... c) -> d
              LambdaExpr(LambdaParameters(( Parameter(VarType(VarKw:var) VariableArity(Annotation(@ Name(B)) ...) c) )) -> NameExpr(d))
              23..24: a variable that is declared with `var` cannot have brackets
        "#]],
    );
}

#[test]
fn a_method_reference_is_a_step_of_a_chain() {
    have_shapes(
        &[
            "b::c",
            "b.c::<D>new",
            "B<C>::d",
            "B<C>.D[]::new",
            "int[]::new",
            "super::b",
            "B.super::c",
            "b::c.d::e",
            "@B C::d",
            "@B int @C []::new",
            "b < c > d",
            "b(c < d, e > f)",
            "b(c<d, e>::f)",
        ],
        &expect![[r#"
            b::c
              ChainExpr(NameExpr(b) MethodRefStep(:: c))
            b.c::<D>new
              ChainExpr(NameExpr(b) FieldStep(. c) MethodRefStep(:: TypeArguments(< ClassType(ClassTypePart(D)) >) new))
            B<C>::d
              ChainExpr(ClassType(ClassTypePart(B TypeArguments(< ClassType(ClassTypePart(C)) >))) MethodRefStep(:: d))
            B<C>.D[]::new
              ChainExpr(ArrayType(ClassType(ClassTypePart(B TypeArguments(< ClassType(ClassTypePart(C)) >)) . ClassTypePart(D)) Dimension([ ])) MethodRefStep(:: new))
            int[]::new
              ChainExpr(ArrayType(PrimitiveType(int) Dimension([ ])) MethodRefStep(:: new))
            super::b
              ChainExpr(SuperExpr(super) MethodRefStep(:: b))
            B.super::c
              ChainExpr(NameExpr(B) SuperStep(. super) MethodRefStep(:: c))
            b::c.d::e
              ChainExpr(NameExpr(b) MethodRefStep(:: c) FieldStep(. d) MethodRefStep(:: e))
            @B C::d
              ChainExpr(ClassType(ClassTypePart(Annotation(@ Name(B)) C)) MethodRefStep(:: d))
            @B int @C []::new
              ChainExpr(ArrayType(PrimitiveType(Annotation(@ Name(B)) int) Dimension(Annotation(@ Name(C)) [ ])) MethodRefStep(:: new))
            b < c > d
              BinaryExpr(NameExpr(b) < NameExpr(c) > NameExpr(d))
            b(c < d, e > f)
              CallExpr(b Arguments(( BinaryExpr(NameExpr(c) < NameExpr(d)) , BinaryExpr(NameExpr(e) > NameExpr(f)) )))
            b(c<d, e>::f)
              CallExpr(b Arguments(( ChainExpr(ClassType(ClassTypePart(c TypeArguments(< ClassType(ClassTypePart(d)) , ClassType(ClassTypePart(e)) >))) MethodRefStep(:: f)) )))
        "#]],
    );
}

#[test]
fn a_method_reference_that_is_wrong() {
    have_shapes(
        &[
            "b::",
            "b::c()",
            "b::this",
            "b::<>c",
            "B<void>::c",
            "B<C>.@D E::f",
            "B<C> @D []::new",
            "(B<C>)::d",
            "@B c()::d",
            "@B int::c",
            "@B C::d::e",
            "@B c",
            "@B",
            "@interface",
            "b(@interface)",
            "void::b",
            "b++::c",
        ],
        &expect![[r#"
            b::
              ChainExpr(NameExpr(b) MethodRefStep(::))
              21..21: expected a name
            b::c()
              ChainExpr(NameExpr(b) MethodRefStep(:: c))
              22..22: expected `;`
            b::this
              ChainExpr(NameExpr(b) MethodRefStep(::))
              21..21: expected a name
            b::<>c
              ChainExpr(NameExpr(b) MethodRefStep(:: TypeArguments(< >) c))
              22..22: expected a type
            B<void>::c
              BinaryExpr(NameExpr(B) <)
              20..20: expected an expression
              24..24: expected a name
            B<C>.@D E::f
              BinaryExpr(NameExpr(B) < NameExpr(C) >)
              22..22: expected an expression
            B<C> @D []::new
              BinaryExpr(NameExpr(B) < NameExpr(C) > Error(Annotation(@ Name(D))))
              23..24: annotations here can only be on the type of a method reference
              25..25: expected an expression
            (B<C>)::d
              CastExpr(( ClassType(ClassTypePart(B TypeArguments(< ClassType(ClassTypePart(C)) >))) ))
              24..24: expected an expression
            @B c()::d
              Error(Annotation(@ Name(B)))
              ChainExpr(CallExpr(c Arguments(( ))) MethodRefStep(:: d))
              18..19: annotations here can only be on the type of a method reference
            @B int::c
              Error(Annotation(@ Name(B)))
              ChainExpr(PrimitiveType(int) MethodRefStep(:: c))
              18..19: annotations here can only be on the type of a method reference
            @B C::d::e
              ChainExpr(ClassType(ClassTypePart(Annotation(@ Name(B)) C)) MethodRefStep(:: d) MethodRefStep(:: e))
              25..27: annotations here can only be on the type of a method reference
            @B c
              Error(Annotation(@ Name(B)))
              NameExpr(c)
              18..19: annotations here can only be on the type of a method reference
            @B
              Error(Annotation(@ Name(B)))
              18..19: annotations here can only be on the type of a method reference
            @interface
              17..17: expected a value for the variable
              28..28: expected a name
            b(@interface)
              CallExpr(b Arguments(( Error(@ interface) )))
              20..21: expected an expression, found `@`
            void::b
              17..17: expected a value for the variable
              22..22: expected a name
            b++::c
              ChainExpr(NameExpr(b) PostfixStep(++))
              21..21: expected `;`
        "#]],
    );
}

#[test]
fn a_switch_with_a_value() {
    have_shapes(
        &[
            "switch (b) { case 1 -> 2; case 3, 4 -> { yield 5; } default -> throw c; }",
            "switch (b) { default: yield c; }",
            "switch (b) { default -> c -> d; }",
            "-switch (b) { } + c",
            "(B) switch (b) { }",
            "switch (b) { }.c()",
            "switch (b) { }[1]",
            "switch (b) { default -> c }",
            "switch (b) { default -> return c; }",
            "switch (b)",
        ],
        &expect![[r#"
            switch (b) { case 1 -> 2; case 3, 4 -> { yield 5; } default -> throw c; }
              SwitchExpr(switch ( NameExpr(b) ) SwitchBlock({ SwitchRule(SwitchLabel(case LiteralExpr(1)) -> ExprStmt(LiteralExpr(2) ;)) SwitchRule(SwitchLabel(case LiteralExpr(3) , LiteralExpr(4)) -> Block({ YieldStmt(YieldKw:yield LiteralExpr(5) ;) })) SwitchRule(SwitchLabel(default) -> ThrowStmt(throw NameExpr(c) ;)) }))
            switch (b) { default: yield c; }
              SwitchExpr(switch ( NameExpr(b) ) SwitchBlock({ SwitchGroup(SwitchLabel(default) : YieldStmt(YieldKw:yield NameExpr(c) ;)) }))
            switch (b) { default -> c -> d; }
              SwitchExpr(switch ( NameExpr(b) ) SwitchBlock({ SwitchRule(SwitchLabel(default) -> ExprStmt(LambdaExpr(InferredParameter(c) -> NameExpr(d)) ;)) }))
            -switch (b) { } + c
              BinaryExpr(PrefixExpr(- SwitchExpr(switch ( NameExpr(b) ) SwitchBlock({ }))) + NameExpr(c))
            (B) switch (b) { }
              CastExpr(( ClassType(ClassTypePart(B)) ) SwitchExpr(switch ( NameExpr(b) ) SwitchBlock({ })))
            switch (b) { }.c()
              SwitchExpr(switch ( NameExpr(b) ) SwitchBlock({ }))
              32..32: expected `;`
            switch (b) { }[1]
              SwitchExpr(switch ( NameExpr(b) ) SwitchBlock({ }))
              32..32: expected `;`
            switch (b) { default -> c }
              SwitchExpr(switch ( NameExpr(b) ) SwitchBlock({ SwitchRule(SwitchLabel(default) -> ExprStmt(NameExpr(c))) }))
              43..43: expected `;`
            switch (b) { default -> return c; }
              SwitchExpr(switch ( NameExpr(b) ) SwitchBlock({ SwitchRule(SwitchLabel(default) -> Error(return c ;)) }))
              41..41: expected an expression, a block or a `throw`
            switch (b)
              SwitchExpr(switch ( NameExpr(b) ))
              28..28: expected `{`
        "#]],
    );
}

#[test]
fn an_arrow_ends_a_label_unless_a_bracket_is_open() {
    let is_rule = |label: &str| {
        let text = format!("class A {{ {{ switch (a) {{ case {label} -> b(); }} }} }}");
        assert_eq!(parsed(&text, JavaVersion::NEWEST).errors, [], "{label}");
    };
    for label in [
        "b",
        "(b)",
        "b ? c : d",
        "b + (c)",
        "(B) (c)",
        "b = c",
        "b(c -> d)",
        "new B(c -> d)",
        "b, (c)",
        "(new int[] {1, 2}.length)",
        "b::c",
        "switch (b) { default -> c -> d; }",
        "new B() { Object c = d -> e; }",
    ] {
        is_rule(label);
    }
    reports(
        &[
            "class A { { switch (a) { case (b -> c) -> d(); } } }",
            "class A { { switch (a) { case b[c -> d] -> e(); } } }",
            "class A { { switch (a) { case b ? c -> d : e -> f(); } } }",
            "class A { { switch (a) { case () -> b -> c(); } } }",
            "class A { { switch (a) { case (B b) -> c -> d(); } } }",
        ],
        &expect![[r#"
            class A { { switch (a) { case (b -> c) -> d(); } } }
            31..32: a lambda cannot stand in the label of a `switch`

            class A { { switch (a) { case b[c -> d] -> e(); } } }
            32..33: a lambda cannot stand in the label of a `switch`

            class A { { switch (a) { case b ? c -> d : e -> f(); } } }
            34..35: a lambda cannot stand in the label of a `switch`

            class A { { switch (a) { case () -> b -> c(); } } }
            30..31: a lambda cannot stand in the label of a `switch`
            44..44: expected `:`

            class A { { switch (a) { case (B b) -> c -> d(); } } }
            30..31: a lambda cannot stand in the label of a `switch`
            47..47: expected `:`

        "#]],
    );
}

#[test]
fn a_guard_has_a_lambda_whose_parameters_are_no_names_alone() {
    for guard in [
        "((C) (D d) -> e).f()",
        "((C) () -> d).e()",
        "(() -> { return d; }).e()",
        "((C) (@D final E e) -> f).g()",
        "((C) (int @D ... d) -> e).f()",
        "((C) (@D E<F>[] @G(h) @I ... j) -> k).l()",
        "(d.e @F ... f) -> { }",
        "((C) () -> (D) e -> f).g()",
        "c[((D) (int e) -> e).f()]",
        "c ? (D d) -> e : f",
        "!((C) (D d, E e) -> f).g() && h",
        "() -> { }",
        "(final D d) -> { }",
        "(@C final D d) -> { }",
    ] {
        let text = format!("class A {{ {{ switch (a) {{ case B b when {guard} -> c(); }} }} }}");
        assert_eq!(parsed(&text, JavaVersion::NEWEST).errors, [], "{guard}");
    }
    reports(
        &[
            "class A { { switch (a) { case B b when (c -> d) -> e(); } } }",
            "class A { { switch (a) { case B b when ((C) (d) -> e).f() -> g(); } } }",
            "class A { { switch (a) { case B b when ((C) (d, e) -> f).g() -> h(); } } }",
            "class A { { switch (a) { case B b when c[d -> e] -> f(); } } }",
            "class A { { switch (a) { case B b when c ? d -> e : f -> g(); } } }",
            // The constants of another `switch` in a guard have none.
            "class A { { switch (a) { case B b when switch (c) { case (() -> d): } -> e(); } } }",
        ],
        &expect![[r#"
            class A { { switch (a) { case B b when (c -> d) -> e(); } } }
            40..41: a lambda cannot stand in the label of a `switch`

            class A { { switch (a) { case B b when ((C) (d) -> e).f() -> g(); } } }
            44..45: a lambda cannot stand in the label of a `switch`

            class A { { switch (a) { case B b when ((C) (d, e) -> f).g() -> h(); } } }
            44..45: a lambda cannot stand in the label of a `switch`

            class A { { switch (a) { case B b when c[d -> e] -> f(); } } }
            41..42: a lambda cannot stand in the label of a `switch`

            class A { { switch (a) { case B b when c ? d -> e : f -> g(); } } }
            43..44: a lambda cannot stand in the label of a `switch`

            class A { { switch (a) { case B b when switch (c) { case (() -> d): } -> e(); } } }
            58..59: a lambda cannot stand in the label of a `switch`

        "#]],
    );
}

#[test]
fn comparisons_in_the_parentheses_of_a_label_are_no_parameters() {
    let rule = |label: &str| format!("class A {{ {{ switch (a) {{ {label} -> b(); }} }} }}");
    for constant in [
        "(c < d ? e > f ? 1 : 2 : 3)",
        "(c.d < e.f ? g > h ? 1 : 2 : 3)",
        "(c < d ? e < f ? g >> h : 1 : 2)",
        "(c < d & e > f.g)",
        "(c < d & e > f && g)",
        "(c < d & e ? f > g : h)",
    ] {
        let text = rule(&format!("case {constant}"));
        for version in JavaVersion::all().filter(|version| *version >= JavaVersion::JAVA_14) {
            assert_eq!(parsed(&text, version).errors, [], "{text} at {version}");
        }
        let text = rule(&format!("case B b when {constant}"));
        assert_eq!(parsed(&text, JavaVersion::NEWEST).errors, [], "{text}");
    }
    reports(
        &[
            // javac takes these for parameters at every version.
            "class A { { switch (a) { case (b < c & d > e) -> f(); } } }",
            "class A { { switch (a) { case B b when (c < d & e > f) -> g(); } } }",
            "class A { { switch (a) { case (B<? extends C> d) -> e(); } } }",
        ],
        &expect![[r#"
            class A { { switch (a) { case (b < c & d > e) -> f(); } } }
            30..31: a lambda cannot stand in the label of a `switch`
            37..38: expected `>`, found `&`
            52..52: expected `:`

            class A { { switch (a) { case B b when (c < d & e > f) -> g(); } } }
            46..47: expected `>`, found `&`
            61..61: expected `:`

            class A { { switch (a) { case (B<? extends C> d) -> e(); } } }
            30..31: a lambda cannot stand in the label of a `switch`
            55..55: expected `:`

        "#]],
    );
}

fn is_right_at_every_version(text: &str) {
    for version in JavaVersion::all() {
        assert_eq!(parsed(text, version).errors, [], "{text} at {version}");
    }
}

#[test]
fn a_form_that_some_versions_read_otherwise() {
    for (text, first) in [
        ("class A { B a = _ -> b; }", JavaVersion::JAVA_22),
        ("class A { B a = (_, b) -> c; }", JavaVersion::JAVA_22),
        ("class A { B a = (int _) -> c; }", JavaVersion::JAVA_22),
        ("class A { B a = (void b) -> c; }", JavaVersion::JAVA_9),
        ("class A { int a = switch (b) { }; }", JavaVersion::JAVA_14),
    ] {
        for version in JavaVersion::all() {
            let is_accepted = parsed(text, version).errors.is_empty();
            assert_eq!(is_accepted, version >= first, "{text} at {version}");
        }
    }
    // Before, `var` is a class, and it is also one with brackets.
    for (text, is_right) in [
        ("class A { B a = (var b) -> c; }", [true, true, false, true]),
        (
            "class A { B a = (var b, int c) -> d; }",
            [true, true, false, false],
        ),
        (
            "class A { B a = (var... b) -> c; }",
            [true, true, false, false],
        ),
        (
            "class A { B a = (var[] b) -> c; }",
            [true, true, false, false],
        ),
        ("class A { B a = (var b, c) -> d; }", [false; 4]),
    ] {
        for (version, is_right) in [
            JavaVersion::JAVA_8,
            JavaVersion::JAVA_9,
            JavaVersion::JAVA_10,
            JavaVersion::JAVA_11,
        ]
        .into_iter()
        .zip(is_right)
        {
            let is_accepted = parsed(text, version).errors.is_empty();
            assert_eq!(is_accepted, is_right, "{text} at {version}");
        }
    }
    // javac 8 refuses it first alone.
    is_right_at_every_version("class A { B a = (int b, void c) -> d; }");
    is_right_at_every_version("class A { B a = (final B<C> b[]) -> d; }");
    is_refused_from("class A { B a = (yield b) -> c; }", JavaVersion::JAVA_14);
    is_refused_from("class A { B a = b::_; }", JavaVersion::JAVA_9);
}

#[test]
fn a_yield_and_a_lambda_are_a_statement() {
    for code in [
        "yield (a) -> b;",
        "yield (a, b) -> c;",
        "yield () -> a;",
        "yield (A<B, C> a) -> b;",
        "yield a -> b;",
    ] {
        let text = format!("class A {{ {{ {code} }} }}");
        for version in JavaVersion::all() {
            let is_accepted = parsed(&text, version).errors.is_empty();
            assert_eq!(
                is_accepted,
                version >= JavaVersion::JAVA_14,
                "{text} at {version}"
            );
        }
    }
}
