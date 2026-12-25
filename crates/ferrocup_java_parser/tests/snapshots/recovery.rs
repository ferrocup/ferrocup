//! How the parser goes on after a mistake: each rule of recovery, and that each mistake of a file is reported.

use expect_test::expect;
use ferrocup_java_syntax::SyntaxKind;
use ferrocup_java_version::JavaVersion;

use super::{errors, parsed, shapes};

#[test]
fn a_list_ends_at_what_is_waited_for_around_it() {
    expect![[r#"
        class A { void a() { b(c; d(); } }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ ExprStmt(CallExpr(b Arguments(( NameExpr(c))) ;) ExprStmt(CallExpr(d Arguments(( ))) ;) })) })))
          24..24: expected `)`
        class A { void a() { b(c } int d; }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ ExprStmt(CallExpr(b Arguments(( NameExpr(c)))) })) FieldDecl(PrimitiveType(int) VariableDeclarator(d) ;) })))
          24..24: expected `)`
        class A { void a() { if (b(c { d(); } } }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ IfStmt(IfClause(if ( CallExpr(b Arguments(( NameExpr(c))) Block({ ExprStmt(CallExpr(d Arguments(( ))) ;) }))) })) })))
          28..28: expected `)`
        class A { void a() { b(c return; } }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ ExprStmt(CallExpr(b Arguments(( NameExpr(c)))) ReturnStmt(return ;) })) })))
          24..24: expected `)`
        class A { void a(int b { c(); } }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( Parameter(PrimitiveType(int) b)) Block({ ExprStmt(CallExpr(c Arguments(( ))) ;) })) })))
          22..22: expected `)`
        class A { void a(int b throws C { } }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( Parameter(PrimitiveType(int) b)) ThrowsClause(throws ClassType(ClassTypePart(C))) Block({ })) })))
          22..22: expected `)`
        class A<B extends C { }
          CompilationUnit(ClassDecl(class A TypeParameters(< TypeParameter(B TypeBound(extends ClassType(ClassTypePart(C))))) ClassBody({ })))
          19..19: expected `>`
        class A<B implements C { }
          CompilationUnit(ClassDecl(class A TypeParameters(< TypeParameter(B)) ImplementsClause(implements ClassType(ClassTypePart(C))) ClassBody({ })))
          9..9: expected `>`
        class A { int a = b(c public int d; }
          CompilationUnit(ClassDecl(class A ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(a = CallExpr(b Arguments(( NameExpr(c))))) FieldDecl(Modifiers(public) PrimitiveType(int) VariableDeclarator(d) ;) })))
          21..21: expected `)`
        class A { int[] a = { b, c; int d; }
          CompilationUnit(ClassDecl(class A ClassBody({ FieldDecl(ArrayType(PrimitiveType(int) Dimension([ ])) VariableDeclarator(a = ArrayInitializer({ NameExpr(b) , NameExpr(c) Error(; int d ;) }))))))
          26..27: expected `}`, found `;`
          36..36: expected `;`
        enum A { B, C int d; }
          CompilationUnit(EnumDecl(enum A EnumBody({ EnumConstant(B) , EnumConstant(C) FieldDecl(PrimitiveType(int) VariableDeclarator(d) ;) })))
          13..13: expected `;`
        enum A { B, C public int d; }
          CompilationUnit(EnumDecl(enum A EnumBody({ EnumConstant(B) , EnumConstant(C) FieldDecl(Modifiers(public) PrimitiveType(int) VariableDeclarator(d) ;) })))
          13..13: expected `;`
        enum A { B, C void d() { } }
          CompilationUnit(EnumDecl(enum A EnumBody({ EnumConstant(B) , EnumConstant(C) MethodDecl(VoidType(void) d Parameters(( )) Block({ })) })))
          13..13: expected `;`
    "#]].assert_eq(&shapes(&[
        "class A { void a() { b(c; d(); } }",
        "class A { void a() { b(c } int d; }",
        "class A { void a() { if (b(c { d(); } } }",
        "class A { void a() { b(c return; } }",
        "class A { void a(int b { c(); } }",
        "class A { void a(int b throws C { } }",
        "class A<B extends C { }",
        "class A<B implements C { }",
        "class A { int a = b(c public int d; }",
        "class A { int[] a = { b, c; int d; }",
        "enum A { B, C int d; }",
        "enum A { B, C public int d; }",
        "enum A { B, C void d() { } }",
    ]));
}

#[test]
fn a_block_ends_at_what_closes_a_bracket_around_it() {
    expect![[r#"
        class A { int a = b(() -> { c(); ) + d; }
          CompilationUnit(ClassDecl(class A ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(a = BinaryExpr(CallExpr(b Arguments(( LambdaExpr(LambdaParameters(( )) -> Block({ ExprStmt(CallExpr(c Arguments(( ))) ;))) ))) + NameExpr(d))) ;) })))
          32..32: expected `}`
        class A { int a = b(new C() { int d; ) + e; }
          CompilationUnit(ClassDecl(class A ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(a = BinaryExpr(CallExpr(b Arguments(( NewExpr(new ClassType(ClassTypePart(C)) Arguments(( )) ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(d) ;))) ))) + NameExpr(e))) ;) })))
          36..36: expected `}`
        class A { int a = b(switch (c) { case d -> e; ) + f; }
          CompilationUnit(ClassDecl(class A ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(a = BinaryExpr(CallExpr(b Arguments(( SwitchExpr(switch ( NameExpr(c) ) SwitchBlock({ SwitchRule(SwitchLabel(case NameExpr(d)) -> ExprStmt(NameExpr(e) ;)))) ))) + NameExpr(f))) ;) })))
          45..45: expected `}`
        class A { int a = b[c(() -> { d(); ]; }
          CompilationUnit(ClassDecl(class A ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(a = ChainExpr(NameExpr(b) IndexStep([ CallExpr(c Arguments(( LambdaExpr(LambdaParameters(( )) -> Block({ ExprStmt(CallExpr(d Arguments(( ))) ;))))) ]))) ;) })))
          34..34: expected `}`
        class A { int a = (b, () -> { c(); ) + d; }
          CompilationUnit(ClassDecl(class A ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(a = BinaryExpr(ParenExpr(( NameExpr(b) Error(, ( ) -> { c ( ) ;) )) + NameExpr(d))) ;) })))
          20..21: expected `)`, found `,`
        class A { int a = b(() -> { if c) + d; }
          CompilationUnit(ClassDecl(class A ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(a = BinaryExpr(CallExpr(b Arguments(( LambdaExpr(LambdaParameters(( )) -> Block({ IfStmt(IfClause(if NameExpr(c))))) ))) + NameExpr(d))) ;) })))
          30..30: expected `(`
          32..32: expected a statement
    "#]].assert_eq(&shapes(&[
        "class A { int a = b(() -> { c(); ) + d; }",
        "class A { int a = b(new C() { int d; ) + e; }",
        "class A { int a = b(switch (c) { case d -> e; ) + f; }",
        "class A { int a = b[c(() -> { d(); ]; }",
        "class A { int a = (b, () -> { c(); ) + d; }",
        "class A { int a = b(() -> { if c) + d; }",
    ]));
}

#[test]
fn what_starts_no_item_is_skipped_up_to_one_that_does() {
    expect![[r#"
        + a; class B { }
          CompilationUnit(Error(+ a ;) ClassDecl(class B ClassBody({ })))
          0..1: expected a declaration, found `+`
        } class B { }
          CompilationUnit(Error(}) ClassDecl(class B ClassBody({ })))
          0..1: expected a declaration, found `}`
        class A { if (a) { b(); } else { c(); } int d; }
          CompilationUnit(ClassDecl(class A ClassBody({ Error(if ( a ) { b ( ) ; }) Error(else { c ( ) ; }) FieldDecl(PrimitiveType(int) VariableDeclarator(d) ;) })))
          10..12: expected a declaration, found `if`
        class A { a(b); int c; }
          CompilationUnit(ClassDecl(class A ClassBody({ ConstructorDecl(a Parameters(( Parameter(ClassType(ClassTypePart(b))) )) ;) FieldDecl(PrimitiveType(int) VariableDeclarator(c) ;) })))
          10..11: a method needs a return type, and a constructor has the name of its class
          13..13: expected a name
        class A { return a; int b; }
          CompilationUnit(ClassDecl(class A ClassBody({ Error(return a ;) FieldDecl(PrimitiveType(int) VariableDeclarator(b) ;) })))
          10..16: expected a declaration, found `return`
        class A { { ) a(); } }
          CompilationUnit(ClassDecl(class A ClassBody({ Initializer(Block({ Error() a ( ) ;) })) })))
          12..13: expected a statement, found `)`
        class A { { ] (a; b) c; d(); } }
          CompilationUnit(ClassDecl(class A ClassBody({ Initializer(Block({ Error(] ( a ; b ) c ;) ExprStmt(CallExpr(d Arguments(( ))) ;) })) })))
          12..13: expected a statement, found `]`
        class A { { public int a; } }
          CompilationUnit(ClassDecl(class A ClassBody({ Initializer(Block({ Error(public int a ;) })) })))
          12..18: expected a statement, found `public`
        class A { { public B a() { } c(); } }
          CompilationUnit(ClassDecl(class A ClassBody({ Initializer(Block({ Error(public B a ( )) Block({ }) ExprStmt(CallExpr(c Arguments(( ))) ;) })) })))
          12..18: expected a statement, found `public`
        class A { { switch (a) { b(); c(); case d: } } }
          CompilationUnit(ClassDecl(class A ClassBody({ Initializer(Block({ SwitchStmt(switch ( NameExpr(a) ) SwitchBlock({ Error(b ( ) ;) Error(c ( ) ;) SwitchGroup(SwitchLabel(case NameExpr(d)) :) })) })) })))
          25..26: expected `case` or `default`, found a name
          30..31: expected `case` or `default`, found a name
        class A { int a = b(c d, e ( f, g); }
          CompilationUnit(ClassDecl(class A ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(a = CallExpr(b Arguments(( NameExpr(c) NameExpr(d) , CallExpr(e Arguments(( NameExpr(f) , NameExpr(g) )))))) ;) })))
          21..21: expected `,`
          34..34: expected `)`
        class A { int a = b(c, { d }, e); }
          CompilationUnit(ClassDecl(class A ClassBody({ FieldDecl(PrimitiveType(int) VariableDeclarator(a = CallExpr(b Arguments(( NameExpr(c) , Error({ d }) , NameExpr(e) )))) ;) })))
          23..24: expected an expression, found `{`
    "#]].assert_eq(&shapes(&[
        "+ a; class B { }",
        "} class B { }",
        "class A { if (a) { b(); } else { c(); } int d; }",
        "class A { a(b); int c; }",
        "class A { return a; int b; }",
        "class A { { ) a(); } }",
        "class A { { ] (a; b) c; d(); } }",
        "class A { { public int a; } }",
        "class A { { public B a() { } c(); } }",
        "class A { { switch (a) { b(); c(); case d: } } }",
        "class A { int a = b(c d, e ( f, g); }",
        "class A { int a = b(c, { d }, e); }",
    ]));
}

#[test]
fn a_block_without_its_end_leaves_the_members_after_it() {
    expect![[r#"
        class A { void a() { b(); public int c; }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ ExprStmt(CallExpr(b Arguments(( ))) ;))) FieldDecl(Modifiers(public) PrimitiveType(int) VariableDeclarator(c) ;) })))
          25..25: expected `}`
        class A { void a() { b(); void c() { } int d; }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ ExprStmt(CallExpr(b Arguments(( ))) ;))) MethodDecl(VoidType(void) c Parameters(( )) Block({ })) FieldDecl(PrimitiveType(int) VariableDeclarator(d) ;) })))
          25..25: expected `}`
        class A { void a() { b(); C<D> c() throws E { } }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ ExprStmt(CallExpr(b Arguments(( ))) ;))) MethodDecl(ClassType(ClassTypePart(C TypeArguments(< ClassType(ClassTypePart(D)) >))) c Parameters(( )) ThrowsClause(throws ClassType(ClassTypePart(E))) Block({ })) })))
          25..25: expected `}`
        class A { void a() { b(); @C(d) final static int e; }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ ExprStmt(CallExpr(b Arguments(( ))) ;))) FieldDecl(Modifiers(Annotation(@ Name(C) AnnotationArguments(( NameExpr(d) ))) final static) PrimitiveType(int) VariableDeclarator(e) ;) })))
          25..25: expected `}`
        class A { void a() { b(); void c(); }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ ExprStmt(CallExpr(b Arguments(( ))) ;) Error(void c ( ) ;) })))))
          26..30: expected a statement, found `void`
          37..37: expected `}`
        class A { void a() { b(); <C> void c() { } }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ ExprStmt(CallExpr(b Arguments(( ))) ;))) MethodDecl(TypeParameters(< TypeParameter(C) >) VoidType(void) c Parameters(( )) Block({ })) })))
          25..25: expected `}`
        class A { void a() { record B(int c) { } d(); }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ RecordDecl(RecordKw:record B RecordHeader(( RecordComponent(PrimitiveType(int) c) )) ClassBody({ })) ExprStmt(CallExpr(d Arguments(( ))) ;) })))))
          47..47: expected `}`
        class A { void a() { b(); @C(d(() -> { e(); })) void f() { } }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ ExprStmt(CallExpr(b Arguments(( ))) ;))) MethodDecl(Modifiers(Annotation(@ Name(C) AnnotationArguments(( CallExpr(d Arguments(( LambdaExpr(LambdaParameters(( )) -> Block({ ExprStmt(CallExpr(e Arguments(( ))) ;) })) ))) )))) VoidType(void) f Parameters(( )) Block({ })) })))
          25..25: expected `}`
        class A { void a() { if (b) { c(); private int d; }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ IfStmt(IfClause(if ( NameExpr(b) ) Block({ ExprStmt(CallExpr(c Arguments(( ))) ;)))))) FieldDecl(Modifiers(private) PrimitiveType(int) VariableDeclarator(d) ;) })))
          34..34: expected `}`
        class A { void a() { switch (b) { case c: d(); private int e; }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ SwitchStmt(switch ( NameExpr(b) ) SwitchBlock({ SwitchGroup(SwitchLabel(case NameExpr(c)) : ExprStmt(CallExpr(d Arguments(( ))) ;)))))) FieldDecl(Modifiers(private) PrimitiveType(int) VariableDeclarator(e) ;) })))
          46..46: expected `}`
        class A { void a() { switch (b) { case c: { d(); case e: f(); } } }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ SwitchStmt(switch ( NameExpr(b) ) SwitchBlock({ SwitchGroup(SwitchLabel(case NameExpr(c)) : Block({ ExprStmt(CallExpr(d Arguments(( ))) ;))) SwitchGroup(SwitchLabel(case NameExpr(e)) : ExprStmt(CallExpr(f Arguments(( ))) ;)) })) })) })))
          48..48: expected `}`
        class A { void a() { switch (b) { case c -> { d(); case e -> f(); } } }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ SwitchStmt(switch ( NameExpr(b) ) SwitchBlock({ SwitchRule(SwitchLabel(case NameExpr(c)) -> Block({ ExprStmt(CallExpr(d Arguments(( ))) ;))) SwitchRule(SwitchLabel(case NameExpr(e)) -> ExprStmt(CallExpr(f Arguments(( ))) ;)) })) })) })))
          50..50: expected `}`
        class A { void a() { switch (b) { private int c; }
          CompilationUnit(ClassDecl(class A ClassBody({ MethodDecl(VoidType(void) a Parameters(( )) Block({ SwitchStmt(switch ( NameExpr(b) ) SwitchBlock({)))) FieldDecl(Modifiers(private) PrimitiveType(int) VariableDeclarator(c) ;) })))
          33..33: expected `}`
        void a() { b(); static void c() { }
          CompilationUnit(MethodDecl(VoidType(void) a Parameters(( )) Block({ ExprStmt(CallExpr(b Arguments(( ))) ;))) MethodDecl(Modifiers(static) VoidType(void) c Parameters(( )) Block({ })))
          15..15: expected `}`
    "#]].assert_eq(&shapes(&[
        "class A { void a() { b(); public int c; }",
        "class A { void a() { b(); void c() { } int d; }",
        "class A { void a() { b(); C<D> c() throws E { } }",
        "class A { void a() { b(); @C(d) final static int e; }",
        "class A { void a() { b(); void c(); }",
        "class A { void a() { b(); <C> void c() { } }",
        "class A { void a() { record B(int c) { } d(); }",
        "class A { void a() { b(); @C(d(() -> { e(); })) void f() { } }",
        "class A { void a() { if (b) { c(); private int d; }",
        "class A { void a() { switch (b) { case c: d(); private int e; }",
        "class A { void a() { switch (b) { case c: { d(); case e: f(); } } }",
        "class A { void a() { switch (b) { case c -> { d(); case e -> f(); } } }",
        "class A { void a() { switch (b) { private int c; }",
        "void a() { b(); static void c() { }",
    ]));
}

/// Losing any one closing bracket loses none of the methods after it.
#[test]
fn a_lost_bracket_loses_no_method() {
    const TEXT: &str = "class A {
        void a() { if (b(c[0])) { d(); } }
        @B public int e(int f) { return g(h(i), j); }
        int k() { switch (l) { case m: { n(); } } for (;;) { o(); } }
        private C<D> p() throws E { try { q(); } catch (F r) { s(() -> { t(); }); } }
        void u() { }
    }";
    let methods = |text: &str| {
        let tree = parsed(text, JavaVersion::NEWEST).tree;
        let nodes = tree.root().descendants();
        nodes
            .filter(|node| node.kind() == SyntaxKind::MethodDecl)
            .count()
    };
    assert_eq!(methods(TEXT), 5);
    for (place, bracket) in TEXT.match_indices([')', ']', '}']) {
        let mut text = TEXT.to_owned();
        text.replace_range(place..place + bracket.len(), "");
        assert_eq!(methods(&text), 5, "{text}");
        assert!(!errors(&text, JavaVersion::NEWEST).is_empty(), "{text}");
    }
}

/// Each mistake is reported, and only once.
#[test]
fn each_mistake_of_a_file_is_reported() {
    let text = "import a.;
class A {
    int = 1;
    void a( { }
    void b() { int c = ; d(e; f() }
    + g;
    + h;
    void i() { while j { } }
}
enum B { C D }
";
    expect![[r#"
        9..9: expected a name
        28..28: expected a name
        45..45: expected `)`
        72..72: expected a value for the variable
        78..78: expected `)`
        83..83: expected `;`
        90..91: expected a declaration, found `+`
        99..100: expected a declaration, found `+`
        124..124: expected `(`
        126..126: expected `)`
        145..145: expected `,`
    "#]]
    .assert_eq(&errors(text, JavaVersion::NEWEST));
}
