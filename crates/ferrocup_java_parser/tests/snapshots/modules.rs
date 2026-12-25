//! Module declarations (JLS 7.7).

use std::fmt::Write as _;

use expect_test::expect;
use ferrocup_java_syntax::SyntaxElement;
use ferrocup_java_version::JavaVersion;

use super::{errors, parsed, shape};

fn shapes(texts: &[&str]) -> String {
    let mut all = String::new();
    for text in texts {
        writeln!(all, "{text}").unwrap();
        let tree = parsed(text, JavaVersion::NEWEST).tree;
        writeln!(all, "  {}", shape(SyntaxElement::Node(tree.root()))).unwrap();
        for error in errors(text, JavaVersion::NEWEST).lines() {
            writeln!(all, "  {error}").unwrap();
        }
    }
    all
}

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
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({ Error(;) Error(int b) Error(;) Error(class C { ; } requires d) Error(;) })))
          11..12: expected a directive of the module, found `;`
          13..16: expected a directive of the module, found `int`
          20..25: expected a directive of the module, found `class`
        module a { b; uses c }
          CompilationUnit(ModuleDecl(ModuleKw:module Name(a) ModuleBody({ Error(b) Error(;) UsesDirective(UsesKw:uses Name(c)) })))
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
