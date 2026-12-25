//! The core on its own, with small grammars made for the tests.

use std::fmt::Write as _;
use std::sync::Arc;
use std::thread;

use expect_test::{Expect, expect};
use ferrocup_java_lexer::lex;
use ferrocup_java_syntax::SyntaxKind::{
    CompilationUnit, Eof, Error, Identifier, LParen, Plus, RParen, Semi,
};
use ferrocup_java_syntax::{STACK_SIZE, SyntaxTree, WalkEvent, check};

use super::*;

/// Runs a grammar on a text, inside a compilation unit, and gives the tree and the errors.
fn run(text: &str, grammar: impl FnOnce(&mut Parser)) -> (SyntaxTree, Vec<SyntaxError>) {
    run_at(JavaVersion::NEWEST, text, grammar)
}

/// The same, at a version.
pub(crate) fn run_at(
    version: JavaVersion,
    text: &str,
    grammar: impl FnOnce(&mut Parser),
) -> (SyntaxTree, Vec<SyntaxError>) {
    let text = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
    let lexed = lex(&text, version);
    let mut parser = Parser::new(&text, &lexed, version);
    let root = parser.start();
    grammar(&mut parser);
    parser.bump(Eof);
    root.finish(&mut parser, CompilationUnit);
    let output = parser.finish();
    let tree = crate::events::build(output.events, text, lexed, version).unwrap();
    assert_eq!(check(&tree), Ok(()));
    (tree, output.errors)
}

fn prints(text: &str, grammar: impl FnOnce(&mut Parser), expected: &Expect) {
    let (tree, errors) = run(text, grammar);
    let mut printed = format!("{tree:?}");
    for error in errors {
        writeln!(printed, "{}: {}", error.range, error.kind).unwrap();
    }
    expected.assert_eq(&printed);
}

/// How many levels a tree has.
fn depth(tree: &SyntaxTree) -> usize {
    let mut depth = 0;
    let mut deepest = 0;
    for event in tree.root().walk() {
        match event {
            WalkEvent::Enter(_) => depth += 1,
            WalkEvent::Leave(_) => depth -= 1,
        }
        deepest = deepest.max(depth);
    }
    deepest
}

/// `(` a group `)`, or a name.
fn group(parser: &mut Parser) {
    let node = parser.start();
    if parser.eat(LParen) {
        group(parser);
        parser.expect(RParen);
    } else {
        parser.eat(Identifier);
    }
    node.finish(parser, Error);
}

/// Names with a `+` after each, every one around the one before.
fn sums(parser: &mut Parser) {
    let node = parser.start();
    parser.bump(Identifier);
    let mut last = node.finish(parser, Error);
    while parser.at(Plus)
        && let Some(inner) = last
    {
        let node = parser.wrap(inner);
        parser.eat(Plus);
        last = node.finish(parser, Error);
    }
}

#[test]
fn a_node_goes_around_one_that_is_finished() {
    prints(
        "a + /**/ + b",
        |parser| {
            sums(parser);
            group(parser);
        },
        &expect![[r#"
            CompilationUnit!@0..12
              Error!@0..10
                Error!@0..3
                  Error!@0..1
                    Identifier@0..1 "a"
                  Whitespace@1..2 " "
                  Plus@2..3 "+"
                Whitespace@3..4 " "
                BlockComment@4..8 "/**/"
                Whitespace@8..9 " "
                Plus@9..10 "+"
              Whitespace@10..11 " "
              Error!@11..12
                Identifier@11..12 "b"
              Eof@12..12 ""
        "#]],
    );
}

#[test]
fn a_node_with_no_token_is_given_up() {
    prints(
        ";",
        |parser| {
            let outer = parser.start();
            let inner = parser.start();
            assert!(inner.finish(parser, Error).is_none());
            parser.bump(Semi);
            let last = parser.start();
            assert!(last.finish(parser, Error).is_none());
            assert!(outer.finish(parser, Error).is_some());
        },
        &expect![[r#"
            CompilationUnit!@0..1
              Error!@0..1
                Semi@0..1 ";"
              Eof@1..1 ""
        "#]],
    );
}

#[test]
fn one_mistake_gets_one_error() {
    prints(
        "a a ; ;",
        |parser| {
            let node = parser.start();
            parser.bump(Identifier);
            parser.expect(Plus);
            parser.expect(Semi);
            parser.skip_until(TokenSet::new(&[Semi]), Expected::Name);
            parser.expect(Semi);
            // A token was read in the ordinary way, so this is another mistake.
            parser.expect(Plus);
            parser.expect(Semi);
            node.finish(parser, Error);
        },
        &expect![[r#"
            CompilationUnit!@0..7
              Error!@0..7
                Identifier@0..1 "a"
                Whitespace@1..2 " "
                Error!@2..3
                  Identifier@2..3 "a"
                Whitespace@3..4 " "
                Semi@4..5 ";"
                Whitespace@5..6 " "
                Semi@6..7 ";"
              Eof@7..7 ""
            1..1: expected `+`
            5..5: expected `+`
        "#]],
    );
}

#[test]
fn nothing_is_added_where_the_lexer_reported_an_error() {
    for text in ["a # ;", "a '';", "a /*"] {
        let (_, errors) = run(text, |parser| {
            let node = parser.start();
            parser.bump(Identifier);
            parser.expect(Plus);
            parser.skip_until(TokenSet::default(), Expected::Name);
            node.finish(parser, Error);
        });
        assert_eq!(errors.len(), 1, "{text}: {errors:?}");
        assert!(matches!(errors[0].kind, SyntaxErrorKind::Lex(_)));
    }
    // The lexer's error is behind the parser here, so it is about another mistake.
    let (_, errors) = run("a # a ;", |parser| {
        let node = parser.start();
        parser.bump(Identifier);
        parser.bump(Identifier);
        parser.expect(Plus);
        parser.bump(Semi);
        node.finish(parser, Error);
    });
    assert_eq!(errors.len(), 2);
}

#[test]
fn a_group_in_brackets_is_skipped_whole() {
    prints(
        "(;[;);({ ;",
        |parser| {
            let node = parser.start();
            parser.skip_until(TokenSet::new(&[Semi]), Expected::Name);
            parser.bump(Semi);
            // Nothing closes these, so each is a token like any other.
            parser.skip_until(TokenSet::new(&[Semi]), Expected::Name);
            parser.bump(Semi);
            node.finish(parser, Error);
        },
        &expect![[r#"
            CompilationUnit!@0..10
              Error!@0..10
                Error!@0..5
                  LParen@0..1 "("
                  Semi@1..2 ";"
                  LBracket@2..3 "["
                  Semi@3..4 ";"
                  RParen@4..5 ")"
                Semi@5..6 ";"
                Error!@6..8
                  LParen@6..7 "("
                  LBrace@7..8 "{"
                Whitespace@8..9 " "
                Semi@9..10 ";"
              Eof@10..10 ""
            0..1: expected a name, found `(`
            6..7: expected a name, found `(`
        "#]],
    );
}

#[test]
fn a_loop_that_reads_nothing_is_a_bug_that_ends() {
    let looped = || {
        run("a b", |parser| {
            let mut progress = Parser::progress();
            while progress.goes_on(parser) {}
        })
    };
    if cfg!(debug_assertions) {
        assert!(thread::spawn(move || drop(looped())).join().is_err());
    } else {
        let (tree, errors) = looped();
        assert_eq!(tree.nodes().len(), 3);
        assert_eq!(errors.len(), 1);
    }
}

/// Runs a grammar on a thread with the stack that the parser is promised.
fn on_the_stack(work: impl FnOnce() + Send + 'static) {
    thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(work)
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn a_node_is_read_up_to_the_limit_and_not_past_it() {
    on_the_stack(|| {
        // The root is one level, and the name in the middle is one more.
        let nested = |count: usize| format!("{}a{}", "(".repeat(count), ")".repeat(count));
        let (tree, errors) = run(&nested(NESTING_LIMIT - 3), group);
        assert_eq!(errors, []);
        assert_eq!(depth(&tree), NESTING_LIMIT - 1);

        for more in [2, 1, 0] {
            let text = nested(NESTING_LIMIT - more);
            let (tree, errors) = run(&text, group);
            assert_eq!(depth(&tree), NESTING_LIMIT);
            // The refused node would have been the one after the root and the ones that fit.
            let at = Offset::from_usize(NESTING_LIMIT - 2).unwrap();
            let [error] = errors[..] else {
                panic!("{errors:?}")
            };
            assert_eq!(error.kind, SyntaxErrorKind::TooDeep);
            assert_eq!(error.range.start(), at);
            // The rest of the file is in the last error node.
            let last = tree.nodes().last().unwrap();
            assert_eq!(last.range().start(), at);
            assert_eq!(last.range().end().to_usize(), text.len());
        }
    });
}

#[test]
fn a_node_that_is_put_around_others_counts_what_is_in_it() {
    on_the_stack(|| {
        let chain = |count: usize| format!("a{} b", " +".repeat(count));
        let (tree, errors) = run(&chain(NESTING_LIMIT - 3), |parser| {
            sums(parser);
            group(parser);
        });
        assert_eq!(errors, []);
        assert_eq!(depth(&tree), NESTING_LIMIT - 1);

        let (tree, errors) = run(&chain(NESTING_LIMIT - 2), |parser| {
            sums(parser);
            group(parser);
        });
        assert_eq!(depth(&tree), NESTING_LIMIT - 1);
        let kinds: Vec<_> = errors.iter().map(|error| error.kind).collect();
        assert_eq!(kinds, [SyntaxErrorKind::TooDeep]);
        assert_eq!(errors[0].range.start(), Offset::new(0));
    });
}

#[test]
fn a_declaration_that_is_refused_is_not_read() {
    /// Nodes around a declaration, which starts with tokens that are read without a look at them.
    fn around(parser: &mut Parser) {
        let node = parser.start();
        parser.bump(LParen);
        if parser.at(LParen) {
            around(parser);
        } else {
            crate::grammar::import_declaration(parser);
        }
        parser.expect(RParen);
        node.finish(parser, Error);
    }
    on_the_stack(|| {
        for count in NESTING_LIMIT - 6..NESTING_LIMIT + 2 {
            let text = format!("{}import a.b;{}", "(".repeat(count), ")".repeat(count));
            let (tree, errors) = run(&text, around);
            assert!(depth(&tree) <= NESTING_LIMIT);
            // The import and its name are two levels more.
            let fits = count <= NESTING_LIMIT - 4;
            let kinds: Vec<_> = errors.iter().map(|error| error.kind).collect();
            let expected = [SyntaxErrorKind::TooDeep];
            assert_eq!(kinds, expected[usize::from(fits)..], "{count}");
        }
    });
}

#[test]
fn code_that_is_nested_too_deeply_is_reported_once() {
    /// A group with a node around each one.
    fn twice(parser: &mut Parser) {
        let node = parser.start();
        if parser.eat(LParen) {
            twice(parser);
            parser.expect(RParen);
        } else {
            parser.eat(Identifier);
        }
        if let Some(inner) = node.finish(parser, Error) {
            parser.wrap(inner).finish(parser, Error);
        }
    }
    on_the_stack(|| {
        let text = format!("{}a{}", "(".repeat(800), ")".repeat(800));
        let (tree, errors) = run(&text, twice);
        assert!(depth(&tree) <= NESTING_LIMIT);
        let kinds: Vec<_> = errors.iter().map(|error| error.kind).collect();
        assert_eq!(kinds, [SyntaxErrorKind::TooDeep]);
        assert_eq!(
            errors[0].range.end(),
            Offset::from_usize(errors[0].range.start().to_usize() + 1).unwrap()
        );
    });
}

#[test]
fn a_node_that_is_refused_at_the_end_of_the_file_is_reported_only_when_it_holds_something() {
    on_the_stack(|| {
        let open = "(".repeat(NESTING_LIMIT - 2);
        let (_, errors) = run(&open, group);
        let kinds: Vec<_> = errors.iter().map(|error| error.kind).collect();
        assert_eq!(
            kinds,
            [SyntaxErrorKind::Expected {
                expected: Expected::Token(RParen),
                found: None
            }]
        );

        // Each node only goes around the one before.
        let (_, errors) = run("a", |parser| {
            let node = parser.start();
            parser.bump(Identifier);
            let mut last = node.finish(parser, Error);
            while let Some(inner) = last {
                last = parser.wrap(inner).finish(parser, Error);
            }
        });
        let kinds: Vec<_> = errors.iter().map(|error| error.kind).collect();
        assert_eq!(kinds, [SyntaxErrorKind::TooDeep]);
    });
}
