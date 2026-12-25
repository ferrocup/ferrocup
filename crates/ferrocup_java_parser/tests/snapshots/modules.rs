//! Module declarations (JLS 7.7), and fields and methods outside every class (JLS 7.3).

use expect_test::expect;

use super::shapes;

#[test]
fn a_module_and_its_directives() {
    let all = shapes(&[
        "module a { }",
        "package a; import b.c; @A open module d.e { }",
        "module a { requires b; requires transitive static c.d; requires transitive; requires transitive transitive.e; }",
        "module a { exports b; exports b.c to d, e.f; opens to to to; }",
        "module a { uses b.C; provides b.C with d.E, F; }",
        "class module { } class open { }",
    ]);
    expect![[r#"
        module a { }
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({ })))
        package a; import b.c; @A open module d.e { }
          CompilationUnit(PackageDecl(package Name(a) ;) ImportDecl(import Name(b . c) ;) ModuleDecl(Modifiers(Annotation(@ Name(A))) OpenKw:open ModuleKw:module Name(d . e) ModuleBody({ })))
        module a { requires b; requires transitive static c.d; requires transitive; requires transitive transitive.e; }
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({ RequiresDirective(RequiresKw:requires Name(b) ;) RequiresDirective(RequiresKw:requires TransitiveKw:transitive static Name(c . d) ;) RequiresDirective(RequiresKw:requires Name(transitive) ;) RequiresDirective(RequiresKw:requires TransitiveKw:transitive Name(transitive . e) ;) })))
        module a { exports b; exports b.c to d, e.f; opens to to to; }
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({ ExportsDirective(ExportsKw:exports Name(b) ;) ExportsDirective(ExportsKw:exports Name(b . c) ToClause(ToKw:to Name(d) , Name(e . f)) ;) OpensDirective(OpensKw:opens Name(to) ToClause(ToKw:to Name(to)) ;) })))
        module a { uses b.C; provides b.C with d.E, F; }
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({ UsesDirective(UsesKw:uses Name(b . C) ;) ProvidesDirective(ProvidesKw:provides Name(b . C) WithClause(WithKw:with Name(d . E) , Name(F)) ;) })))
        class module { } class open { }
          CompilationUnit(ClassDecl(class module ClassBody({ })) ClassDecl(class open ClassBody({ })))
    "#]].assert_eq(&all);
}

#[test]
fn a_module_that_is_wrong() {
    let all = shapes(&[
        "module { }",
        "open a { }",
        "module a;",
        "module a {",
        "public module a { }",
        "; module a { }",
        "final module.b a;",
        "; open a() { }",
        "class A { } open module a { } class B { }",
        "module a { } class B { } ;",
        "module a { requires transitive transitive b; }",
        "module a { requires; }",
        "module a { exports b to; }",
        "module a { exports b, c; }",
        "module a { provides b; }",
        "module a { ; int b; class C { ; } requires d; }",
        "module a { b; uses c }",
        "module a._ { requires _; }",
        "module a { exports b.*; }",
    ]);
    expect![[r#"
        module { }
          CompilationUnit(ModuleDecl(ModuleKw:module ModuleBody({ })))
          6..6: expected a name
        open a { }
          CompilationUnit(ModuleDecl(OpenKw:open Name(a) ModuleBody({ })))
          4..4: expected `module`
        module a;
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a)) ;)
          8..8: expected `{`
        module a {
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({)))
          10..10: expected `}`
        public module a { }
          CompilationUnit(ModuleDecl(Modifiers(public) ModuleKw:module Name(a) ModuleBody({ })))
          0..6: a module has no modifier but `open`
        ; module a { }
          CompilationUnit(; ModuleDecl(ModuleKw:module Name(a) ModuleBody({ })))
          2..8: a module declaration must be the only declaration of its file
        final module.b a;
          CompilationUnit(ModuleDecl(Modifiers(final) ModuleKw:module Error(. b a)) ;)
          0..5: a module has no modifier but `open`
          12..12: expected a name
        ; open a() { }
          CompilationUnit(; ModuleDecl(OpenKw:open Name(a) Error(( )) ModuleBody({ })))
          2..6: a module declaration must be the only declaration of its file
          6..6: expected `module`
          8..9: expected `{`, found `(`
        class A { } open module a { } class B { }
          CompilationUnit(ClassDecl(class A ClassBody({ })) ModuleDecl(OpenKw:open ModuleKw:module Name(a) ModuleBody({ })) ClassDecl(class B ClassBody({ })))
          12..16: a module declaration must be the only declaration of its file
        module a { } class B { } ;
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({ })) ClassDecl(class B ClassBody({ })) ;)
          13..18: a module declaration must be the only declaration of its file
        module a { requires transitive transitive b; }
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({ RequiresDirective(RequiresKw:requires TransitiveKw:transitive TransitiveKw:transitive Name(b) ;) })))
          31..41: this modifier is there twice
        module a { requires; }
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({ RequiresDirective(RequiresKw:requires ;) })))
          19..19: expected a name
        module a { exports b to; }
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({ ExportsDirective(ExportsKw:exports Name(b) ToClause(ToKw:to) ;) })))
          23..23: expected a name
        module a { exports b, c; }
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({ ExportsDirective(ExportsKw:exports Name(b) Error(, c) ;) })))
          20..20: expected `;`
        module a { provides b; }
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({ ProvidesDirective(ProvidesKw:provides Name(b) ;) })))
          21..21: expected `with`
        module a { ; int b; class C { ; } requires d; }
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({ Error(;) Error(int b ;) Error(class C { ; }) RequiresDirective(RequiresKw:requires Name(d) ;) })))
          11..12: expected a directive of the module, found `;`
          13..16: expected a directive of the module, found `int`
          20..25: expected a directive of the module, found `class`
        module a { b; uses c }
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({ Error(b ;) UsesDirective(UsesKw:uses Name(c)) })))
          11..12: expected a directive of the module, found a name
          20..20: expected `;`
        module a._ { requires _; }
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a . Underscore:_) ModuleBody({ RequiresDirective(RequiresKw:requires Name(Underscore:_) ;) })))
          9..10: `_` is a keyword, and cannot be a name
          22..23: `_` is a keyword, and cannot be a name
        module a { exports b.*; }
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({ ExportsDirective(ExportsKw:exports Name(b) Error(. *) ;) })))
          20..20: expected `;`
    "#]].assert_eq(&all);
}

#[test]
fn a_field_or_a_method_outside_a_class() {
    let all = shapes(&[
        "void main() { }",
        "import a.b; @C static final D<E>[] f = g, h; class I { } <J> J k() { }",
        "int a[], b;",
        "int a; class module { } open b; void c() { } module d;",
    ]);
    expect![[r#"
        void main() { }
          CompilationUnit(MethodDecl(VoidType(void) main Parameters(( )) Block({ })))
        import a.b; @C static final D<E>[] f = g, h; class I { } <J> J k() { }
          CompilationUnit(ImportDecl(import Name(a . b) ;) FieldDecl(Modifiers(Annotation(@ Name(C)) static final) ArrayType(ClassType(ClassTypePart(D TypeArguments(< ClassType(ClassTypePart(E)) >))) Dimension([ ])) VariableDeclarator(f = NameExpr(g)) , VariableDeclarator(h) ;) ClassDecl(class I ClassBody({ })) MethodDecl(TypeParameters(< TypeParameter(J) >) ClassType(ClassTypePart(J)) k Parameters(( )) Block({ })))
        int a[], b;
          CompilationUnit(FieldDecl(PrimitiveType(int) VariableDeclarator(a Dimension([ ])) , VariableDeclarator(b) ;))
        int a; class module { } open b; void c() { } module d;
          CompilationUnit(FieldDecl(PrimitiveType(int) VariableDeclarator(a) ;) ClassDecl(class module ClassBody({ })) FieldDecl(ClassType(ClassTypePart(open)) VariableDeclarator(b) ;) MethodDecl(VoidType(void) c Parameters(( )) Block({ })) FieldDecl(ClassType(ClassTypePart(module)) VariableDeclarator(d) ;))
    "#]].assert_eq(&all);
}

#[test]
fn a_field_or_a_method_outside_a_class_that_is_wrong() {
    let all = shapes(&[
        "package a; int b; void c() { }",
        "a() { }",
        "class A { } A() { }",
        "a();",
        "a = b;",
        "int a",
        "int a() { } }",
        "public a.b",
        "var a = 1;",
        "{ }",
        "void a() { } import b.c;",
        "void a() { } module b { }",
        "int a, b",
        "<A> b() { }",
    ]);
    expect![[r#"
        package a; int b; void c() { }
          CompilationUnit(PackageDecl(package Name(a) ;) FieldDecl(PrimitiveType(int) VariableDeclarator(b) ;) MethodDecl(VoidType(void) c Parameters(( )) Block({ })))
          11..14: a file with a package cannot have a field or a method outside a class
        a() { }
          CompilationUnit(MethodDecl(a Parameters(( )) Block({ })))
          0..1: a method needs a return type, and a constructor has the name of its class
        class A { } A() { }
          CompilationUnit(ClassDecl(class A ClassBody({ })) MethodDecl(A Parameters(( )) Block({ })))
          12..13: a method needs a return type, and a constructor has the name of its class
        a();
          CompilationUnit(Error(a ( ) ;))
          0..1: expected a declaration, found a name
        a = b;
          CompilationUnit(Error(a = b ;))
          0..1: expected a declaration, found a name
        int a
          CompilationUnit(FieldDecl(PrimitiveType(int) VariableDeclarator(a)))
          5..5: expected `;`
        int a() { } }
          CompilationUnit(MethodDecl(PrimitiveType(int) a Parameters(( )) Block({ })) Error(}))
          12..13: expected a declaration, found `}`
        public a.b
          CompilationUnit(Error(Modifiers(public)) Error(a . b))
          6..6: expected a declaration
        var a = 1;
          CompilationUnit(FieldDecl(ClassType(ClassTypePart(var)) VariableDeclarator(a = LiteralExpr(1)) ;))
          0..3: `var` cannot be the name of a type
        { }
          CompilationUnit(Error({ }))
          0..1: expected a declaration, found `{`
        void a() { } import b.c;
          CompilationUnit(MethodDecl(VoidType(void) a Parameters(( )) Block({ })) ImportDecl(import Name(b . c) ;))
          13..19: an import cannot come after a declaration
        void a() { } module b { }
          CompilationUnit(MethodDecl(VoidType(void) a Parameters(( )) Block({ })) ModuleDecl(ModuleKw:module Name(b) ModuleBody({ })))
          13..19: a module declaration must be the only declaration of its file
        int a, b
          CompilationUnit(FieldDecl(PrimitiveType(int) VariableDeclarator(a) , VariableDeclarator(b)))
          8..8: expected `;`
        <A> b() { }
          CompilationUnit(MethodDecl(TypeParameters(< TypeParameter(A) >) b Parameters(( )) Block({ })))
          4..5: a method needs a return type, and a constructor has the name of its class
    "#]].assert_eq(&all);
}
