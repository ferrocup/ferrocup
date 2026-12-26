//! What a comment belongs to, in trees that are parsed from Java. What is said of javac was seen by
//! running the javac of Java 8 to 27, or of some of them.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose texts can always be parsed"
)]

use std::sync::Arc;

use ferrocup_java_parser::parse;
use ferrocup_java_syntax::{
    DocCommentForm, DocCommentTokens, SyntaxToken, SyntaxTree, check, doc_comment, doc_comments,
};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

/// The tree of a text that has no error.
fn tree(text: &str, version: JavaVersion) -> SyntaxTree {
    let text = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
    let parsed = parse(&text, version).unwrap();
    assert_eq!(parsed.errors, [], "{}", text.as_str());
    assert_eq!(check(&parsed.tree), Ok(()));
    parsed.tree
}

/// The text of each token of a comment.
fn texts(comment: DocCommentTokens, tree: &SyntaxTree) -> Vec<&str> {
    let texts: Vec<_> = comment.tokens(tree).map(SyntaxToken::text).collect();
    let form = if texts.iter().all(|text| text.starts_with("///")) {
        DocCommentForm::Markdown
    } else {
        DocCommentForm::Traditional
    };
    assert_eq!(comment.form(), form);
    let token = |id| tree.token(id).unwrap();
    let range = comment.range(tree);
    assert_eq!(token(comment.first()).range().start(), range.start());
    assert_eq!(token(comment.last()).range().end(), range.end());
    texts
}

/// The text of each declaration that has a documentation comment, and that of the comment's tokens.
fn documented(text: &str, version: JavaVersion) -> Vec<(String, Vec<String>)> {
    let tree = tree(text, version);
    let nodes = tree.nodes().filter_map(|node| {
        let comment = doc_comment(node.id(), &tree)?;
        let lines = texts(comment, &tree).into_iter().map(str::to_owned);
        Some((node.text().to_owned(), lines.collect()))
    });
    nodes.collect()
}

/// Checks which declarations of a text have which documentation comment, at the newest version.
#[track_caller]
fn documents(text: &str, expected: &[(&str, &[&str])]) {
    documents_at(text, JavaVersion::NEWEST, expected);
}

#[track_caller]
fn documents_at(text: &str, version: JavaVersion, expected: &[(&str, &[&str])]) {
    let found = documented(text, version);
    let found: Vec<(&str, Vec<&str>)> = found
        .iter()
        .map(|(node, lines)| (node.as_str(), lines.iter().map(String::as_str).collect()))
        .collect();
    let expected: Vec<(&str, Vec<&str>)> = expected
        .iter()
        .map(|(node, lines)| (*node, lines.to_vec()))
        .collect();
    assert_eq!(found, expected, "{text} at {version}");
}

#[test]
fn the_last_documentation_comment_before_a_declaration_documents_it() {
    let method = "void m() {}";
    documents(
        "class A { /** a */ /** b */ void m() {} }",
        &[(method, &["/** b */"])],
    );
    documents(
        "class A { /** a */ /* x */ void m() {} }",
        &[(method, &["/** a */"])],
    );
    documents(
        "class A { /** a */ // y\n void m() {} }",
        &[(method, &["/** a */"])],
    );
    documents(
        "class A {\n/// a\n/** b */\nvoid m() {} }",
        &[(method, &["/** b */"])],
    );
    documents(
        "class A {\n/** a */\n/// b\nvoid m() {} }",
        &[(method, &["/// b"])],
    );
    documents(
        "class A { int x; /** y */\n int y; }",
        &[("int y;", &["/** y */"])],
    );
    documents(
        "class A { /** a */ int a, b; }",
        &[("int a, b;", &["/** a */"])],
    );
}

#[test]
fn a_comment_after_the_first_token_of_a_declaration_does_not_document_it() {
    documents(
        "class A { /** a */ @B void m() {} }",
        &[("@B void m() {}", &["/** a */"])],
    );
    documents(
        "class A { /** a */ <X> void m() {} }",
        &[("<X> void m() {}", &["/** a */"])],
    );
    for text in [
        "class A { @B /** a */ void m() {} }",
        "class A { public /** a */ void m() {} }",
        "class A { <X> /** a */ void m() {} }",
        "class A { /** a */ ; void m() {} }",
        "class A { int x; /** a */ }",
        "class A {} /** a */",
    ] {
        documents(text, &[]);
    }
}

#[test]
fn each_kind_of_declaration_can_be_documented() {
    let a = &["/** a */"][..];
    for declaration in [
        "package b;",
        "@B package b;",
        "module b { }",
        "open module b { }",
        "class B { }",
        "interface B { }",
        "enum B { }",
        "record B() { }",
        "@interface B { }",
        "int b;",
        "void b() { }",
    ] {
        documents(&format!("/** a */ {declaration}"), &[(declaration, a)]);
    }
    for (before, declaration, after) in [
        ("class B {", "B() { }", "}"),
        ("record B() {", "B { }", "}"),
        ("@interface B {", "int b() default 1;", "}"),
        ("enum B {", "C", "}"),
        ("enum B { C,", "D { }", "}"),
        ("class B { void b() {", "class C { }", "} }"),
        ("class B { void b() {", "final class C { }", "} }"),
        ("class B { void b() {", "enum C { }", "} }"),
        ("class B { void b() {", "interface C { }", "} }"),
        ("class B { void b() {", "record C() { }", "} }"),
        ("class B { Object b = new C() {", "int c;", "}; }"),
    ] {
        let text = format!("{before} /** a */ {declaration} {after}");
        documents(&text, &[(declaration, a)]);
    }
}

#[test]
fn nothing_else_can_be_documented() {
    for text in [
        "/** a */ import b.C;",
        "module b { /** a */ requires c; }",
        "record B(/** a */ int b) { }",
        "class B { void b(/** a */ int b) { } }",
        "class B { void b() { /** a */ int b = 1; } }",
        "class B { void b() { /** a */ b(); } }",
        "class B { /** a */ { } }",
        "class B { /** a */ static { } }",
        "class B</** a */ C> { }",
        "enum B { ; /** a */ }",
        "/** a */",
    ] {
        documents(text, &[]);
    }
}

#[test]
fn an_empty_block_comment_is_no_documentation() {
    documents("/**/ class A {}", &[]);
    documents("/***/ class A {}", &[("class A {}", &["/***/"])]);
    // The first is no documentation, so the second one is not hidden, nor is one before it.
    documents("/** a */ /**/ class A {}", &[("class A {}", &["/** a */"])]);
}

/// The javac of Java 8 to 20 agrees. That of Java 21 to 27 gives the class the comment before the
/// first `;` of a file, and not the one after it. In the body of a class each agrees.
#[test]
fn a_comment_before_a_stray_semicolon_documents_nothing() {
    documents("/** a */ ; class A {}", &[]);
    documents(
        "/** a */ ; /** b */ class A {}",
        &[("class A {}", &["/** b */"])],
    );
    documents("; /** b */ class A {}", &[("class A {}", &["/** b */"])]);
    documents(
        "package a; ; /** b */ class A {}",
        &[("class A {}", &["/** b */"])],
    );
}

#[test]
fn a_later_declaration_of_a_file_is_documented_as_the_first_is() {
    documents(
        "/** a */ class A {} /** b */ public class B {} /** c */ int c;",
        &[
            ("class A {}", &["/** a */"]),
            ("public class B {}", &["/** b */"]),
            ("int c;", &["/** c */"]),
        ],
    );
    documents("class A {} public /** b */ class B {}", &[]);
}

/// The javac of Java 25 to 27 gives it the comment here, and in no other place.
#[test]
fn a_comment_after_the_modifiers_of_a_method_outside_a_class_does_not_document_it() {
    documents("public /** a */ void m() {}", &[]);
    documents("class A {} static final /** a */ int b;", &[]);
}

#[test]
fn a_run_of_lines_is_one_comment_until_a_line_is_blank_or_something_else_is_there() {
    let int_b = "int b;";
    for (lines, expected) in [
        ("/// a\n/// b\n", &["/// a", "/// b"][..]),
        ("/// a\n\n/// b\n", &["/// b"]),
        ("/// a\n  \t\n/// b\n", &["/// b"]),
        ("/// a\n//\n/// b\n", &["/// b"]),
        ("/// a\n/* c */\n/// b\n", &["/// b"]),
        ("/// a\n/* c */ /// b\n", &["/// b"]),
        ("/// a\n/** c */ /// b\n", &["/// b"]),
        ("/// a\n   ///\n/// b\n", &["/// a", "///", "/// b"]),
        ("/// a\n\t/// b\n", &["/// a", "/// b"]),
        ("/// a\r\n/// b\r/// c\n", &["/// a", "/// b", "/// c"]),
        ("/// a\n//// b\n", &["/// a", "//// b"]),
        ("///\n", &["///"]),
        ("/// a\n/// b\n\n// c\n\n", &["/// a", "/// b"]),
        // It starts after code, which javac does not look at.
        ("int c; /// a\n/// b\n", &["/// a", "/// b"]),
    ] {
        documents(
            &format!("class A {{\n{lines}{int_b} }}"),
            &[(int_b, expected)],
        );
    }
}

#[test]
fn a_line_terminator_that_is_an_escape_counts_in_a_run() {
    let escape = format!("{}u000a", '\\');
    documents(
        &format!("/// a{escape}/// b\nclass A {{}}"),
        &[("class A {}", &["/// a", "/// b"])],
    );
    documents(
        &format!("/// a\n{escape}/// b\nclass A {{}}"),
        &[("class A {}", &["/// b"])],
    );
}

#[test]
fn lines_are_documentation_from_java_23() {
    let text = "/** a */\n/// b\n/// c\nclass A {}";
    for version in JavaVersion::all() {
        let tree = tree(text, version);
        let all: Vec<_> = doc_comments(&tree)
            .into_iter()
            .map(|comment| texts(comment, &tree))
            .collect();
        // Before Java 23 they are `//` comments between the class and its comment.
        if version >= JavaVersion::JAVA_23 {
            documents_at(text, version, &[("class A {}", &["/// b", "/// c"])]);
            assert_eq!(all, [vec!["/** a */"], vec!["/// b", "/// c"]]);
        } else {
            documents_at(text, version, &[("class A {}", &["/** a */"])]);
            assert_eq!(all, [["/** a */"]]);
        }
    }
}

#[test]
fn every_documentation_comment_is_given_whatever_it_documents() {
    let text = "/** a */ /// b\n/// c\n\n/// d\npackage e; /// f\n/** g */ /**/ // h\n/// i\nclass J { \
                void k(/** l */ int m) { /** n */ } } /// o";
    let tree = tree(text, JavaVersion::NEWEST);
    let all: Vec<_> = doc_comments(&tree)
        .into_iter()
        .map(|comment| texts(comment, &tree).join("|"))
        .collect();
    assert_eq!(
        all,
        [
            "/** a */",
            "/// b|/// c",
            "/// d",
            "/// f",
            "/** g */",
            "/// i",
            "/** l */",
            "/** n */",
            "/// o"
        ]
    );
}
