//! What each comment belongs to, how it is placed, and the lines around it.

use ferrocup_java_syntax::{Comment, CommentMap, Element, Placement, check_comments};

use super::*;

/// Each comment of a text with what is said of it: its placement, what it belongs to, the node around
/// it when that is another, and the line breaks before and after it. Escaped line terminators are
/// after a `+`.
fn placed(text: &str, version: JavaVersion) -> String {
    let tree = parsed(text, version).tree;
    assert_eq!(check_comments(&tree), Ok(()));
    let mut lines = String::new();
    let count = |breaks: u32, escaped: u32| match escaped {
        0 => breaks.to_string(),
        _ => format!("{breaks}+{escaped}"),
    };
    for comment in CommentMap::new(&tree).comments() {
        let token = tree.token(comment.token).unwrap();
        let placement = match comment.placement {
            Placement::Leading => "leads",
            Placement::Trailing => "trails",
            Placement::Dangling => "dangles in",
        };
        let element = match comment.element.of(&tree).unwrap() {
            SyntaxElement::Node(node) => {
                format!("{:?} {:?}", node.kind(), node.text())
            }
            SyntaxElement::Token(token) => format!("{:?}", token.text()),
        };
        let enclosing = if comment.element == Element::Node(comment.enclosing) {
            String::new()
        } else {
            format!(" in {:?}", tree.node(comment.enclosing).unwrap().kind())
        };
        writeln!(
            lines,
            "{:?} {placement} {element}{enclosing}, lines {} and {}",
            token.text(),
            count(
                comment.line_breaks_before,
                comment.escaped_terminators_before
            ),
            count(comment.line_breaks_after, comment.escaped_terminators_after),
        )
        .unwrap();
    }
    lines
}

/// Compares what is said of the comments of some statements.
fn in_block(statements: &str, expected: &Expect) {
    let text = format!("class A {{ void m() {{{statements}}} }}");
    expected.assert_eq(&placed(&text, JavaVersion::NEWEST));
}

/// Compares what is said of the comments of a file.
fn in_file(text: &str, expected: &Expect) {
    expected.assert_eq(&placed(text, JavaVersion::NEWEST));
}

#[test]
fn a_comment_on_its_own_line_leads_the_statement_after_it() {
    in_block(
        "\n// c\nfoo();\n",
        &expect![[r#"
        "// c" leads ExprStmt "foo();" in Block, lines 1 and 1
    "#]],
    );
}

#[test]
fn a_comment_at_the_end_of_a_line_trails_what_is_before_it() {
    in_block(
        " foo(); // c\n",
        &expect![[r#"
        "// c" trails ExprStmt "foo();" in Block, lines 0 and 1
    "#]],
    );
    in_block(
        " int a = 1; /* c */\nint b = 2; ",
        &expect![[r#"
        "/* c */" trails LocalVariableStmt "int a = 1;" in Block, lines 0 and 1
    "#]],
    );
    in_block(
        " f(a, // c\nb); ",
        &expect![[r#"
        "// c" trails "," in Arguments, lines 0 and 1
    "#]],
    );
    in_block(
        " // c\nfoo(); ",
        &expect![[r#"
        "// c" trails "{" in Block, lines 0 and 1
    "#]],
    );
}

#[test]
fn a_comment_between_two_elements_of_one_line_leads_the_second() {
    in_block(
        " int a = 1; /* c */ int b = 2; ",
        &expect![[r#"
        "/* c */" leads LocalVariableStmt "int b = 2;" in Block, lines 0 and 0
    "#]],
    );
    in_block(
        " if /* c */ (x) { } ",
        &expect![[r#"
        "/* c */" leads "(" in IfClause, lines 0 and 0
    "#]],
    );
    in_block(
        " f(/* c */ a); ",
        &expect![[r#"
        "/* c */" leads NameExpr "a" in Arguments, lines 0 and 0
    "#]],
    );
    in_file(
        "public /* c */ final class A {}",
        &expect![[r#"
        "/* c */" leads "final" in Modifiers, lines 0 and 0
    "#]],
    );
}

#[test]
fn a_comment_before_a_closing_bracket_trails_the_last_element() {
    in_block(
        "\na();\n// c\n",
        &expect![[r#"
        "// c" trails ExprStmt "a();" in Block, lines 1 and 1
    "#]],
    );
    in_block(
        " f(a /* c */); ",
        &expect![[r#"
        "/* c */" trails NameExpr "a" in Arguments, lines 0 and 0
    "#]],
    );
    in_block(
        " int b = a[0 /* c */]; ",
        &expect![[r#"
        "/* c */" trails LiteralExpr "0" in IndexStep, lines 0 and 0
    "#]],
    );
}

#[test]
fn a_comment_alone_in_brackets_dangles() {
    in_block(
        "\n// c\n",
        &expect![[r#"
        "// c" dangles in Block "{\n// c\n}", lines 1 and 1
    "#]],
    );
    in_block(
        " // c\n",
        &expect![[r#"
        "// c" dangles in Block "{ // c\n}", lines 0 and 1
    "#]],
    );
    in_block(
        " f(/* c */); ",
        &expect![[r#"
        "/* c */" dangles in Arguments "(/* c */)", lines 0 and 0
    "#]],
    );
    in_block(
        " int[] b = new int[/* c */]{/* d */ /* e */}; ",
        &expect![[r#"
            "/* c */" dangles in Dimension "[/* c */]", lines 0 and 0
            "/* d */" dangles in ArrayInitializer "{/* d */ /* e */}", lines 0 and 0
            "/* e */" dangles in ArrayInitializer "{/* d */ /* e */}", lines 0 and 0
        "#]],
    );
    in_file(
        "class A { /** c */ }",
        &expect![[r#"
        "/** c */" dangles in ClassBody "{ /** c */ }", lines 0 and 0
    "#]],
    );
}

#[test]
fn a_file_of_only_comments_holds_them() {
    in_file(
        "// c\n\n/* d */ /** e */\n",
        &expect![[r#"
        "// c" dangles in CompilationUnit "// c\n\n/* d */ /** e */\n", lines 0 and 2
        "/* d */" dangles in CompilationUnit "// c\n\n/* d */ /** e */\n", lines 2 and 0
        "/** e */" dangles in CompilationUnit "// c\n\n/* d */ /** e */\n", lines 0 and 1
    "#]],
    );
    in_file(
        "/* c */",
        &expect![[r#"
        "/* c */" dangles in CompilationUnit "/* c */", lines 0 and 0
    "#]],
    );
}

#[test]
fn a_comment_at_the_edge_of_a_file_belongs_to_the_declaration_inside() {
    in_file(
        "// c\n\nclass A {} // d\n// e",
        &expect![[r#"
        "// c" leads ClassDecl "class A {}" in CompilationUnit, lines 0 and 2
        "// d" trails ClassDecl "class A {}" in CompilationUnit, lines 0 and 1
        "// e" trails ClassDecl "class A {}" in CompilationUnit, lines 1 and 0
    "#]],
    );
}

#[test]
fn a_documentation_comment_leads_what_follows_it() {
    in_file(
        "class A { int x; /** y */\n int y; }",
        &expect![[r#"
        "/** y */" leads FieldDecl "int y;" in ClassBody, lines 0 and 1
    "#]],
    );
    in_file(
        "class A { int x; /** stray */ }",
        &expect![[r#"
        "/** stray */" trails FieldDecl "int x;" in ClassBody, lines 0 and 0
    "#]],
    );
    in_block(
        " foo(); /** c */\nbar(); ",
        &expect![[r#"
        "/** c */" leads ExprStmt "bar();" in Block, lines 0 and 1
    "#]],
    );
}

#[test]
fn a_line_of_three_slashes_is_documentation_from_java_23() {
    let text = "class A { int x; /// y\n int y; }";
    let expected = expect![[r#"
        "/// y" trails FieldDecl "int x;" in ClassBody, lines 0 and 1
    "#]];
    expected.assert_eq(&placed(text, JavaVersion::JAVA_22));
    let expected = expect![[r#"
        "/// y" leads FieldDecl "int y;" in ClassBody, lines 0 and 1
    "#]];
    expected.assert_eq(&placed(text, JavaVersion::JAVA_23));
}

#[test]
fn comments_side_by_side_stay_in_the_order_of_the_file() {
    in_block(
        " a(); /* c */ /* d */ // e\n// f\nb(); ",
        &expect![[r#"
        "/* c */" trails ExprStmt "a();" in Block, lines 0 and 0
        "/* d */" trails ExprStmt "a();" in Block, lines 0 and 0
        "// e" trails ExprStmt "a();" in Block, lines 0 and 1
        "// f" leads ExprStmt "b();" in Block, lines 1 and 1
    "#]],
    );
    in_file(
        "class A { int x; /* c */ /** d */ // e\n int y; }",
        &expect![[r#"
            "/* c */" trails FieldDecl "int x;" in ClassBody, lines 0 and 0
            "/** d */" leads FieldDecl "int y;" in ClassBody, lines 0 and 0
            "// e" leads FieldDecl "int y;" in ClassBody, lines 0 and 1
        "#]],
    );
}

#[test]
fn a_comment_that_spans_lines_ends_the_line() {
    in_block(
        " a(); /* c\n */ /* d */ b(); ",
        &expect![[r#"
        "/* c\n */" leads ExprStmt "b();" in Block, lines 0 and 0
        "/* d */" leads ExprStmt "b();" in Block, lines 0 and 0
    "#]],
    );
}

#[test]
fn each_line_ending_is_one_line_break() {
    let text = "class A { int x; // c\n\n\n/* d */\n int y; }";
    in_file(
        text,
        &expect![[r#"
        "// c" trails FieldDecl "int x;" in ClassBody, lines 0 and 3
        "/* d */" leads FieldDecl "int y;" in ClassBody, lines 3 and 1
    "#]],
    );
    for ending in ["\r", "\r\n"] {
        let other = text.replace('\n', ending);
        let newest = JavaVersion::NEWEST;
        assert_eq!(placed(&other, newest), placed(text, newest));
    }
}

/// What is after the comment is on its line of the file, and is code (JLS 3.4).
#[test]
fn an_escaped_line_terminator_ends_a_comment_and_is_no_line_break() {
    let escape = format!("{}u000a", '\\');
    in_block(
        &format!(" a(); // c{escape} b(); "),
        &expect![[r#"
        "// c" trails ExprStmt "a();" in Block, lines 0 and 0+1
    "#]],
    );
    in_block(
        &format!(" a(); // c{escape}\n b(); "),
        &expect![[r#"
        "// c" trails ExprStmt "a();" in Block, lines 0 and 1+1
    "#]],
    );
    in_block(
        &format!(" a(); /* c */ // d{escape} b(); "),
        &expect![[r#"
            "/* c */" leads ExprStmt "b();" in Block, lines 0 and 0
            "// d" leads ExprStmt "b();" in Block, lines 0 and 0+1
        "#]],
    );
    in_block(
        &format!(" a();{escape}/* c */ b(); "),
        &expect![[r#"
        "/* c */" leads ExprStmt "b();" in Block, lines 0+1 and 0
    "#]],
    );
}

#[test]
fn a_bracket_or_a_comment_written_with_escapes_is_one() {
    let [open, close, slash] = ["7b", "7d", "2f"].map(|digits| format!("{}u00{digits}", '\\'));
    in_file(
        &format!("class A {open} /* c */ }}"),
        &expect![[r#"
        "/* c */" dangles in ClassBody "\\u007b /* c */ }", lines 0 and 0
    "#]],
    );
    in_file(
        &format!("class A {{ /* c */ {close}"),
        &expect![[r#"
        "/* c */" dangles in ClassBody "{ /* c */ \\u007d", lines 0 and 0
    "#]],
    );
    let text = format!("class A {{ int x; /{slash}/ c\n int y; }}");
    in_file(
        &text,
        &expect![[r#"
        "/\\u002f/ c" leads FieldDecl "int y;" in ClassBody, lines 0 and 1
    "#]],
    );
}

#[test]
fn a_comment_after_a_blank_first_line_has_one_line_break_before_it() {
    in_file(
        "\n// c\nclass A {}",
        &expect![[r#"
        "// c" leads ClassDecl "class A {}" in CompilationUnit, lines 1 and 1
    "#]],
    );
}

#[test]
fn a_comment_in_code_with_an_error_is_placed_too() {
    in_file(
        "class A { int = /* c */ ; // d\n # // e\n",
        &expect![[r#"
        "/* c */" leads ";" in FieldDecl, lines 0 and 0
        "// d" trails ClassDecl "class A { int = /* c */ ;" in CompilationUnit, lines 0 and 1
        "// e" trails ClassDecl "class A { int = /* c */ ;" in CompilationUnit, lines 0 and 1
    "#]],
    );
    in_file(
        "class A { /* c */ # /* d */ }",
        &expect![[r#"
        "/* c */" dangles in ClassBody "{ /* c */ # /* d */ }", lines 0 and 0
        "/* d */" dangles in ClassBody "{ /* c */ # /* d */ }", lines 0 and 0
    "#]],
    );
}

#[test]
fn the_map_finds_a_comment_by_what_it_belongs_to() {
    let tree = parsed(
        "// a\n// b\nclass C { /* d */ } // e\n",
        JavaVersion::NEWEST,
    )
    .tree;
    let map = CommentMap::new(&tree);
    let texts = |comments: &[Comment]| {
        let texts = comments
            .iter()
            .map(|comment| tree.token(comment.token).unwrap().text());
        texts.collect::<Vec<_>>()
    };
    let class = tree.root().first_child().unwrap();
    assert_eq!(texts(map.leading(class)), ["// a", "// b"]);
    assert_eq!(texts(map.trailing(class)), ["// e"]);
    assert_eq!(texts(map.dangling(class.id())), [""; 0]);
    assert_eq!(texts(map.leading(class.first_token())), [""; 0]);
    let body = map.comments().get(2).unwrap().enclosing;
    assert_eq!(texts(map.dangling(body)), ["/* d */"]);
    assert_eq!(map.get(class.first_token().id()), None);
}
