//! Statements, and the declarations in a block (JLS 14).

use expect_test::expect;
use ferrocup_java_syntax::{SyntaxKind, SyntaxNode};
use ferrocup_java_version::JavaVersion;

use super::{errors, has_shapes, is_refused_from, parsed};

/// A class whose initializer holds some code.
fn block(code: &str) -> String {
    format!("class A {{ {{ {code} }} }}")
}

/// Compares the shapes of blocks and their errors, at the newest version.
fn blocks_have_shapes(codes: &[&str], expected: &expect_test::Expect) {
    let texts: Vec<_> = codes.iter().map(|code| block(code)).collect();
    has_shapes(
        &texts.iter().map(String::as_str).collect::<Vec<_>>(),
        expected,
    );
}

/// Checks from which versions on, up to another, some code in a block has no error.
fn is_right_in(code: &str, first: JavaVersion, last: JavaVersion) {
    for version in JavaVersion::all() {
        let errors = errors(&block(code), version);
        let is_right = first <= version && version <= last;
        assert_eq!(errors.is_empty(), is_right, "{code} at {version}: {errors}");
    }
}

#[test]
fn every_statement() {
    blocks_have_shapes(
        &[
            "; {} a: ;",
            "if (a) ; else if (b) {} else ;",
            "if (a) if (b) ; else ;",
            "assert a; assert a : b;",
            "while (a) ; do ; while (a);",
            "for (;;) ; for (int a = 1, b; c; ) {} for (final A b : c) ;",
            "break; break a; continue; continue a; return; return a; throw a;",
            "synchronized (a) {}",
            "try {} catch (A a) {} catch (final B | @C D.E b[]) {} finally {}",
            "try (a; final A b = c;) {}",
            "yield a;",
        ],
        &expect![[r#"
            class A { { ; {} a: ; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ EmptyStmt(;) Block({ }) LabeledStmt(a : EmptyStmt(;)) })) }))
            class A { { if (a) ; else if (b) {} else ; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ IfStmt(IfClause(if ( NameExpr(a) ) EmptyStmt(;)) else IfClause(if ( NameExpr(b) ) Block({ })) else EmptyStmt(;)) })) }))
            class A { { if (a) if (b) ; else ; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ IfStmt(IfClause(if ( NameExpr(a) ) IfStmt(IfClause(if ( NameExpr(b) ) EmptyStmt(;)) else EmptyStmt(;)))) })) }))
            class A { { assert a; assert a : b; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ AssertStmt(assert NameExpr(a) ;) AssertStmt(assert NameExpr(a) : NameExpr(b) ;) })) }))
            class A { { while (a) ; do ; while (a); } }
              ClassDecl(class A ClassBody({ Initializer(Block({ WhileStmt(while ( NameExpr(a) ) EmptyStmt(;)) DoStmt(do EmptyStmt(;) while ( NameExpr(a) ) ;) })) }))
            class A { { for (;;) ; for (int a = 1, b; c; ) {} for (final A b : c) ; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ ForStmt(for ( ; ; ) EmptyStmt(;)) ForStmt(for ( LocalVariableDecl(PrimitiveType(int) VariableDeclarator(a = LiteralExpr(1)) , VariableDeclarator(b)) ; NameExpr(c) ; ) Block({ })) ForEachStmt(for ( LocalVariableDecl(Modifiers(final) ClassType(ClassTypePart(A)) VariableDeclarator(b)) : NameExpr(c) ) EmptyStmt(;)) })) }))
            class A { { break; break a; continue; continue a; return; return a; throw a; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ BreakStmt(break ;) BreakStmt(break a ;) ContinueStmt(continue ;) ContinueStmt(continue a ;) ReturnStmt(return ;) ReturnStmt(return NameExpr(a) ;) ThrowStmt(throw NameExpr(a) ;) })) }))
            class A { { synchronized (a) {} } }
              ClassDecl(class A ClassBody({ Initializer(Block({ SynchronizedStmt(synchronized ( NameExpr(a) ) Block({ })) })) }))
            class A { { try {} catch (A a) {} catch (final B | @C D.E b[]) {} finally {} } }
              ClassDecl(class A ClassBody({ Initializer(Block({ TryStmt(try Block({ }) CatchClause(catch ( CatchParameter(ClassType(ClassTypePart(A)) a) ) Block({ })) CatchClause(catch ( CatchParameter(Modifiers(final) ClassType(ClassTypePart(B)) | ClassType(ClassTypePart(Annotation(@ Name(C)) D) . ClassTypePart(E)) b Dimension([ ])) ) Block({ })) FinallyClause(finally Block({ }))) })) }))
            class A { { try (a; final A b = c;) {} } }
              ClassDecl(class A ClassBody({ Initializer(Block({ TryStmt(try Resources(( NameExpr(a) ; LocalVariableDecl(Modifiers(final) ClassType(ClassTypePart(A)) VariableDeclarator(b = NameExpr(c))) ; )) Block({ })) })) }))
            class A { { yield a; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ YieldStmt(YieldKw:yield NameExpr(a) ;) })) }))
        "#]],
    );
}

#[test]
fn a_switch() {
    blocks_have_shapes(
        &[
            "switch (a) {}",
            "switch (a) { case 1: case b, 2: ; int c; default: }",
            "switch (a) { case 1 -> {} default -> throw b; }",
        ],
        &expect![[r#"
            class A { { switch (a) {} } }
              ClassDecl(class A ClassBody({ Initializer(Block({ SwitchStmt(switch ( NameExpr(a) ) SwitchBlock({ })) })) }))
            class A { { switch (a) { case 1: case b, 2: ; int c; default: } } }
              ClassDecl(class A ClassBody({ Initializer(Block({ SwitchStmt(switch ( NameExpr(a) ) SwitchBlock({ SwitchGroup(SwitchLabel(case LiteralExpr(1)) :) SwitchGroup(SwitchLabel(case NameExpr(b) , LiteralExpr(2)) : EmptyStmt(;) LocalVariableStmt(LocalVariableDecl(PrimitiveType(int) VariableDeclarator(c)) ;)) SwitchGroup(SwitchLabel(default) :) })) })) }))
            class A { { switch (a) { case 1 -> {} default -> throw b; } } }
              ClassDecl(class A ClassBody({ Initializer(Block({ SwitchStmt(switch ( NameExpr(a) ) SwitchBlock({ SwitchRule(SwitchLabel(case LiteralExpr(1)) -> Block({ })) SwitchRule(SwitchLabel(default) -> ThrowStmt(throw NameExpr(b) ;)) })) })) }))
        "#]],
    );
}

#[test]
fn declarations_in_a_block() {
    blocks_have_shapes(
        &[
            "int a, b[] = {}; final A<B>.C<D>[] c; @E var d = 1; var e;",
            "a<b, c<d>> e; @X([]) f;",
            "class B {} final @C class D {} interface E {} enum F {} record G(int a) {}",
            "record<A> b; record.A c; sealed.A d;",
            "int _ = 1, a, _ = 2; for (var _ : a) ; try (A _ = b) {} catch (B _) {}",
        ],
        &expect![[r#"
            class A { { int a, b[] = {}; final A<B>.C<D>[] c; @E var d = 1; var e; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ LocalVariableStmt(LocalVariableDecl(PrimitiveType(int) VariableDeclarator(a) , VariableDeclarator(b Dimension([ ]) = ArrayInitializer({ }))) ;) LocalVariableStmt(LocalVariableDecl(Modifiers(final) ArrayType(ClassType(ClassTypePart(A TypeArguments(< ClassType(ClassTypePart(B)) >)) . ClassTypePart(C TypeArguments(< ClassType(ClassTypePart(D)) >))) Dimension([ ])) VariableDeclarator(c)) ;) LocalVariableStmt(LocalVariableDecl(Modifiers(Annotation(@ Name(E))) VarType(VarKw:var) VariableDeclarator(d = LiteralExpr(1))) ;) LocalVariableStmt(LocalVariableDecl(VarType(VarKw:var) VariableDeclarator(e)) ;) })) }))
            class A { { a<b, c<d>> e; @X([]) f; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ LocalVariableStmt(LocalVariableDecl(ClassType(ClassTypePart(a TypeArguments(< ClassType(ClassTypePart(b)) , ClassType(ClassTypePart(c TypeArguments(< ClassType(ClassTypePart(d)) >))) >))) VariableDeclarator(e)) ;) LocalVariableStmt(LocalVariableDecl(Modifiers(Annotation(@ Name(X) AnnotationArguments(( Error([ ]) )))) ClassType(ClassTypePart(f))) ;) })) }))
              29..30: expected a value, found `[`
              34..34: expected a name
            class A { { class B {} final @C class D {} interface E {} enum F {} record G(int a) {} } }
              ClassDecl(class A ClassBody({ Initializer(Block({ ClassDecl(class B ClassBody({ })) ClassDecl(Modifiers(final Annotation(@ Name(C))) class D ClassBody({ })) InterfaceDecl(interface E ClassBody({ })) EnumDecl(enum F EnumBody({ })) RecordDecl(RecordKw:record G RecordHeader(( RecordComponent(PrimitiveType(int) a) )) ClassBody({ })) })) }))
            class A { { record<A> b; record.A c; sealed.A d; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ LocalVariableStmt(LocalVariableDecl(ClassType(ClassTypePart(record TypeArguments(< ClassType(ClassTypePart(A)) >))) VariableDeclarator(b)) ;) LocalVariableStmt(LocalVariableDecl(ClassType(ClassTypePart(record) . ClassTypePart(A)) VariableDeclarator(c)) ;) LocalVariableStmt(LocalVariableDecl(ClassType(ClassTypePart(sealed) . ClassTypePart(A)) VariableDeclarator(d)) ;) })) }))
            class A { { int _ = 1, a, _ = 2; for (var _ : a) ; try (A _ = b) {} catch (B _) {} } }
              ClassDecl(class A ClassBody({ Initializer(Block({ LocalVariableStmt(LocalVariableDecl(PrimitiveType(int) VariableDeclarator(Underscore:_ = LiteralExpr(1)) , VariableDeclarator(a) , VariableDeclarator(Underscore:_ = LiteralExpr(2))) ;) ForEachStmt(for ( LocalVariableDecl(VarType(VarKw:var) VariableDeclarator(Underscore:_)) : NameExpr(a) ) EmptyStmt(;)) TryStmt(try Resources(( LocalVariableDecl(ClassType(ClassTypePart(A)) VariableDeclarator(Underscore:_ = NameExpr(b))) )) Block({ }) CatchClause(catch ( CatchParameter(ClassType(ClassTypePart(B)) Underscore:_) ) Block({ }))) })) }))
        "#]],
    );
}

#[test]
fn what_has_no_place_in_a_block() {
    blocks_have_shapes(
        &[
            "a; 1; for (a; ; b) ;",
            "else ; if (a) }",
            "if a ; while () ;",
            "public int a; int b;",
            "case 1: a b;",
            "int a = 1 int b",
            "synchronized (a) ;",
            "do ; until (a);",
            "break 1; return a b;",
            "import a; a b;",
        ],
        &expect![[r#"
            class A { { a; 1; for (a; ; b) ; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ ExprStmt(NameExpr(a) ;) ExprStmt(LiteralExpr(1) ;) ForStmt(for ( ExprList(NameExpr(a)) ; ; ExprList(NameExpr(b)) ) EmptyStmt(;)) })) }))
              12..13: this expression cannot be a statement
              15..16: this expression cannot be a statement
              23..24: this expression cannot be a statement
              28..29: this expression cannot be a statement
            class A { { else ; if (a) } } }
              ClassDecl(class A ClassBody({ Initializer(Block({ Error(else) Error(;) IfStmt(IfClause(if ( NameExpr(a) ))) })) }))
              Error(})
              12..16: expected a statement, found `else`
              25..25: expected a statement
              30..31: expected a declaration, found `}`
            class A { { if a ; while () ; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ IfStmt(IfClause(if NameExpr(a) EmptyStmt(;))) WhileStmt(while ( ) EmptyStmt(;)) })) }))
              14..14: expected `(`
              16..16: expected `)`
              26..26: expected an expression
            class A { { public int a; int b; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ Error(public int a) Error(;) LocalVariableStmt(LocalVariableDecl(PrimitiveType(int) VariableDeclarator(b)) ;) })) }))
              12..18: expected a statement, found `public`
            class A { { case 1: a b; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ Error(case 1 : a b) Error(;) })) }))
              12..16: expected a statement, found `case`
            class A { { int a = 1 int b } }
              ClassDecl(class A ClassBody({ Initializer(Block({ LocalVariableStmt(LocalVariableDecl(PrimitiveType(int) VariableDeclarator(a = LiteralExpr(1)))) LocalVariableStmt(LocalVariableDecl(PrimitiveType(int) VariableDeclarator(b))) })) }))
              21..21: expected `;`
              27..27: expected `;`
            class A { { synchronized (a) ; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ SynchronizedStmt(synchronized ( NameExpr(a) )) EmptyStmt(;) })) }))
              28..28: expected `{`
            class A { { do ; until (a); } }
              ClassDecl(class A ClassBody({ Initializer(Block({ DoStmt(do EmptyStmt(;)) ExprStmt(NameExpr(until)) Error(( a )) Error(;) })) }))
              16..16: expected `while`
              17..22: this expression cannot be a statement
            class A { { break 1; return a b; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ BreakStmt(break) ExprStmt(LiteralExpr(1) ;) ReturnStmt(return NameExpr(a)) ExprStmt(NameExpr(b) ;) })) }))
              17..17: expected `;`
              18..19: this expression cannot be a statement
              29..29: expected `;`
              30..31: this expression cannot be a statement
            class A { { import a; a b; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ Error(import a) Error(;) LocalVariableStmt(LocalVariableDecl(ClassType(ClassTypePart(a)) VariableDeclarator(b)) ;) })) }))
              12..18: expected a statement, found `import`
        "#]],
    );
}

#[test]
fn a_declaration_that_has_no_place() {
    blocks_have_shapes(
        &[
            "if (a) int b;",
            "a: class B {}",
            "abstract int a;",
            "sealed class A {}",
            "for (int a, b : c) ; for (final static int a : b) ; for (a : b) ;",
        ],
        &expect![[r#"
            class A { { if (a) int b; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ IfStmt(IfClause(if ( NameExpr(a) ) LocalVariableStmt(LocalVariableDecl(PrimitiveType(int) VariableDeclarator(b)) ;))) })) }))
              19..22: a declaration can only stand in a block
            class A { { a: class B {} } }
              ClassDecl(class A ClassBody({ Initializer(Block({ LabeledStmt(a : ClassDecl(class B ClassBody({ }))) })) }))
              15..20: a declaration can only stand in a block
            class A { { abstract int a; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ LocalVariableStmt(LocalVariableDecl(Modifiers(abstract) PrimitiveType(int) VariableDeclarator(a)) ;) })) }))
              20..20: expected a declaration
            class A { { sealed class A {} } }
              ClassDecl(class A ClassBody({ Initializer(Block({ ClassDecl(Modifiers(SealedKw:sealed) class A ClassBody({ })) })) }))
              12..18: a class in a block cannot be sealed
            class A { { for (int a, b : c) ; for (final static int a : b) ; for (a : b) ; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ ForStmt(for ( LocalVariableDecl(PrimitiveType(int) VariableDeclarator(a) , VariableDeclarator(b)) Error(: c) ) EmptyStmt(;)) ForEachStmt(for ( LocalVariableDecl(Modifiers(final static) PrimitiveType(int) VariableDeclarator(a)) : NameExpr(b) ) EmptyStmt(;)) ForStmt(for ( ExprList(NameExpr(a)) Error(: b) ) EmptyStmt(;)) })) }))
              25..25: expected `;`
              38..43: this variable can have no modifier but `final`
              69..70: this expression cannot be a statement
        "#]],
    );
}

#[test]
fn a_try_and_a_switch_with_a_mistake() {
    blocks_have_shapes(
        &[
            "try {} ;",
            "try {} catch () {} catch (static A a) {} catch A {}",
            "try () {} try (1) {} try (A b) {} try (A b = c, d = e) {}",
            "switch (a) { b; case : case 1, : case 1 -> ; case 2 -> int c; default }",
        ],
        &expect![[r#"
            class A { { try {} ; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ TryStmt(try Block({ })) EmptyStmt(;) })) }))
              12..15: a `try` needs a `catch`, a `finally` or a resource
            class A { { try {} catch () {} catch (static A a) {} catch A {} } }
              ClassDecl(class A ClassBody({ Initializer(Block({ TryStmt(try Block({ }) CatchClause(catch ( ) Block({ })) CatchClause(catch ( CatchParameter(Modifiers(static) ClassType(ClassTypePart(A)) a) ) Block({ })) CatchClause(catch)) ExprStmt(NameExpr(A)) Block({ }) })) }))
              26..26: expected a type
              38..44: a parameter has no modifier but `final`
              58..58: expected `(`
              59..60: this expression cannot be a statement
            class A { { try () {} try (1) {} try (A b) {} try (A b = c, d = e) {} } }
              ClassDecl(class A ClassBody({ Initializer(Block({ TryStmt(try Resources(( )) Block({ })) TryStmt(try Resources(( LiteralExpr(1) )) Block({ })) TryStmt(try Resources(( LocalVariableDecl(ClassType(ClassTypePart(A)) VariableDeclarator(b)) )) Block({ })) TryStmt(try Resources(( LocalVariableDecl(ClassType(ClassTypePart(A)) VariableDeclarator(b = NameExpr(c))) Error(, d = e) )) Block({ })) })) }))
              17..17: expected a resource
              27..28: only a variable can be a resource
              41..41: expected `=`
              58..59: expected `)`, found `,`
            class A { { switch (a) { b; case : case 1, : case 1 -> ; case 2 -> int c; default } } }
              ClassDecl(class A ClassBody({ Initializer(Block({ SwitchStmt(switch ( NameExpr(a) ) SwitchBlock({ Error(b ;) SwitchGroup(SwitchLabel(case) :) SwitchGroup(SwitchLabel(case LiteralExpr(1) ,) :) SwitchRule(SwitchLabel(case LiteralExpr(1)) -> Error(;)) SwitchRule(SwitchLabel(case LiteralExpr(2)) -> Error(int c ;)) SwitchGroup(SwitchLabel(default)) })) })) }))
              25..26: expected `case` or `default`, found a name
              32..32: expected an expression
              42..42: expected an expression
              54..54: expected an expression, a block or a `throw`
              66..66: expected an expression, a block or a `throw`
              81..81: expected `:`
        "#]],
    );
}

#[test]
fn a_type_that_is_inferred() {
    blocks_have_shapes(
        &[
            "var a, b; var c[]; var[] d; var @X [] e, f; for (var g = 1, h = 2; ; ) ;",
            "var<A> a; var.B b; A<var> c;",
        ],
        &expect![[r#"
            class A { { var a, b; var c[]; var[] d; var @X [] e, f; for (var g = 1, h = 2; ; ) ; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ LocalVariableStmt(LocalVariableDecl(VarType(VarKw:var) VariableDeclarator(a) , VariableDeclarator(b)) ;) LocalVariableStmt(LocalVariableDecl(VarType(VarKw:var) VariableDeclarator(c Dimension([ ]))) ;) LocalVariableStmt(LocalVariableDecl(ArrayType(ClassType(ClassTypePart(var)) Dimension([ ])) VariableDeclarator(d)) ;) LocalVariableStmt(LocalVariableDecl(ArrayType(ClassType(ClassTypePart(var)) Dimension(Annotation(@ Name(X)) [ ])) VariableDeclarator(e) , VariableDeclarator(f)) ;) ForStmt(for ( LocalVariableDecl(VarType(VarKw:var) VariableDeclarator(g = LiteralExpr(1)) , VariableDeclarator(h = LiteralExpr(2))) ; ; ) EmptyStmt(;)) })) }))
              17..18: `var` can only declare one variable
              27..28: a variable that is declared with `var` cannot have brackets
              31..34: a variable that is declared with `var` cannot have brackets
              51..52: `var` can only declare one variable
              70..71: `var` can only declare one variable
            class A { { var<A> a; var.B b; A<var> c; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ LocalVariableStmt(LocalVariableDecl(ClassType(ClassTypePart(var TypeArguments(< ClassType(ClassTypePart(A)) >))) VariableDeclarator(a)) ;) LocalVariableStmt(LocalVariableDecl(ClassType(ClassTypePart(var) . ClassTypePart(B)) VariableDeclarator(b)) ;) LocalVariableStmt(LocalVariableDecl(ClassType(ClassTypePart(A TypeArguments(< ClassType(ClassTypePart(var)) >))) VariableDeclarator(c)) ;) })) }))
              33..36: `var` cannot be the name of a type
        "#]],
    );
    // Before Java 10 `var` is the name of a class.
    for text in ["var a, b;", "var a[];", "var[] a;"] {
        is_refused_from(&block(text), JavaVersion::JAVA_10);
    }
    let kind_of_type = |version| {
        let parsed = parsed(&block("var a;"), version);
        let mut nodes = parsed.tree.root().descendants().map(SyntaxNode::kind);
        nodes.any(|kind| kind == SyntaxKind::VarType)
    };
    assert!(!kind_of_type(JavaVersion::JAVA_9));
    assert!(kind_of_type(JavaVersion::JAVA_10));
}

#[test]
fn a_word_that_names_a_type_in_a_block_for_longer_than_elsewhere() {
    use JavaVersion as V;
    for (code, last) in [
        ("record a; record b = c; for (record d : e) ;", V::JAVA_16),
        ("final record a;", V::JAVA_15),
        ("record a, b;", V::JAVA_15),
        ("record[] a;", V::JAVA_15),
        ("for (yield a : b) ;", V::JAVA_16),
        ("for (final yield a : b) ;", V::JAVA_13),
        ("for (yield a[];;) ;", V::JAVA_13),
        ("sealed a; permits b, c;", V::JAVA_16),
        ("sealed sealed;", V::JAVA_16),
        ("final sealed sealed;", V::JAVA_14),
    ] {
        is_right_in(code, V::JAVA_8, last);
    }
}

#[test]
fn a_yield_is_a_statement_from_java_14_on() {
    use JavaVersion as V;
    for version in V::all() {
        let parsed = parsed(&block("yield a;"), version);
        assert_eq!(parsed.errors, []);
        let mut nodes = parsed.tree.root().descendants().map(SyntaxNode::kind);
        let is_statement = nodes.any(|kind| kind == SyntaxKind::YieldStmt);
        assert_eq!(is_statement, version >= V::JAVA_14, "{version}");
    }
    is_right_in("yield 1; if (a) yield b;", V::JAVA_14, V::NEWEST);
    is_right_in("yield: ; yield<A> a; yield.A b;", V::JAVA_8, V::NEWEST);
}

#[test]
fn a_variable_without_a_name() {
    let at = |code: &str, version| errors(&block(code), version);
    // At Java 8 it is a name.
    for code in [
        "int _;",
        "int _[] = {};",
        "_: ;",
        "break _;",
        "try {} catch (A _[]) {}",
    ] {
        assert_eq!(at(code, JavaVersion::JAVA_8), "", "{code}");
    }
    let code = "int _ = 1; for (int _ : a) ; try (A _ = b) {} catch (B _) {}";
    assert_eq!(at(code, JavaVersion::JAVA_8), "");
    expect![[r#"
        16..17: a variable without a name needs Java 22
    "#]]
    .assert_eq(&at(code, JavaVersion::JAVA_9));
    let later = at(code, JavaVersion::JAVA_21);
    assert_eq!(later, at(code, JavaVersion::JAVA_9));
    assert_eq!(at(code, JavaVersion::JAVA_22), "");
    blocks_have_shapes(
        &[
            "int _;",
            "int _[] = {};",
            "for (int _; ; ) ;",
            "for (int _[] : a) ;",
            "try {} catch (A _[]) {}",
            "_: break _;",
            "_ a;",
            "class _ {}",
        ],
        &expect![[r#"
            class A { { int _; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ LocalVariableStmt(LocalVariableDecl(PrimitiveType(int) VariableDeclarator(Underscore:_)) ;) })) }))
              17..17: expected `=`
            class A { { int _[] = {}; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ LocalVariableStmt(LocalVariableDecl(PrimitiveType(int) VariableDeclarator(Underscore:_ Dimension([ ]) = ArrayInitializer({ }))) ;) })) }))
              17..18: a variable without a name cannot have brackets
            class A { { for (int _; ; ) ; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ ForStmt(for ( LocalVariableDecl(PrimitiveType(int) VariableDeclarator(Underscore:_)) ; ; ) EmptyStmt(;)) })) }))
              22..22: expected `=`
            class A { { for (int _[] : a) ; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ ForEachStmt(for ( LocalVariableDecl(PrimitiveType(int) VariableDeclarator(Underscore:_ Dimension([ ]))) : NameExpr(a) ) EmptyStmt(;)) })) }))
              22..23: a variable without a name cannot have brackets
            class A { { try {} catch (A _[]) {} } }
              ClassDecl(class A ClassBody({ Initializer(Block({ TryStmt(try Block({ }) CatchClause(catch ( CatchParameter(ClassType(ClassTypePart(A)) Underscore:_ Dimension([ ])) ) Block({ }))) })) }))
              29..30: a variable without a name cannot have brackets
            class A { { _: break _; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ LabeledStmt(Underscore:_ : BreakStmt(break Underscore:_ ;)) })) }))
              12..13: `_` is a keyword, and cannot be a name
              21..22: `_` is a keyword, and cannot be a name
            class A { { _ a; } }
              ClassDecl(class A ClassBody({ Initializer(Block({ LocalVariableStmt(LocalVariableDecl(ClassType(ClassTypePart(Underscore:_)) VariableDeclarator(a)) ;) })) }))
              12..13: `_` is a keyword, and cannot be a name
            class A { { class _ {} } }
              ClassDecl(class A ClassBody({ Initializer(Block({ ClassDecl(class Underscore:_ ClassBody({ })) })) }))
              18..19: `_` is a keyword, and cannot be a name
        "#]],
    );
}

#[test]
fn a_class_in_a_block_is_an_inner_class() {
    let text = block("class B { static int c; } enum D { E { static void f() {} } }");
    expect![[r#"
        22..28: a static member of an inner class needs Java 16
        38..42: an enum in a block needs Java 16
    "#]]
    .assert_eq(&errors(&text, JavaVersion::JAVA_15));
    assert_eq!(errors(&text, JavaVersion::JAVA_16), "");
}
