//! Fields, methods, constructors and initializers.

use super::*;

#[test]
fn members() {
    has_shapes(
        &[
            "class A { @B private int a, b[] = {1, {2,}, {}, {,}}, c @D [] = d; }",
            "class A { A() {} <T> A(T a) throws B, @C d.E {} }",
            "class A { public @B <T> @C int[] a(final T b, D... c) @E [] throws F {} void d(); }",
            "class A { void a(@B A<C> this, int d[]) {} A(A b.A.this) {} }",
            "class A { {} static {} ; }",
            "@interface A { int a() default 1; B[] c() default {@B, @B(1)}; int D = 1; }",
            "record A(int b) { A {} public A() {} static int c; int b() {} static {} }",
            "enum A { B { void c() {} }; int d; A() {} }",
        ],
        &expect![[r#"
            class A { @B private int a, b[] = {1, {2,}, {}, {,}}, c @D [] = d; }
              ClassDecl(class A ClassBody({ FieldDecl(Modifiers(Annotation(@ Name(B)) private) PrimitiveType(int) VariableDeclarator(a) , VariableDeclarator(b Dimension([ ]) = ArrayInitializer({ LiteralExpr(1) , ArrayInitializer({ LiteralExpr(2) , }) , ArrayInitializer({ }) , ArrayInitializer({ , }) })) , VariableDeclarator(c Dimension(Annotation(@ Name(D)) [ ]) = NameExpr(d)) ;) }))
            class A { A() {} <T> A(T a) throws B, @C d.E {} }
              ClassDecl(class A ClassBody({ ConstructorDecl(A Parameters(( )) Block({ })) ConstructorDecl(TypeParameters(< TypeParameter(T) >) A Parameters(( Parameter(ClassType(ClassTypePart(T)) a) )) ThrowsClause(throws ClassType(ClassTypePart(B)) , ClassType(ClassTypePart(Annotation(@ Name(C)) d) . ClassTypePart(E))) Block({ })) }))
            class A { public @B <T> @C int[] a(final T b, D... c) @E [] throws F {} void d(); }
              ClassDecl(class A ClassBody({ MethodDecl(Modifiers(public Annotation(@ Name(B))) TypeParameters(< TypeParameter(T) >) Annotation(@ Name(C)) ArrayType(PrimitiveType(int) Dimension([ ])) a Parameters(( Parameter(Modifiers(final) ClassType(ClassTypePart(T)) b) , Parameter(ClassType(ClassTypePart(D)) VariableArity(...) c) )) Dimension(Annotation(@ Name(E)) [ ]) ThrowsClause(throws ClassType(ClassTypePart(F))) Block({ })) MethodDecl(VoidType(void) d Parameters(( )) ;) }))
            class A { void a(@B A<C> this, int d[]) {} A(A b.A.this) {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( ReceiverParameter(Modifiers(Annotation(@ Name(B))) ClassType(ClassTypePart(A TypeArguments(< ClassType(ClassTypePart(C)) >))) this) , Parameter(PrimitiveType(int) d Dimension([ ])) )) Block({ })) ConstructorDecl(A Parameters(( ReceiverParameter(ClassType(ClassTypePart(A)) Name(b . A) . this) )) Block({ })) }))
            class A { {} static {} ; }
              ClassDecl(class A ClassBody({ Initializer(Block({ })) Initializer(Modifiers(static) Block({ })) ; }))
            @interface A { int a() default 1; B[] c() default {@B, @B(1)}; int D = 1; }
              AnnotationInterfaceDecl(@ interface A ClassBody({ MethodDecl(PrimitiveType(int) a Parameters(( )) DefaultValue(default LiteralExpr(1)) ;) MethodDecl(ArrayType(ClassType(ClassTypePart(B)) Dimension([ ])) c Parameters(( )) DefaultValue(default ElementArray({ Annotation(@ Name(B)) , Annotation(@ Name(B) AnnotationArguments(( LiteralExpr(1) ))) })) ;) FieldDecl(PrimitiveType(int) VariableDeclarator(D = LiteralExpr(1)) ;) }))
            record A(int b) { A {} public A() {} static int c; int b() {} static {} }
              RecordDecl(RecordKw:record A RecordHeader(( RecordComponent(PrimitiveType(int) b) )) ClassBody({ CompactConstructorDecl(A Block({ })) ConstructorDecl(Modifiers(public) A Parameters(( )) Block({ })) FieldDecl(Modifiers(static) PrimitiveType(int) VariableDeclarator(c) ;) MethodDecl(PrimitiveType(int) b Parameters(( )) Block({ })) Initializer(Modifiers(static) Block({ })) }))
            enum A { B { void c() {} }; int d; A() {} }
              EnumDecl(enum A EnumBody({ EnumConstant(B ClassBody({ MethodDecl(VoidType(void) c Parameters(( )) Block({ })) })) ; FieldDecl(PrimitiveType(int) VariableDeclarator(d) ;) ConstructorDecl(A Parameters(( )) Block({ })) }))
        "#]],
    );
}

#[test]
fn a_member_that_lacks_something() {
    has_shapes(
        &[
            "class A { int }",
            "class A { int; int b; }",
            "class A { int a }",
            "class A { int a, ; }",
            "class A { int a = ; }",
            "class A { int[] a = {1 2,, 3}; }",
            "class A { void a }",
            "class A { void a; }",
            "class A { void a() }",
            "class A { void a() int b; }",
            "class A { void a( {} }",
            "class A { void a(int) {} }",
            "class A { void a(int b,) {} }",
            "class A { void a() throws {} }",
            "class A { <T> }",
            "class A { <T> int a; }",
            "class A { int a() default; }",
            "interface A { int a, b = 1; }",
        ],
        &expect![[r#"
            class A { int }
              ClassDecl(class A ClassBody({ FieldDecl(PrimitiveType(int)) }))
              13..13: expected a name
            class A { int; int b; }
              ClassDecl(class A ClassBody({ FieldDecl(PrimitiveType(int) ;) FieldDecl(PrimitiveType(int) VariableDeclarator(b) ;) }))
              13..13: expected a name
            class A { int a }
              ClassDecl(class A ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(a)) }))
              15..15: expected `;`
            class A { int a, ; }
              ClassDecl(class A ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(a) , ;) }))
              16..16: expected a name
            class A { int a = ; }
              ClassDecl(class A ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(a =) ;) }))
              17..17: expected a value for the variable
            class A { int[] a = {1 2,, 3}; }
              ClassDecl(class A ClassBody({ FieldDecl(ArrayType(PrimitiveType(int) Dimension([ ])) VariableDeclarator(a = ArrayInitializer({ LiteralExpr(1) LiteralExpr(2) , , LiteralExpr(3) })) ;) }))
              22..22: expected `,`
              25..25: expected an expression
            class A { void a }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a) }))
              16..16: expected `(`
            class A { void a; }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a ;) }))
              16..16: expected `(`
            class A { void a() }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( ))) }))
              18..18: expected a body or `;`
            class A { void a() int b; }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( ))) FieldDecl(PrimitiveType(int) VariableDeclarator(b) ;) }))
              18..18: expected a body or `;`
            class A { void a( {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(() Block({ })) }))
              17..17: expected `)`
            class A { void a(int) {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( Parameter(PrimitiveType(int)) )) Block({ })) }))
              20..20: expected a name
            class A { void a(int b,) {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( Parameter(PrimitiveType(int) b) , )) Block({ })) }))
              23..23: expected a type
            class A { void a() throws {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) ThrowsClause(throws) Block({ })) }))
              25..25: expected a type
            class A { <T> }
              ClassDecl(class A ClassBody({ Error(TypeParameters(< TypeParameter(T) >)) }))
              13..13: expected a type
            class A { <T> int a; }
              ClassDecl(class A ClassBody({ MethodDecl(TypeParameters(< TypeParameter(T) >) PrimitiveType(int) a ;) }))
              19..19: expected `(`
            class A { int a() default; }
              ClassDecl(class A ClassBody({ MethodDecl(PrimitiveType(int) a Parameters(( )) DefaultValue(default) ;) }))
              25..25: expected a value
            interface A { int a, b = 1; }
              InterfaceDecl(interface A ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(a) , VariableDeclarator(b = LiteralExpr(1)) ;) }))
              19..19: expected `=`
        "#]],
    );
}

#[test]
fn a_member_that_has_too_much() {
    has_shapes(
        &[
            "class A { int a b; int c; }",
            "class A { int a() b() {} int c; }",
            "class A { void a()[] {} }",
            "class A { void a() throws B<C> {} }",
            "class A { int a() default 1 {} }",
            "class A { void a(int b = 1) {} }",
            "class A { void a() {} } }",
            "class A { a = 1; b.c(); int d; }",
            "class A { + int a; }",
        ],
        &expect![[r#"
            class A { int a b; int c; }
              ClassDecl(class A ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(a) Error(b) ;) FieldDecl(PrimitiveType(int) VariableDeclarator(c) ;) }))
              15..15: expected `;`
            class A { int a() b() {} int c; }
              ClassDecl(class A ClassBody({ MethodDecl(PrimitiveType(int) a Parameters(( )) Error(b ( )) Block({ })) FieldDecl(PrimitiveType(int) VariableDeclarator(c) ;) }))
              17..17: expected a body or `;`
            class A { void a()[] {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Error([ ]) Block({ })) }))
              18..18: expected a body or `;`
            class A { void a() throws B<C> {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) ThrowsClause(throws ClassType(ClassTypePart(B))) Error(< C >) Block({ })) }))
              27..27: expected a body or `;`
            class A { int a() default 1 {} }
              ClassDecl(class A ClassBody({ MethodDecl(PrimitiveType(int) a Parameters(( )) DefaultValue(default LiteralExpr(1)) Error({ })) }))
              27..27: expected `;`
            class A { void a(int b = 1) {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( Parameter(PrimitiveType(int) b) Error(= 1) )) Block({ })) }))
              23..24: expected `)`, found `=`
            class A { void a() {} } }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ })) }))
              Error(})
              24..25: expected a declaration, found `}`
            class A { a = 1; b.c(); int d; }
              ClassDecl(class A ClassBody({ FieldDecl(ClassType(ClassTypePart(a)) VariableDeclarator(= LiteralExpr(1)) ;) FieldDecl(ClassType(ClassTypePart(b) . ClassTypePart(c)) Error(( )) ;) FieldDecl(PrimitiveType(int) VariableDeclarator(d) ;) }))
              11..11: expected a name
              20..20: expected a name
            class A { + int a; }
              ClassDecl(class A ClassBody({ Error(+) FieldDecl(PrimitiveType(int) VariableDeclarator(a) ;) }))
              10..11: expected a declaration, found `+`
        "#]],
    );
}

#[test]
fn a_member_that_breaks_a_rule() {
    has_shapes(
        &[
            "class A { B() {} }",
            "class A { a(1); }",
            "interface A { A() {} }",
            "enum A { B { A() {} } }",
            "record A() { B {} }",
            "class A { A {} }",
            "record A() { int b; }",
            "record A() { {} }",
            "interface A { static {} }",
            "class A { public static {} }",
            "class A { @B {} }",
            "class A { final {} }",
            "class A { void a(static final int b) {} }",
            "class A { void a(int... b, int c) {} }",
            "class A { void a(int... b[]) {} }",
        ],
        &expect![[r#"
            class A { B() {} }
              ClassDecl(class A ClassBody({ ConstructorDecl(B Parameters(( )) Block({ })) }))
              10..11: a method needs a return type, and a constructor has the name of its class
            class A { a(1); }
              ClassDecl(class A ClassBody({ ConstructorDecl(a Parameters(( Error(1) )) ;) }))
              10..11: a method needs a return type, and a constructor has the name of its class
              12..13: expected a type, found a number
            interface A { A() {} }
              InterfaceDecl(interface A ClassBody({ ConstructorDecl(A Parameters(( )) Block({ })) }))
              14..15: a method needs a return type, and a constructor has the name of its class
            enum A { B { A() {} } }
              EnumDecl(enum A EnumBody({ EnumConstant(B ClassBody({ ConstructorDecl(A Parameters(( )) Block({ })) })) }))
              13..14: a method needs a return type, and a constructor has the name of its class
            record A() { B {} }
              RecordDecl(RecordKw:record A RecordHeader(( )) ClassBody({ CompactConstructorDecl(B Block({ })) }))
              13..14: a method needs a return type, and a constructor has the name of its class
            class A { A {} }
              ClassDecl(class A ClassBody({ FieldDecl(ClassType(ClassTypePart(A)) Error({ })) }))
              11..11: expected a name
            record A() { int b; }
              RecordDecl(RecordKw:record A RecordHeader(( )) ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(b) ;) }))
              17..18: a field declared in a record must be static
            record A() { {} }
              RecordDecl(RecordKw:record A RecordHeader(( )) ClassBody({ Initializer(Block({ })) }))
              13..14: a record can only have static initializers
            interface A { static {} }
              InterfaceDecl(interface A ClassBody({ Initializer(Modifiers(static) Block({ })) }))
              21..22: an interface cannot have an initializer
            class A { public static {} }
              ClassDecl(class A ClassBody({ Initializer(Modifiers(public static) Block({ })) }))
              24..25: an initializer has no modifier but `static`
            class A { @B {} }
              ClassDecl(class A ClassBody({ Initializer(Modifiers(Annotation(@ Name(B))) Block({ })) }))
              13..14: an initializer has no modifier but `static`
            class A { final {} }
              ClassDecl(class A ClassBody({ Initializer(Modifiers(final) Block({ })) }))
              16..17: an initializer has no modifier but `static`
            class A { void a(static final int b) {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( Parameter(Modifiers(static final) PrimitiveType(int) b) )) Block({ })) }))
              17..23: a parameter has no modifier but `final`
            class A { void a(int... b, int c) {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( Parameter(PrimitiveType(int) VariableArity(...) b) , Parameter(PrimitiveType(int) c) )) Block({ })) }))
              20..23: only the last one can have a `...`
            class A { void a(int... b[]) {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( Parameter(PrimitiveType(int) VariableArity(...) b Dimension([ ])) )) Block({ })) }))
              25..26: a parameter with a `...` cannot have brackets after its name
        "#]],
    );
}

#[test]
fn a_receiver_that_is_wrong() {
    has_shapes(
        &[
            "class A { void a(int b, A this) {} }",
            "class A { void a(A this[]) {} }",
            "class A { void a(A... this) {} }",
            "class A { void a(A b.c) {} }",
            "class A { void a(int d, A b.c) {} }",
            "class A { void a(A b.this.c.this) {} }",
        ],
        &expect![[r#"
            class A { void a(int b, A this) {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( Parameter(PrimitiveType(int) b) , Parameter(ClassType(ClassTypePart(A)) Error(this)) )) Block({ })) }))
              26..30: `this` can only be the first parameter of a method
            class A { void a(A this[]) {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( ReceiverParameter(ClassType(ClassTypePart(A)) this Error(Dimension([ ]))) )) Block({ })) }))
              23..24: `this` cannot be an array as a parameter
            class A { void a(A... this) {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( Parameter(ClassType(ClassTypePart(A)) VariableArity(...) Error(this)) )) Block({ })) }))
              18..21: `this` cannot be an array as a parameter
            class A { void a(A b.c) {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( Parameter(ClassType(ClassTypePart(A)) Error(b . c)) )) Block({ })) }))
              19..20: a parameter with a `.` in its name must end in `this`
            class A { void a(int d, A b.c) {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( Parameter(PrimitiveType(int) d) , Parameter(ClassType(ClassTypePart(A)) Error(b . c)) )) Block({ })) }))
              26..27: a parameter with a `.` in its name must end in `this`
            class A { void a(A b.this.c.this) {} }
              ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( Parameter(ClassType(ClassTypePart(A)) Error(b . this . c . this)) )) Block({ })) }))
              19..20: a parameter with a `.` in its name must end in `this`
        "#]],
    );
}

#[test]
fn a_constructor_has_the_name_of_its_class_however_it_is_written() {
    // The first letter of one of them is an escape.
    let text = ["class A { ", "\\", "u0041() {} }"].concat();
    for version in JavaVersion::all() {
        assert_eq!(errors(&text, version), "", "{version}");
        assert_eq!(errors("class A { class B { B() {} } A() {} }", version), "");
    }
}

/// A `record` that is the type of a method, up to Java 15.
#[test]
fn a_method_whose_type_is_a_class_named_record() {
    let shape_at = |text, version| {
        let tree = parsed(text, version).tree;
        shape(SyntaxElement::Node(tree.root().children().next().unwrap()))
    };
    let text = "class A { record a(int b) {} }";
    for version in JavaVersion::all() {
        let is_method = shape_at(text, version).contains("MethodDecl(");
        // That of Java 14 reads a record here, and refuses it.
        let older = version < JavaVersion::JAVA_16 && version != JavaVersion::JAVA_14;
        assert_eq!(is_method, older, "{version}");
        let is_right = version != JavaVersion::JAVA_14;
        assert_eq!(errors(text, version).is_empty(), is_right, "{version}");
    }
    expect!["ClassDecl(class A ClassBody({ MethodDecl(ClassType(ClassTypePart(record)) a Parameters(( Parameter(PrimitiveType(int) b) )) Block({ })) }))"].assert_eq(&shape_at(text, JavaVersion::JAVA_15));
    expect!["ClassDecl(class A ClassBody({ RecordDecl(RecordKw:record a RecordHeader(( RecordComponent(PrimitiveType(int) b) )) ClassBody({ })) }))"].assert_eq(&shape_at(text, JavaVersion::JAVA_16));
    // It cannot be a method, so the error says what it is.
    expect![[r#"
        10..16: a record needs Java 16
    "#]]
    .assert_eq(&errors(
        "class A { record a(int b) implements C {} }",
        JavaVersion::JAVA_11,
    ));
    for text in [
        "class A { record a; }",
        "class A { record[] a() {} }",
        "class A { record a() throws B {} }",
        "class record { record() {} }",
        "interface A { record a(); }",
    ] {
        assert_eq!(errors(text, JavaVersion::JAVA_15), "", "{text}");
        assert_ne!(errors(text, JavaVersion::JAVA_16), "", "{text}");
    }
}

#[test]
fn a_word_that_no_type_can_have_as_its_name() {
    for (word, first) in [
        ("var", JavaVersion::JAVA_10),
        ("yield", JavaVersion::JAVA_14),
        ("record", JavaVersion::JAVA_16),
        ("sealed", JavaVersion::JAVA_17),
        ("permits", JavaVersion::JAVA_17),
        ("_", JavaVersion::JAVA_9),
    ] {
        for text in [
            "class A { $ a; }",
            "class A { $[] a() {} }",
            "class A { void a($ b) {} }",
        ] {
            is_refused_from(&text.replace('$', word), first);
        }
        if word != "_" {
            for text in [
                "class A { int $; void $() {} }",
                "class A { $<B> a; $.B c; }",
                "class A { void a() throws $ {} }",
            ] {
                let text = text.replace('$', word);
                assert_eq!(errors(&text, JavaVersion::NEWEST), "", "{text}");
            }
        }
    }
    // Before brackets with an annotation it is taken for longer, in a field with one name.
    is_refused_from("class A { yield @B [] a; }", JavaVersion::JAVA_17);
    is_refused_from("class A { yield @B [] a, b; }", JavaVersion::JAVA_14);
    is_refused_from("class A { var @B [] a, b; }", JavaVersion::JAVA_10);
    is_refused_from("class A { var @B [] a[]; }", JavaVersion::JAVA_10);
    is_refused_from("class A { yield @B [] a @C []; }", JavaVersion::JAVA_17);
    for text in [
        "class A { void a(sealed @B ... b) {} }",
        "class A { sealed sealed; }",
    ] {
        for version in JavaVersion::all() {
            let is_right = errors(text, version).is_empty();
            assert_eq!(
                is_right,
                version < JavaVersion::JAVA_15,
                "{text} at {version}"
            );
        }
    }
    for text in [
        "class A { var @B [] a; }",
        "class A { var @B [] a @C []; }",
        "class A { yield @B [] a() {} }",
        "class A { void a(record @B [] b) {} }",
    ] {
        assert_eq!(errors(text, JavaVersion::NEWEST), "", "{text}");
    }
}

#[test]
fn an_underscore_as_the_name_of_a_member_or_a_parameter() {
    for text in [
        "class A { int _; }",
        "class A { int _ = 1; }",
        "class A { void _() {} }",
        "class A { void a(int _) {} }",
        "class A { void a(A _.this) {} }",
    ] {
        is_refused_from(text, JavaVersion::JAVA_9);
    }
}

#[test]
fn a_static_member_of_an_inner_class() {
    let reports = |text| errors(text, JavaVersion::JAVA_15);
    for text in [
        "class A { class B { static int c; } }",
        "class A { class B { static int c = 1; } }",
        "class A { class B { static final int c = 1, d; } }",
        "class A { class B { static {} } }",
        "class A { class B { static void c() {} } }",
        "class A { class B { static class C {} } }",
        "class A { class B { enum C {} } }",
        "class A { class B { interface C {} } }",
        "class A { class B { @interface C {} } }",
        "class A { class B { class C { static int d; } } }",
        "class A { enum B { C { static int d; } } }",
    ] {
        let found = reports(text);
        assert!(
            found.ends_with(": a static member of an inner class needs Java 16\n"),
            "{text}: {found}"
        );
    }
    for text in [
        // Whether it is a constant takes names to say.
        "class A { class B { static final int c = 1, d = e; } }",
        "class A { static class B { static int c; } }",
        "class A { interface B { class C { static int d; } } }",
        "class A { enum B { C; static int d; } }",
        "interface A { class B { static int c; } }",
        "@interface A { class B { static int c; } }",
        "class A { class B { static class C { static int d; } } }",
        "class A { static int b; static {} static void c() {} static class D {} enum E {} }",
    ] {
        let expected = usize::from(text.contains("B { static class"));
        assert_eq!(reports(text).lines().count(), expected, "{text}");
        assert_eq!(errors(text, JavaVersion::JAVA_16), "", "{text}");
    }
}
