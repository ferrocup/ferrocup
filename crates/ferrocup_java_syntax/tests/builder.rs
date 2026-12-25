//! What the builder refuses, and what it promises of a tree that it gives.
#![expect(
    clippy::unwrap_used,
    reason = "a helper of tests, whose input is always right"
)]

mod common;

use std::sync::Arc;

use ferrocup_java_lexer::{LexError, LexErrorKind, Lexed, Token, TokenKind};
use ferrocup_java_syntax::SyntaxKind::{
    ClassKw, CompilationUnit, Eof, Error, Identifier, Minus, Name, NonSealedKw, PackageDecl,
    PackageKw, RecordKw, SealedKw, Semi, Underscore, Whitespace,
};
use ferrocup_java_syntax::{BuildError, SyntaxKind, check};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};
use proptest::prelude::*;
use proptest::sample::select;

use common::Call::{self, Finish, Mark, Start, Take};
use common::{build, build_lexed};

fn range(start: u32, end: u32) -> TextRange {
    TextRange::new(Offset::new(start), Offset::new(end)).unwrap()
}

/// Checks that the builder refuses these calls, and gives the error whatever is called after them.
fn refuses(text: &str, calls: &[Call], expected: BuildError) {
    let error = |calls: &[Call]| build(text, JavaVersion::NEWEST, calls).err();
    assert_eq!(error(calls), Some(expected), "{calls:?}");
    if !matches!(
        expected,
        BuildError::UnfinishedNodes(_) | BuildError::NotOneRoot
    ) {
        let more = [calls, &[Finish, Mark, Take(Eof), Start(ClassKw)]].concat();
        assert_eq!(error(&more), Some(expected), "{more:?}");
    }
}

#[test]
fn tokens_that_do_not_cover_the_text_are_refused() {
    use TokenKind::{Eof as End, Identifier as Word};
    // The text is one character of two bytes and one of one.
    let refused = |tokens: &[(TokenKind, u32, u32)]| {
        let text = Arc::new(SourceText::from_string("éa".to_owned()).unwrap());
        let tokens = tokens
            .iter()
            .map(|&(kind, start, end)| Token {
                kind,
                range: range(start, end),
            })
            .collect();
        let lexed = Lexed {
            tokens,
            errors: Vec::new(),
        };
        let calls = [Start(CompilationUnit), Take(Eof), Finish];
        build_lexed(text, lexed, JavaVersion::NEWEST, &calls).unwrap_err()
    };
    let uncovered = |start, end| BuildError::TokensDoNotCover(range(start, end));
    assert_eq!(refused(&[(Word, 2, 3), (End, 3, 3)]), uncovered(2, 3));
    assert_eq!(
        refused(&[(Word, 0, 3), (Word, 2, 3), (End, 3, 3)]),
        uncovered(2, 3)
    );
    assert_eq!(
        refused(&[(Word, 0, 1), (Word, 1, 3), (End, 3, 3)]),
        uncovered(0, 1)
    );
    assert_eq!(refused(&[(Word, 0, 2), (End, 2, 2)]), uncovered(2, 2));
    assert_eq!(refused(&[(Word, 0, 3), (End, 2, 2)]), uncovered(2, 2));
    assert_eq!(refused(&[(Word, 0, 4), (End, 4, 4)]), uncovered(0, 4));

    assert_eq!(refused(&[]), BuildError::NoEndOfFile);
    assert_eq!(refused(&[(Word, 0, 3)]), BuildError::NoEndOfFile);
    assert_eq!(
        refused(&[(Word, 0, 2), (End, 2, 3)]),
        BuildError::NoEndOfFile
    );
    assert_eq!(
        refused(&[(Word, 0, 3), (End, 3, 3), (End, 3, 3)]),
        BuildError::NoEndOfFile
    );
    assert_eq!(
        refused(&[(Word, 0, 0), (Word, 0, 3), (End, 3, 3)]),
        BuildError::NoEndOfFile
    );
}

#[test]
fn a_node_opened_with_the_kind_of_a_token_is_refused() {
    refuses("", &[Start(ClassKw)], BuildError::NotANodeKind(ClassKw));
}

#[test]
fn a_token_taken_as_a_kind_it_does_not_have_is_refused() {
    let wrong = |text: &str, before: &[Call], kind, start, end| {
        let calls = [
            &[Start(CompilationUnit), Start(Error)],
            before,
            &[Take(kind)],
        ]
        .concat();
        let range = range(start, end);
        refuses(text, &calls, BuildError::WrongTokenKind { kind, range });
    };
    wrong("a", &[], ClassKw, 0, 1);
    wrong("a", &[], Error, 0, 1);
    wrong("a", &[], RecordKw, 0, 1);
    wrong("class", &[], Identifier, 0, 5);
    wrong("a", &[], Eof, 0, 1);
    // A skipped token is never the next one.
    wrong(" a", &[], Whitespace, 1, 2);

    let part = Take(NonSealedKw);
    wrong("non-seal", &[], NonSealedKw, 0, 3);
    wrong("non -sealed", &[], NonSealedKw, 0, 3);
    wrong("non-", &[], NonSealedKw, 0, 3);
    wrong("sealed", &[], NonSealedKw, 0, 6);
    wrong("non-sealed", &[part], Minus, 3, 4);
    wrong("non-sealed", &[part, part], SealedKw, 4, 10);
    wrong("non-sealed", &[Take(Identifier)], NonSealedKw, 3, 4);
    wrong("non-sealed-sealed", &[part; 3], NonSealedKw, 10, 11);
}

#[test]
fn a_node_that_starts_or_ends_inside_non_sealed_is_refused() {
    let calls = [Start(CompilationUnit), Start(Error), Take(NonSealedKw)];
    for (call, kind) in [(Start(Error), Error), (Finish, NonSealedKw)] {
        refuses(
            "non-sealed",
            &[&calls[..], &[call]].concat(),
            BuildError::WrongTokenKind {
                kind,
                range: range(3, 4),
            },
        );
    }
}

#[test]
fn underscore_is_a_keyword_only_where_the_parser_says_so() {
    let calls = |kind| {
        [
            Start(CompilationUnit),
            Start(Error),
            Take(kind),
            Finish,
            Take(Eof),
            Finish,
        ]
    };
    for kind in [Identifier, Underscore] {
        assert!(build("_", JavaVersion::JAVA_8, &calls(kind)).is_ok());
    }
}

#[test]
fn a_token_after_the_end_of_the_file_is_refused() {
    let calls = [Start(CompilationUnit), Take(Eof), Take(Eof)];
    refuses("", &calls, BuildError::NoTokenLeft);
    let calls = [Start(CompilationUnit), Take(Eof), Finish, Take(Eof)];
    refuses("", &calls, BuildError::NoTokenLeft);
}

#[test]
fn a_root_closed_too_early_is_refused() {
    let calls = [
        Start(CompilationUnit),
        Start(Error),
        Take(Identifier),
        Finish,
        Finish,
    ];
    refuses("a", &calls, BuildError::TokensLeftOver);
}

#[test]
fn an_empty_node_is_refused() {
    let calls = [Start(CompilationUnit), Finish];
    refuses("", &calls, BuildError::EmptyNode(CompilationUnit));
    // A skipped token is no part of a node.
    let calls = [Start(CompilationUnit), Start(Error), Finish];
    refuses(" ", &calls, BuildError::EmptyNode(Error));
    let calls = [Start(CompilationUnit), Take(Eof), Start(Error), Finish];
    refuses("", &calls, BuildError::EmptyNode(Error));
}

#[test]
fn closing_or_marking_no_node_is_refused() {
    refuses("", &[Finish], BuildError::NoOpenNode);
    refuses("", &[Mark], BuildError::NoOpenNode);
    let calls = [Start(CompilationUnit), Take(Eof), Finish, Finish];
    refuses("", &calls, BuildError::NoOpenNode);
}

#[test]
fn a_node_that_is_never_closed_is_refused() {
    let calls = [Start(CompilationUnit), Take(Eof)];
    refuses("", &calls, BuildError::UnfinishedNodes(1));
}

#[test]
fn an_outermost_level_that_is_not_one_compilation_unit_is_refused() {
    refuses("", &[], BuildError::NotOneRoot);
    refuses("", &[Take(Eof)], BuildError::NotOneRoot);
    refuses("", &[Start(Error)], BuildError::NotOneRoot);
    let calls = [
        Start(CompilationUnit),
        Take(Eof),
        Finish,
        Start(CompilationUnit),
    ];
    refuses("", &calls, BuildError::NotOneRoot);
}

#[test]
fn a_child_that_the_rule_does_not_name_is_refused() {
    let refused = |parents: &[SyntaxKind], child| {
        let calls: Vec<_> = parents.iter().chain([&child]).copied().map(Start).collect();
        let parent = *parents.last().unwrap();
        refuses("", &calls, BuildError::UnexpectedChild { parent, child });
    };
    refused(&[CompilationUnit], Name);
    refused(&[CompilationUnit], CompilationUnit);
    refused(&[CompilationUnit, PackageDecl], PackageDecl);
    refused(&[CompilationUnit, PackageDecl, Name], Name);
    // An error node holds anything but the root.
    refused(&[CompilationUnit, Error], CompilationUnit);

    // A token that the rule does not name.
    let calls = [Start(CompilationUnit), Take(ClassKw)];
    let parent = CompilationUnit;
    refuses(
        "class",
        &calls,
        BuildError::UnexpectedChild {
            parent,
            child: ClassKw,
        },
    );

    // Only the root holds the end of the file.
    refuses(
        "",
        &[Start(CompilationUnit), Start(Error), Take(Eof)],
        BuildError::UnexpectedChild {
            parent: Error,
            child: Eof,
        },
    );
}

/// Pieces of text whose tokens the calls below take.
const PIECES: &[&str] = &[
    "package", "a", ".", ";", "non", "-", "sealed", "record", "_", " ", "\n", "/**/", "#", "/*",
    "é",
];

fn text() -> impl Strategy<Value = String> {
    prop::collection::vec(select(PIECES), 0..12).prop_map(|pieces| pieces.concat())
}

fn version() -> impl Strategy<Value = JavaVersion> {
    select(JavaVersion::all().collect::<Vec<_>>())
}

/// Any calls at all.
fn any_calls() -> impl Strategy<Value = Vec<Call>> {
    let kind = select(SyntaxKind::ALL);
    let call = prop_oneof![
        kind.clone().prop_map(Start),
        select(&[CompilationUnit, Error, PackageDecl, Name][..]).prop_map(Start),
        kind.prop_map(Take),
        select(&[Identifier, NonSealedKw, PackageKw, Eof][..]).prop_map(Take),
        Just(Finish),
        Just(Mark),
    ];
    prop::collection::vec(call, 0..12)
}

/// Calls that make a right tree of a text. A choice opens an error node, closes the one that is
/// open, marks it, or does nothing, before each token.
fn right_calls(text: &str, version: JavaVersion, choices: &[u8]) -> Vec<Call> {
    let text = SourceText::from_string(text.to_owned()).unwrap();
    let mut calls = vec![Start(CompilationUnit)];
    // Whether each open node holds a token yet.
    let mut open: Vec<bool> = Vec::new();
    let mut choices = choices.iter().copied();
    for token in ferrocup_java_lexer::lex(&text, version).tokens {
        let kind = SyntaxKind::from_token_kind(token.kind);
        if kind.is_skipped() || kind == Eof {
            continue;
        }
        for choice in choices.by_ref().take(2) {
            match (choice % 4, open.last()) {
                (0, _) => {
                    calls.push(Start(Error));
                    open.push(false);
                }
                (1, Some(true)) => {
                    calls.push(Finish);
                    open.pop();
                }
                (2, _) => calls.push(Mark),
                _ => {}
            }
        }
        // The root holds no token but these.
        if open.is_empty() && kind != Semi {
            calls.push(Start(Error));
            open.push(false);
        }
        // A word that is a keyword in places is taken as one at some of them.
        let word = text.as_str().get(token.range.to_usize()).unwrap();
        let kind = match (word, choices.next()) {
            ("record", Some(1..128)) => RecordKw,
            ("sealed", Some(1..128)) => SealedKw,
            ("_", Some(1..128)) => Underscore,
            _ => kind,
        };
        calls.push(Take(kind));
        open.fill(true);
    }
    // A node that got no token is taken back, and the marks after it are the root's.
    while open.last() == Some(&false) {
        let start = calls.iter().rposition(|call| matches!(call, Start(_)));
        calls.truncate(start.unwrap());
        open.pop();
    }
    calls.extend([Finish].repeat(open.len()));
    calls.extend([Take(Eof), Finish]);
    calls
}

proptest! {
    #[test]
    fn any_calls_end_in_an_error_or_in_a_tree_that_keeps_every_promise(
        text in text(),
        version in version(),
        calls in any_calls(),
    ) {
        if let Ok(tree) = build(&text, version, &calls) {
            prop_assert_eq!(check(&tree), Ok(()));
            prop_assert_eq!(tree.text().as_str(), text);
        }
    }

    #[test]
    fn right_calls_give_a_tree_with_the_text_and_every_token(
        text in text(),
        version in version(),
        choices in prop::collection::vec(any::<u8>(), 0..24),
    ) {
        let calls = right_calls(&text, version, &choices);
        let tree = build(&text, version, &calls);
        prop_assert!(tree.is_ok(), "{:?} of {:?}", tree, calls);
        let tree = tree.unwrap();
        prop_assert_eq!(check(&tree), Ok(()));
        let tokens = ferrocup_java_lexer::lex(tree.text(), version).tokens;
        let given = tree.tokens().map(|token| Token {
            kind: token.lexer_kind(),
            range: token.range(),
        });
        prop_assert!(given.eq(tokens));
    }

    /// One call too many, one too few or one changed never gives a tree that breaks a promise.
    #[test]
    fn a_change_to_right_calls_ends_in_an_error_or_in_a_right_tree(
        text in text(),
        choices in prop::collection::vec(any::<u8>(), 0..24),
        at in any::<prop::sample::Index>(),
        changed in any_calls(),
        removed in 0..2_usize,
    ) {
        let mut calls = right_calls(&text, JavaVersion::NEWEST, &choices);
        let start = at.index(calls.len());
        calls.splice(start..start + removed, changed.into_iter().take(1));
        if let Ok(tree) = build(&text, JavaVersion::NEWEST, &calls) {
            prop_assert_eq!(check(&tree), Ok(()));
        }
    }

    #[test]
    fn any_tokens_end_in_an_error_or_in_a_tree_that_covers_the_text(
        ends in prop::collection::vec((0..6_u32, 0..6_u32), 0..4),
        errors in prop::collection::vec(0..6_u32, 0..3),
        shift in 0..3_u32,
    ) {
        // Mostly tokens that follow one another, each with an end that may be moved.
        let mut start = 0;
        let mut tokens = Vec::new();
        for (length, change) in ends {
            let end = start + length;
            tokens.push(Token { kind: TokenKind::Identifier, range: range(start, end) });
            start = if change == 0 { end + 1 } else { end };
        }
        let end = if shift == 0 { start } else { 5 };
        tokens.push(Token { kind: TokenKind::Eof, range: range(end, end) });
        let count = tokens.len() - 1;
        let errors = errors
            .into_iter()
            .map(|at| LexError { kind: LexErrorKind::UnexpectedCharacters, range: range(at, at) })
            .collect();
        let mut calls = vec![Start(CompilationUnit), Start(Error)];
        calls.extend([Take(Identifier)].repeat(count));
        calls.extend([Finish, Take(Eof), Finish]);
        let text = Arc::new(SourceText::from_string("aébc".to_owned()).unwrap());
        let lexed = Lexed { tokens, errors };
        if let Ok(tree) = build_lexed(text, lexed, JavaVersion::NEWEST, &calls) {
            prop_assert_eq!(check(&tree), Ok(()));
        }
    }
}
