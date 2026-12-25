//! Declarations of classes and interfaces.

use super::*;

#[test]
fn declarations_of_types() {
    has_shapes(
        &[
            "@A public class B<@C T extends D & e.F<G>, U> extends H<U>[] implements I, J {}",
            "interface A<T> extends B, C { interface D {} ; }",
            "enum A implements B { @C D, E(1, f), G() {}, H { class I {} } ; ; class J {} }",
            "enum A {} enum B { , } enum C { ; } enum D { E, }",
            "record A<T>(@B int c, D[] d, E @F [] @G ... h) implements I { class J {} }",
            "public @interface A { @B @interface C {} }",
            "; class A {} ; ;",
        ],
        &expect![[r#"
            @A public class B<@C T extends D & e.F<G>, U> extends H<U>[] implements I, J {}
              ClassDecl(Modifiers(Annotation(@ Name(A)) public) class B TypeParameters(< TypeParameter(Annotation(@ Name(C)) T TypeBound(extends ClassType(ClassTypePart(D)) & ClassType(ClassTypePart(e) . ClassTypePart(F TypeArguments(< ClassType(ClassTypePart(G)) >))))) , TypeParameter(U) >) ExtendsClause(extends ArrayType(ClassType(ClassTypePart(H TypeArguments(< ClassType(ClassTypePart(U)) >))) Dimension([ ]))) ImplementsClause(implements ClassType(ClassTypePart(I)) , ClassType(ClassTypePart(J))) ClassBody({ }))
            interface A<T> extends B, C { interface D {} ; }
              InterfaceDecl(interface A TypeParameters(< TypeParameter(T) >) ExtendsClause(extends ClassType(ClassTypePart(B)) , ClassType(ClassTypePart(C))) ClassBody({ InterfaceDecl(interface D ClassBody({ })) ; }))
            enum A implements B { @C D, E(1, f), G() {}, H { class I {} } ; ; class J {} }
              EnumDecl(enum A ImplementsClause(implements ClassType(ClassTypePart(B))) EnumBody({ EnumConstant(Modifiers(Annotation(@ Name(C))) D) , EnumConstant(E Arguments(( LiteralExpr(1) , NameExpr(f) ))) , EnumConstant(G Arguments(( )) ClassBody({ })) , EnumConstant(H ClassBody({ ClassDecl(class I ClassBody({ })) })) ; ; ClassDecl(class J ClassBody({ })) }))
            enum A {} enum B { , } enum C { ; } enum D { E, }
              EnumDecl(enum A EnumBody({ }))
              EnumDecl(enum B EnumBody({ , }))
              EnumDecl(enum C EnumBody({ ; }))
              EnumDecl(enum D EnumBody({ EnumConstant(E) , }))
            record A<T>(@B int c, D[] d, E @F [] @G ... h) implements I { class J {} }
              RecordDecl(RecordKw:record A TypeParameters(< TypeParameter(T) >) RecordHeader(( RecordComponent(Modifiers(Annotation(@ Name(B))) PrimitiveType(int) c) , RecordComponent(ArrayType(ClassType(ClassTypePart(D)) Dimension([ ])) d) , RecordComponent(ArrayType(ClassType(ClassTypePart(E)) Dimension(Annotation(@ Name(F)) [ ])) VariableArity(Annotation(@ Name(G)) ...) h) )) ImplementsClause(implements ClassType(ClassTypePart(I))) ClassBody({ ClassDecl(class J ClassBody({ })) }))
            public @interface A { @B @interface C {} }
              AnnotationInterfaceDecl(Modifiers(public) @ interface A ClassBody({ AnnotationInterfaceDecl(Modifiers(Annotation(@ Name(B))) @ interface C ClassBody({ })) }))
            ; class A {} ; ;
              ClassDecl(class A ClassBody({ }))
        "#]],
    );
}

#[test]
fn sealed_classes() {
    has_shapes(
        &[
            "sealed class A permits B, c.D {} non-sealed class B extends A {}",
            "@A sealed @B interface C extends D permits E {}",
            "public non-sealed @interface A {}",
            "sealed @A enum B {}",
            "class A { sealed @B record C() {} }",
            "sealed @A @interface B permits C {}",
            // Neither is a modifier here.
            "sealed A {}",
            "sealed @interface A {}",
            "sealed record A() {}",
            "non-sealed record A() {}",
            "non -sealed class A {}",
            "sealed native class A {}",
        ],
        &expect![[r#"
            sealed class A permits B, c.D {} non-sealed class B extends A {}
              ClassDecl(Modifiers(SealedKw:sealed) class A PermitsClause(PermitsKw:permits Name(B) , Name(c . D)) ClassBody({ }))
              ClassDecl(Modifiers(NonSealedKw:non NonSealedKw:- NonSealedKw:sealed) class B ExtendsClause(extends ClassType(ClassTypePart(A))) ClassBody({ }))
            @A sealed @B interface C extends D permits E {}
              InterfaceDecl(Modifiers(Annotation(@ Name(A)) SealedKw:sealed Annotation(@ Name(B))) interface C ExtendsClause(extends ClassType(ClassTypePart(D))) PermitsClause(PermitsKw:permits Name(E)) ClassBody({ }))
            public non-sealed @interface A {}
              AnnotationInterfaceDecl(Modifiers(public NonSealedKw:non NonSealedKw:- NonSealedKw:sealed) @ interface A ClassBody({ }))
            sealed @A enum B {}
              EnumDecl(Modifiers(SealedKw:sealed Annotation(@ Name(A))) enum B EnumBody({ }))
            class A { sealed @B record C() {} }
              ClassDecl(class A ClassBody({ RecordDecl(Modifiers(SealedKw:sealed Annotation(@ Name(B))) RecordKw:record C RecordHeader(( )) ClassBody({ })) }))
            sealed @A @interface B permits C {}
              AnnotationInterfaceDecl(Modifiers(SealedKw:sealed Annotation(@ Name(A))) @ interface B PermitsClause(PermitsKw:permits Name(C)) ClassBody({ }))
            sealed A {}
              FieldDecl(ClassType(ClassTypePart(sealed)) VariableDeclarator(A) Error({ }))
              0..6: `sealed` cannot be the name of a type
              8..8: expected `;`
            sealed @interface A {}
              Error(sealed)
              AnnotationInterfaceDecl(@ interface A ClassBody({ }))
              0..6: expected a declaration, found a name
            sealed record A() {}
              FieldDecl(ClassType(ClassTypePart(sealed)) VariableDeclarator(record) Error(A ( ) { }))
              0..6: `sealed` cannot be the name of a type
              13..13: expected `;`
            non-sealed record A() {}
              Error(non - sealed record A ( ) { })
              0..3: expected a declaration, found a name
            non -sealed class A {}
              Error(non - sealed)
              ClassDecl(class A ClassBody({ }))
              0..3: expected a declaration, found a name
            sealed native class A {}
              Error(sealed)
              ClassDecl(Modifiers(native) class A ClassBody({ }))
              0..6: expected a declaration, found a name
        "#]],
    );
}

#[test]
fn a_header_that_lacks_something() {
    has_shapes(
        &[
            "class {}",
            "class A",
            "class A { class B }",
            "class A { class B class C {} }",
            "class A<> {}",
            "class A<T,> {}",
            "class A<T extends> {}",
            "class A<T> > {}",
            "class A extends {}",
            "class A implements B, {}",
            "sealed class A permits {}",
            "record A {}",
            "record A(int) {}",
            "record A(int b,) {}",
            "record A(,) {}",
            "@interface",
        ],
        &expect![[r#"
            class {}
              ClassDecl(class ClassBody({ }))
              5..5: expected a name
            class A
              ClassDecl(class A)
              7..7: expected `{`
            class A { class B }
              ClassDecl(class A ClassBody({ ClassDecl(class B) }))
              17..17: expected `{`
            class A { class B class C {} }
              ClassDecl(class A ClassBody({ ClassDecl(class B) ClassDecl(class C ClassBody({ })) }))
              17..17: expected `{`
            class A<> {}
              ClassDecl(class A TypeParameters(< >) ClassBody({ }))
              8..8: expected a name
            class A<T,> {}
              ClassDecl(class A TypeParameters(< TypeParameter(T) , >) ClassBody({ }))
              10..10: expected a name
            class A<T extends> {}
              ClassDecl(class A TypeParameters(< TypeParameter(T TypeBound(extends)) >) ClassBody({ }))
              17..17: expected a type
            class A<T> > {}
              ClassDecl(class A TypeParameters(< TypeParameter(T) >) Error(>) ClassBody({ }))
              11..12: expected `{`, found `>`
            class A extends {}
              ClassDecl(class A ExtendsClause(extends) ClassBody({ }))
              15..15: expected a type
            class A implements B, {}
              ClassDecl(class A ImplementsClause(implements ClassType(ClassTypePart(B)) ,) ClassBody({ }))
              21..21: expected a type
            sealed class A permits {}
              ClassDecl(Modifiers(SealedKw:sealed) class A PermitsClause(PermitsKw:permits) ClassBody({ }))
              22..22: expected a name
            record A {}
              RecordDecl(RecordKw:record A ClassBody({ }))
              8..8: expected `(`
            record A(int) {}
              RecordDecl(RecordKw:record A RecordHeader(( RecordComponent(PrimitiveType(int)) )) ClassBody({ }))
              12..12: expected a name
            record A(int b,) {}
              RecordDecl(RecordKw:record A RecordHeader(( RecordComponent(PrimitiveType(int) b) , )) ClassBody({ }))
              15..15: expected a type
            record A(,) {}
              RecordDecl(RecordKw:record A RecordHeader(( , )) ClassBody({ }))
              9..9: expected a type
              10..10: expected a type
            @interface
              AnnotationInterfaceDecl(@ interface)
              10..10: expected a name
        "#]],
    );
}

#[test]
fn a_header_that_has_too_much() {
    has_shapes(
        &[
            "class A extends B, C {}",
            "class A implements B extends C {}",
            "class A permits B {}",
            "sealed class A permits B<C> {}",
            "sealed class A permits B implements C {}",
            "interface A implements B {}",
            "@interface A implements B {}",
            "enum A<T> {}",
            "enum A extends B {}",
            "record A() extends B {}",
            "class A(int b) {}",
            "class A[] {}",
            "class a.b {}",
            "public public class A {}",
            "record A(final int b) {}",
            "record A(int b[]) {}",
            "record A(int... b, int c) {}",
            "record A(void @B ... c) {}",
            "record A(A b.c, A this) {}",
            "record A(int b = 1) {}",
        ],
        &expect![[r#"
            class A extends B, C {}
              ClassDecl(class A ExtendsClause(extends ClassType(ClassTypePart(B))) Error(, C) ClassBody({ }))
              17..18: expected `{`, found `,`
            class A implements B extends C {}
              ClassDecl(class A ImplementsClause(implements ClassType(ClassTypePart(B))) Error(extends C) ClassBody({ }))
              21..28: expected `{`, found `extends`
            class A permits B {}
              ClassDecl(class A PermitsClause(PermitsKw:permits Name(B)) ClassBody({ }))
              8..15: only a sealed class or interface has `permits`
            sealed class A permits B<C> {}
              ClassDecl(Modifiers(SealedKw:sealed) class A PermitsClause(PermitsKw:permits Name(B)) Error(< C >) ClassBody({ }))
              24..25: expected `{`, found `<`
            sealed class A permits B implements C {}
              ClassDecl(Modifiers(SealedKw:sealed) class A PermitsClause(PermitsKw:permits Name(B)) Error(implements C) ClassBody({ }))
              25..35: expected `{`, found `implements`
            interface A implements B {}
              InterfaceDecl(interface A Error(implements B) ClassBody({ }))
              12..22: expected `{`, found `implements`
            @interface A implements B {}
              AnnotationInterfaceDecl(@ interface A Error(implements B) ClassBody({ }))
              13..23: expected `{`, found `implements`
            enum A<T> {}
              EnumDecl(enum A Error(< T >) EnumBody({ }))
              6..7: expected `{`, found `<`
            enum A extends B {}
              EnumDecl(enum A Error(extends B) EnumBody({ }))
              7..14: expected `{`, found `extends`
            record A() extends B {}
              RecordDecl(RecordKw:record A RecordHeader(( )) Error(extends B) ClassBody({ }))
              11..18: expected `{`, found `extends`
            class A(int b) {}
              ClassDecl(class A Error(( int b )) ClassBody({ }))
              7..8: expected `{`, found `(`
            class A[] {}
              ClassDecl(class A Error([ ]) ClassBody({ }))
              7..8: expected `{`, found `[`
            class a.b {}
              ClassDecl(class a Error(. b) ClassBody({ }))
              7..8: expected `{`, found `.`
            public public class A {}
              ClassDecl(Modifiers(public public) class A ClassBody({ }))
              7..13: this modifier is there twice
            record A(final int b) {}
              RecordDecl(RecordKw:record A RecordHeader(( RecordComponent(Modifiers(final) PrimitiveType(int) b) )) ClassBody({ }))
              9..14: a component of a record has no modifiers
            record A(int b[]) {}
              RecordDecl(RecordKw:record A RecordHeader(( RecordComponent(PrimitiveType(int) b) Error([ ]) )) ClassBody({ }))
              14..15: expected `)`, found `[`
            record A(int... b, int c) {}
              RecordDecl(RecordKw:record A RecordHeader(( RecordComponent(PrimitiveType(int) VariableArity(...) b) , RecordComponent(PrimitiveType(int) c) )) ClassBody({ }))
              12..15: only the last one can have a `...`
            record A(void @B ... c) {}
              RecordDecl(RecordKw:record A RecordHeader(( RecordComponent(VoidType(void)) RecordComponent(Modifiers(Annotation(@ Name(B))) VariableArity(...) c) )) ClassBody({ }))
              13..13: expected a name
              16..16: expected a type
            record A(A b.c, A this) {}
              RecordDecl(RecordKw:record A RecordHeader(( RecordComponent(ClassType(ClassTypePart(A)) Error(b . c)) , RecordComponent(ClassType(ClassTypePart(A)) Error(this)) )) ClassBody({ }))
              11..12: a parameter with a `.` in its name must end in `this`
              18..22: `this` can only be the first parameter of a method
            record A(int b = 1) {}
              RecordDecl(RecordKw:record A RecordHeader(( RecordComponent(PrimitiveType(int) b) Error(= 1) )) ClassBody({ }))
              15..16: expected `)`, found `=`
        "#]],
    );
}

#[test]
fn a_body_that_is_wrong() {
    has_shapes(
        &[
            "class A {",
            "class A {} }",
            "class A { + }",
            "class A { + class B {} ) ; class C {} }",
            "class A { public }",
            "class A { @B }",
            "class A { public ; }",
            "enum A { B C }",
            "enum A { B, , C }",
            "enum A { , B }",
            "enum A { , , }",
            "enum A { B; C }",
            "enum A { @B }",
            "enum A { public B }",
            "enum A { class B {} }",
            "enum A { B(1,) }",
            "enum A { B(1 2) }",
            "enum A { B(, 1 }",
        ],
        &expect![[r#"
            class A {
              ClassDecl(class A ClassBody({))
              9..9: expected `}`
            class A {} }
              ClassDecl(class A ClassBody({ }))
              Error(})
              11..12: expected a declaration, found `}`
            class A { + }
              ClassDecl(class A ClassBody({ Error(+) }))
              10..11: expected a declaration, found `+`
            class A { + class B {} ) ; class C {} }
              ClassDecl(class A ClassBody({ Error(+) ClassDecl(class B ClassBody({ })) Error() ;) ClassDecl(class C ClassBody({ })) }))
              10..11: expected a declaration, found `+`
              23..24: expected a declaration, found `)`
            class A { public }
              ClassDecl(class A ClassBody({ Error(Modifiers(public)) }))
              16..16: expected a declaration
            class A { @B }
              ClassDecl(class A ClassBody({ Error(Modifiers(Annotation(@ Name(B)))) }))
              12..12: expected a declaration
            class A { public ; }
              ClassDecl(class A ClassBody({ Error(Modifiers(public)) ; }))
              16..16: expected a declaration
            enum A { B C }
              EnumDecl(enum A EnumBody({ EnumConstant(B) EnumConstant(C) }))
              10..10: expected `,`
            enum A { B, , C }
              EnumDecl(enum A EnumBody({ EnumConstant(B) , , EnumConstant(C) }))
              11..11: expected a constant of the enum
            enum A { , B }
              EnumDecl(enum A EnumBody({ , EnumConstant(B) }))
              8..8: expected a constant of the enum
            enum A { , , }
              EnumDecl(enum A EnumBody({ , , }))
              8..8: expected a constant of the enum
              10..10: expected a constant of the enum
            enum A { B; C }
              EnumDecl(enum A EnumBody({ EnumConstant(B) ; FieldDecl(ClassType(ClassTypePart(C))) }))
              13..13: expected a name
            enum A { @B }
              EnumDecl(enum A EnumBody({ EnumConstant(Modifiers(Annotation(@ Name(B)))) }))
              11..11: expected a name
            enum A { public B }
              EnumDecl(enum A EnumBody({ FieldDecl(Modifiers(public) ClassType(ClassTypePart(B))) }))
              8..8: expected `;`
              17..17: expected a name
            enum A { class B {} }
              EnumDecl(enum A EnumBody({ ClassDecl(class B ClassBody({ })) }))
              8..8: expected `;`
            enum A { B(1,) }
              EnumDecl(enum A EnumBody({ EnumConstant(B Arguments(( LiteralExpr(1) , ))) }))
              13..13: expected an expression
            enum A { B(1 2) }
              EnumDecl(enum A EnumBody({ EnumConstant(B Arguments(( LiteralExpr(1) LiteralExpr(2) ))) }))
              12..12: expected `,`
            enum A { B(, 1 }
              EnumDecl(enum A EnumBody({ EnumConstant(B Arguments(( , LiteralExpr(1))) }))
              11..11: expected an expression
              14..14: expected `)`
        "#]],
    );
}

#[test]
fn a_file_with_a_declaration_out_of_place() {
    has_shapes(
        &[
            "class A {} import b.C;",
            "class A {} package b;",
            "@A import b.C;",
            "public",
            "public;",
            "@A",
            "@A @B(c) public",
            "import a.B; @A",
            "class A {} @B",
        ],
        &expect![[r#"
            class A {} import b.C;
              ClassDecl(class A ClassBody({ }))
              ImportDecl(import Name(b . C) ;)
              11..17: an import cannot come after a declaration
            class A {} package b;
              ClassDecl(class A ClassBody({ }))
              Error(package b ;)
              11..18: expected a declaration, found `package`
            @A import b.C;
              Error(Modifiers(Annotation(@ Name(A))))
              ImportDecl(import Name(b . C) ;)
              2..2: expected a declaration
            public
              Error(Modifiers(public))
              6..6: expected a declaration
            public;
              Error(Modifiers(public))
              6..6: expected a declaration
            @A
              Error(Modifiers(Annotation(@ Name(A))))
              0..1: a file cannot hold modifiers and nothing that they belong to
            @A @B(c) public
              Error(Modifiers(Annotation(@ Name(A)) Annotation(@ Name(B) AnnotationArguments(( NameExpr(c) ))) public))
              0..1: a file cannot hold modifiers and nothing that they belong to
            import a.B; @A
              ImportDecl(import Name(a . B) ;)
              Error(Modifiers(Annotation(@ Name(A))))
              14..14: expected a declaration
            class A {} @B
              ClassDecl(class A ClassBody({ }))
              Error(Modifiers(Annotation(@ Name(B))))
              13..13: expected a declaration
        "#]],
    );
}

/// The names that a version took from classes, and from the parameters of a type.
#[test]
fn a_word_that_no_class_can_have_as_its_name() {
    for (word, first) in [
        ("var", JavaVersion::JAVA_10),
        ("yield", JavaVersion::JAVA_14),
        ("record", JavaVersion::JAVA_16),
        ("sealed", JavaVersion::JAVA_17),
        ("permits", JavaVersion::JAVA_17),
        ("_", JavaVersion::JAVA_9),
    ] {
        for text in ["class A<$> {}", "class $ {}", "enum $ {}", "interface $ {}"] {
            is_refused_from(&text.replace('$', word), first);
        }
        // A constant of an enum is no type.
        if word != "_" {
            let constant = format!("enum A {{ {word} }}");
            assert_eq!(errors(&constant, JavaVersion::NEWEST), "");
        }
    }
    for text in ["class when {}", "class module {}", "class A<with> {}"] {
        assert_eq!(errors(text, JavaVersion::NEWEST), "", "{text}");
    }
}

#[test]
fn a_semicolon_before_a_declaration_is_none_before_an_import() {
    for version in JavaVersion::all() {
        assert_eq!(errors("import a.B; ; class C {} ;", version), "");
    }
    is_refused_from(
        "import a.B; ; import c.D; ; class E {}",
        JavaVersion::JAVA_21,
    );
}

#[test]
fn a_sealed_class_is_reported_once_in_a_file() {
    let text = "sealed class A permits B {} non-sealed class B extends A {}";
    for version in JavaVersion::all() {
        let expected = usize::from(version < JavaVersion::JAVA_17);
        assert_eq!(parsed(text, version).errors.len(), expected, "{version}");
    }
}
