//! The kinds of the syntax tree, those of its tokens compared with the lexer's.

use ferrocup_java_lexer::{ContextualKeyword, TokenKind};
use ferrocup_java_syntax::SyntaxKind;

#[test]
fn the_kinds_of_token_are_the_lexers_and_then_the_contextual_keywords() {
    let tokens = TokenKind::ALL
        .iter()
        .map(|&kind| (SyntaxKind::from_token_kind(kind), format!("{kind:?}")));
    let keywords = ContextualKeyword::ALL.iter().map(|&keyword| {
        let kind = SyntaxKind::from_contextual_keyword(keyword);
        (kind, format!("{keyword:?}"))
    });
    let expected: Vec<_> = tokens.chain(keywords).collect();
    let kinds: Vec<_> = SyntaxKind::ALL
        .iter()
        .filter(|kind| kind.is_token())
        .map(|&kind| (kind, format!("{kind:?}")))
        .collect();
    assert_eq!(kinds, expected);
}

#[test]
fn the_kinds_of_node_follow_the_kinds_of_token() {
    let is_node: Vec<_> = SyntaxKind::ALL.iter().map(|kind| kind.is_node()).collect();
    assert!(is_node.is_sorted());
    for &kind in SyntaxKind::ALL {
        assert_ne!(kind.is_node(), kind.is_token(), "{kind:?}");
    }
    assert!(SyntaxKind::CompilationUnit.is_node());
    assert!(!SyntaxKind::Error.is_contextual_keyword());
}

#[test]
fn a_kind_keeps_its_fixed_text() {
    for &kind in TokenKind::ALL {
        let text = SyntaxKind::from_token_kind(kind).fixed_text();
        assert_eq!(text, kind.fixed_text(), "{kind:?}");
    }
    for &keyword in ContextualKeyword::ALL {
        let text = SyntaxKind::from_contextual_keyword(keyword).fixed_text();
        assert_eq!(text, Some(keyword.text()));
    }
}

#[test]
fn a_contextual_keyword_is_told_from_the_lexers_kinds() {
    for &kind in TokenKind::ALL {
        assert!(!SyntaxKind::from_token_kind(kind).is_contextual_keyword());
    }
    for &keyword in ContextualKeyword::ALL {
        assert!(SyntaxKind::from_contextual_keyword(keyword).is_contextual_keyword());
    }
}

#[test]
fn whitespace_comments_and_text_that_starts_no_token_are_skipped() {
    let skipped: Vec<_> = SyntaxKind::ALL
        .iter()
        .copied()
        .filter(|kind| kind.is_skipped())
        .collect();
    assert_eq!(
        skipped,
        [
            SyntaxKind::Whitespace,
            SyntaxKind::LineTerminator,
            SyntaxKind::LineComment,
            SyntaxKind::DocLineComment,
            SyntaxKind::BlockComment,
            SyntaxKind::DocComment,
            SyntaxKind::ErrorToken,
        ]
    );
}
