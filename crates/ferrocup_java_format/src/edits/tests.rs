use ferrocup_java_syntax::SyntaxKind;
use ferrocup_text::apply_edits;
use proptest::prelude::*;

use super::*;
use crate::document::{DocumentBuilder, IndentKind};
use crate::printer::tests::{OPTIONS, any_call, any_text, run};
use crate::printer::{PrintOptions, print};
use crate::rewrites::{RewriteKind, made};
use crate::tokens::{Lexed, Tokens, token_text, trim_end, trim_start};

/// The edits of what `rule` builds of `text`, each as its range and its replacement. It is given
/// the indexes of the tokens that a document has to hold.
fn edits(
    text: &str,
    rule: impl FnOnce(&mut DocumentBuilder<'_, Lexed>, &[u32]),
) -> Vec<(Range<usize>, String)> {
    let tokens = Lexed::new(text);
    let mut builder = DocumentBuilder::new(&tokens);
    rule(&mut builder, &tokens.written());
    let printed = print(&builder.finish().unwrap(), &tokens, OPTIONS).unwrap();
    let edits = printed.edits(tokens.text()).unwrap();
    let applied = apply_edits(tokens.text().as_str(), &edits);
    assert_eq!(applied.as_deref(), Ok(printed.text()));
    let edits = edits.iter();
    edits
        .map(|edit| (edit.range().to_usize(), edit.replacement().to_owned()))
        .collect()
}

/// Adds tokens with a space between each two.
fn spaced(b: &mut DocumentBuilder<'_, Lexed>, t: &[u32]) {
    for &token in t {
        b.token(token);
        b.space();
    }
}

#[test]
fn a_file_that_is_formatted_has_no_edits() {
    assert_eq!(edits("a b\n", spaced), []);
    assert_eq!(edits("", spaced), []);
    assert_eq!(edits("a /* b\n  c */\n", spaced), []);
}

#[test]
fn a_gap_that_changed_is_one_edit_of_what_is_not_the_same() {
    // An insertion, a deletion, and what is at the ends of the file.
    assert_eq!(
        edits("(a)\n", spaced),
        [(1..1, " ".to_owned()), (2..2, " ".to_owned())]
    );
    assert_eq!(edits("a    b\n", spaced), [(2..5, String::new())]);
    assert_eq!(
        edits("\n\na b", spaced),
        [(0..2, String::new()), (5..5, "\n".to_owned())]
    );
    assert_eq!(edits("\n\n", spaced), [(1..2, String::new())]);
    assert_eq!(edits("a b  \n", spaced), [(3..5, String::new())]);
    // The line feed stays, and the spaces after it are another number.
    let broken = |b: &mut DocumentBuilder<'_, Lexed>, t: &[u32]| {
        b.token(t[0]);
        b.start_indent(IndentKind::Block);
        b.hard_line();
        b.token(t[1]);
        b.end();
    };
    assert_eq!(edits("a \n  b\n", broken), [(1..2, String::new())]);
    assert_eq!(edits("a\n      b\n", broken), [(4..8, String::new())]);
}

#[test]
fn a_comment_that_changed_is_one_edit() {
    assert_eq!(
        edits("a /* b\n *c\n * d */ e\n", spaced),
        [(2..18, "/* b\n   *c\n   * d */".to_owned())]
    );
    // The same for text that is copied: whole when its line endings change, and else not at all.
    assert_eq!(edits("a \"\"\"\n  x\n  \"\"\" b\n", spaced), []);
    assert_eq!(
        edits("a \"\"\"\r\n x\"\"\" b\n", spaced),
        [(2..12, "\"\"\"\n x\"\"\"".to_owned())]
    );
    let copied = |b: &mut DocumentBuilder<'_, Lexed>, t: &[u32]| b.copy(t[0]..t[1] + 1);
    assert_eq!(edits(" a\n   b\n", copied), [(0..1, String::new())]);
    assert_eq!(edits("a\r b\n", copied), [(0..4, "a\n b".to_owned())]);
    // The whitespace that ends a line comment is of the gap after it.
    assert_eq!(edits("//a  \nb\n", spaced), [(3..5, String::new())]);
}

#[test]
fn a_rewrite_that_changed_is_one_edit() {
    let modifiers = |b: &mut DocumentBuilder<'_, Lexed>, t: &[u32]| {
        b.start_rewrite(RewriteKind::Modifiers, t[0]..t[1] + 1);
        b.token(t[1]);
        b.space();
        b.token(t[0]);
        b.end();
        b.space();
        b.token(t[2]);
    };
    assert_eq!(
        edits("final static int\n", modifiers),
        [(0..12, "static final".to_owned())]
    );
    // The whitespace after a comment that ends it is not a part of it.
    let comment = |b: &mut DocumentBuilder<'_, Lexed>, t: &[u32]| {
        b.start_rewrite(RewriteKind::Modifiers, t[0]..t[1] + 1);
        spaced(b, &t[..2]);
        b.end();
        b.token(t[2]);
    };
    assert_eq!(
        edits("static //c  \nint\n", comment),
        [(10..12, String::new())]
    );
    // One in another is a part of it.
    let braces = |b: &mut DocumentBuilder<'_, Lexed>, t: &[u32]| {
        b.token(t[0]);
        b.space();
        b.start_rewrite(RewriteKind::Braces, t[1]..t[2] + 1);
        b.made(made("{"));
        b.space();
        b.start_rewrite(RewriteKind::LongSuffix, t[1]..t[1] + 1);
        b.made(made("1L"));
        b.end();
        b.token(t[2]);
        b.space();
        b.made(made("}"));
        b.end();
    };
    assert_eq!(
        edits("a  1l ;\n", braces),
        [(2..3, String::new()), (3..7, "{ 1L; }".to_owned())]
    );
    // One that holds nothing is taken out, and the whitespace around it is not a part of it.
    let semicolon = |b: &mut DocumentBuilder<'_, Lexed>, t: &[u32]| {
        b.token(t[0]);
        b.hard_line();
        b.start_rewrite(RewriteKind::Semicolon, t[1]..t[1] + 1);
        b.end();
        b.hard_line();
        b.token(t[2]);
    };
    assert_eq!(
        edits("a ;\nb\n", semicolon),
        [(1..2, String::new()), (2..3, String::new())]
    );
}

#[test]
fn a_record_of_another_file_is_refused() {
    let tokens = Lexed::new("a b\n");
    let mut builder = DocumentBuilder::new(&tokens);
    spaced(&mut builder, &tokens.written());
    let printed = print(&builder.finish().unwrap(), &tokens, OPTIONS).unwrap();
    // One that is too short, one with a token between two, and two with more at the end, of which
    // the last starts with an escape.
    for other in ["a", "a+b\n", "a b\nint c;", "a b\n§0069nt c;"] {
        let other = SourceText::from_string(other.replace('§', "\\u")).unwrap();
        assert_eq!(printed.edits(&other), Err(InternalError::RecordOutOfOrder));
    }
    let mut turned = printed;
    turned.pieces.reverse();
    let refused = turned.edits(tokens.text());
    assert_eq!(refused, Err(InternalError::RecordOutOfOrder));
}

#[test]
fn the_work_grows_with_the_record_and_no_faster() {
    let steps = |size: usize| {
        let tokens = Lexed::new(&"a  ".repeat(size));
        let mut builder = DocumentBuilder::new(&tokens);
        spaced(&mut builder, &tokens.written());
        let printed = print(&builder.finish().unwrap(), &tokens, OPTIONS).unwrap();
        crate::work::of(|| drop(printed.edits(tokens.text())))
    };
    assert_eq!((steps(100), steps(1000)), (100, 1000));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 1024,
        max_global_rejects: 1 << 16,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// The edits give the text that was printed, are in order, and change nothing that is as it was.
    #[test]
    fn the_edits_of_any_layout_give_its_text(
        text in any_text(),
        calls in prop::collection::vec(prop::collection::vec(any_call(), 0..4), 1..12),
        line_ending in prop::sample::select(vec!["\n", "\r", "\r\n"]),
        line_width in 1_u16..40,
        rewrites in any::<bool>(),
    ) {
        let options = PrintOptions { line_width, line_ending, ..OPTIONS };
        let tokens = Lexed::new(&text);
        prop_assume!(tokens.is_right);
        let source = tokens.text();
        let printed = run(&tokens, &calls, options, rewrites);
        let edits = printed.edits(source).unwrap();
        let applied = apply_edits(source.as_str(), &edits);
        prop_assert_eq!(applied.as_deref(), Ok(printed.text()));
        for pair in edits.windows(2) {
            prop_assert!(pair[0].range().end() <= pair[1].range().start());
        }
        for edit in &edits {
            let old = source.as_str().get(edit.range().to_usize()).unwrap();
            prop_assert_ne!(old, edit.replacement());
        }
        // A token on one line is in no edit, unless a rewrite is of it.
        for token in tokens.written() {
            let text = token_text(&tokens, token);
            let rewritten = [Some(SyntaxKind::Semi), Some(SyntaxKind::LongLiteral)];
            let is_rewrite = rewrites && rewritten.contains(&tokens.kind(token));
            if text.contains(['\r', '\n']) || is_rewrite {
                continue;
            }
            let start = tokens.range(token).unwrap().to_usize().start;
            let start = start + text.len() - trim_start(text).len();
            let end = start + trim_end(trim_start(text)).len();
            for edit in &edits {
                let range = edit.range().to_usize();
                prop_assert!(range.end <= start || range.start >= end, "{:?} {:?}", text, edit);
            }
        }
    }
}
