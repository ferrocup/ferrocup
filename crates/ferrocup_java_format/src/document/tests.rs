use std::sync::Arc;

use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText};

use super::*;
use crate::doc_comments::draft;
use crate::rewrites::made;
use crate::tokens::Lexed;

type Builder<'t> = DocumentBuilder<'t, Lexed>;

/// Builds a document of `text` with `rule`, which is given the indexes of the tokens that a
/// document has to hold. `§` stands for a backslash and a `u`.
fn build(
    text: &str,
    rule: impl FnOnce(&mut Builder<'_>, &[u32]),
) -> Result<Vec<Element>, InternalError> {
    let tokens = Lexed::new(text);
    let mut builder = DocumentBuilder::new(&tokens);
    rule(&mut builder, &tokens.written());
    builder.finish().map(|document| document.elements)
}

/// Adds tokens one by one.
fn add_all(builder: &mut Builder<'_>, tokens: &[u32]) {
    for &token in tokens {
        builder.token(token);
    }
}

/// The width of each group, or `None` when a break in it is always made, and the width of the item
/// after each separator, in the order they start in.
fn widths(elements: &[Element]) -> Vec<Option<u32>> {
    elements
        .iter()
        .filter_map(|element| match element {
            Element::Group { forced: true, .. } => Some(None),
            Element::Group { width, .. } | Element::Separator { next: width, .. } => {
                Some(Some(*width))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_document_that_holds_every_token_in_order_is_finished() {
    let elements = build("a /* b */ c", |b, t| {
        b.token(t[0]);
        b.space();
        b.token(t[1]);
        b.token(t[2]);
    });
    assert_eq!(elements.unwrap().len(), 4);
    assert_eq!(build("  ", |_, _| {}).unwrap(), []);
}

/// Rules that are written wrong on purpose. The tokens of `a b c` are 0, 2 and 4.
#[test]
fn a_rule_that_drops_a_token_or_adds_one_out_of_place_is_a_mistake() {
    type Rule = fn(&mut Builder<'_>);
    let out_of_place = |token| InternalError::TokenOutOfPlace { token };
    let missing = |token| InternalError::TokenMissing { token };
    let rules: [(&str, Rule, InternalError); 13] = [
        ("nothing", |_| {}, missing(0)),
        ("the last is dropped", |b| add_all(b, &[0, 2]), missing(4)),
        ("one is dropped", |b| add_all(b, &[0, 4]), missing(2)),
        ("twice", |b| add_all(b, &[0, 2, 2, 4]), out_of_place(2)),
        ("the wrong order", |b| add_all(b, &[0, 4, 2]), missing(2)),
        (
            "after the last",
            |b| add_all(b, &[0, 2, 4, 9]),
            out_of_place(9),
        ),
        ("whitespace", |b| add_all(b, &[0, 1, 2, 4]), out_of_place(1)),
        ("a copy of too much", |b| b.copy(0..9), out_of_place(0)),
        ("a copy of nothing", |b| b.copy(2..2), out_of_place(2)),
        (
            "a copy twice",
            |b| {
                b.copy(0..3);
                b.copy(2..5);
            },
            out_of_place(2),
        ),
        (
            "no end",
            |b| {
                b.start_group();
                b.copy(0..5);
            },
            InternalError::Unbalanced,
        ),
        (
            "no start",
            |b| {
                b.copy(0..5);
                b.end();
            },
            InternalError::Unbalanced,
        ),
        (
            "text outside a rewrite",
            |b| {
                b.copy(0..5);
                b.made(made("d"));
            },
            InternalError::MadeTextOutOfPlace,
        ),
    ];
    for (name, rule, mistake) in rules {
        assert_eq!(build("a b c", |b, _| rule(b)), Err(mistake), "{name}");
    }
}

#[test]
fn a_dropped_comment_or_escaped_whitespace_is_a_mistake() {
    let ends = |b: &mut Builder<'_>, t: &[u32]| {
        b.token(t[0]);
        b.token(t[2]);
    };
    for text in [
        "a /* b */ c",
        "a // b\nc",
        "a§0020c",
        "a§000ac",
        "a /** b */ c",
    ] {
        let missing = InternalError::TokenMissing {
            token: Lexed::new(text).written()[1],
        };
        assert_eq!(build(text, ends), Err(missing), "{text}");
    }
}

/// A document in which `rule` adds the tokens of a rewrite of all but the first and the last.
fn rewrite(
    text: &str,
    kind: RewriteKind,
    rule: impl FnOnce(&mut Builder<'_>, &[u32]),
) -> Result<Vec<Element>, InternalError> {
    build(text, |b, t| {
        // An annotation's name is before its parentheses.
        let (first, rest) = t.split_at(if text.starts_with('@') { 2 } else { 1 });
        let [inner @ .., last] = rest else {
            panic!("too few tokens")
        };
        add_all(b, first);
        b.start_rewrite(kind, inner[0]..inner[inner.len() - 1] + 1);
        rule(b, inner);
        b.end();
        b.token(*last);
    })
}

/// What a rule adds inside a rewrite.
enum Add {
    /// A token, by its number among those of the rewrite.
    Token(usize),
    /// Text that is made.
    Made(&'static str),
}

use Add::{Made as M, Token as T};

/// A text, a kind of rewrite, all that is allowed in it, and what is not.
type Case = (
    &'static str,
    RewriteKind,
    &'static [&'static [Add]],
    &'static [&'static [Add]],
);

const CASES: [Case; 33] = [
    (
        "{ static final int",
        RewriteKind::Modifiers,
        &[&[T(0), T(1)], &[T(1), T(0)]],
        &[&[T(1)], &[T(1), T(0), T(1)], &[T(1), T(0), M("x")]],
    ),
    // The comments keep their places.
    (
        "{ static /*a*/ final /*b*/ int",
        RewriteKind::Modifiers,
        &[&[T(2), T(1), T(0), T(3)]],
        &[
            &[T(2), T(3), T(0), T(1)],
            &[T(1), T(2), T(0), T(3)],
            &[T(2), T(0), T(1), T(3)],
            &[T(2), T(1), T(0)],
        ],
    ),
    (
        "{ static§0020final int",
        RewriteKind::Modifiers,
        &[&[T(2), T(1), T(0)]],
        &[&[T(2), T(0), T(1)], &[T(2), T(0)]],
    ),
    (
        "{ static x final int",
        RewriteKind::Modifiers,
        &[],
        &[&[T(0), T(1), T(2)]],
    ),
    (
        "{ ; }",
        RewriteKind::Semicolon,
        &[&[]],
        &[&[T(0)], &[M("x")]],
    ),
    ("{ a }", RewriteKind::Semicolon, &[], &[&[], &[T(0)]]),
    (
        "{ a; }",
        RewriteKind::Semicolon,
        &[],
        &[&[T(0)], &[T(0), T(1)]],
    ),
    (
        "@A ( ) }",
        RewriteKind::AnnotationParentheses,
        &[&[]],
        &[&[T(0), T(1)], &[T(0)]],
    ),
    (
        "@A ( a ) }",
        RewriteKind::AnnotationParentheses,
        &[],
        &[&[T(1)]],
    ),
    (
        "@A ( /*a*/ ) }",
        RewriteKind::AnnotationParentheses,
        &[],
        &[&[T(1)]],
    ),
    (
        "{ ( a ) ->",
        RewriteKind::LambdaParentheses,
        &[&[T(1)]],
        &[
            &[],
            &[T(0), T(1)],
            &[T(1), T(2)],
            &[T(0), T(1), T(2)],
            &[T(1), M("b")],
        ],
    ),
    (
        "{ ( a, b ) ->",
        RewriteKind::LambdaParentheses,
        &[],
        &[&[T(1), T(2), T(3)]],
    ),
    ("{ ( ) ->", RewriteKind::LambdaParentheses, &[], &[&[]]),
    (
        "{ ( /*a*/ ) ->",
        RewriteKind::LambdaParentheses,
        &[],
        &[&[T(1)]],
    ),
    (
        "{ /*a*/ a; }",
        RewriteKind::Braces,
        &[
            &[T(0), M("{"), T(1), T(2), M("}")],
            &[M("{"), T(0), T(1), T(2), M("}")],
        ],
        &[
            &[M("{"), T(1), T(2), M("}")],
            &[M("{"), T(0), T(1), M("}")],
            &[M("{"), T(0), T(1), T(2)],
            &[M("{"), T(0), T(2), T(1), M("}")],
            &[T(0), T(1), M("{"), T(2), M("}")],
            &[M("{"), T(0), T(1), M("}"), T(2)],
            &[M("}"), T(0), T(1), T(2), M("{")],
            &[M("{"), T(0), T(1), T(2), M("}"), M("}")],
            &[T(0), T(1), T(2)],
        ],
    ),
    // An empty statement becomes an empty block.
    (
        "{ /*a*/ ; }",
        RewriteKind::Braces,
        &[
            &[T(0), M("{"), M("}")],
            &[M("{"), T(0), M("}")],
            &[T(0), M("{"), T(1), M("}")],
        ],
        &[&[M("{"), M("}")]],
    ),
    (
        "{ 1l }",
        RewriteKind::LongSuffix,
        &[&[M("1L")]],
        &[&[], &[T(0)], &[T(0), M("1L")], &[M("1L"), M("1L")]],
    ),
    ("{ 1 }", RewriteKind::LongSuffix, &[], &[&[M("1L")]]),
    (
        "{ 1l + 2l }",
        RewriteKind::LongSuffix,
        &[],
        &[&[M("1L"), T(1)]],
    ),
    (
        "{ //a\n }",
        RewriteKind::LineCommentSpace,
        &[&[M("// a")]],
        &[&[], &[T(0)], &[T(0), M("// a")]],
    ),
    (
        "{ //a\n//b\n }",
        RewriteKind::LineCommentSpace,
        &[],
        &[&[M("// a")]],
    ),
    (
        "{ (§0020a) ->",
        RewriteKind::LambdaParentheses,
        &[&[T(1), T(2)]],
        &[&[T(2)]],
    ),
    (
        "{ ( 1 ) ->",
        RewriteKind::LambdaParentheses,
        &[],
        &[&[T(1)]],
    ),
    (
        "{ a ( b ) ->",
        RewriteKind::LambdaParentheses,
        &[],
        &[&[T(0), T(2)]],
    ),
    (
        "{ x + y }",
        RewriteKind::Braces,
        &[],
        &[&[M("{"), T(0), T(1), T(2), M("}")]],
    ),
    (
        "{ /*c*/ }",
        RewriteKind::Braces,
        &[],
        &[&[M("{"), T(0), M("}")]],
    ),
    (
        "{ { } }",
        RewriteKind::Braces,
        &[],
        &[&[M("{"), T(0), T(1), M("}")]],
    ),
    (
        "{ ; x; }",
        RewriteKind::Braces,
        &[],
        &[&[M("{"), T(1), T(2), M("}")]],
    ),
    // The parentheses of a call are neither.
    ("f ( ) ;", RewriteKind::AnnotationParentheses, &[], &[&[]]),
    ("f ( x ) ;", RewriteKind::LambdaParentheses, &[], &[&[T(1)]]),
    (
        "{ ( _ ) ->",
        RewriteKind::LambdaParentheses,
        &[&[T(1)]],
        &[],
    ),
    (
        "{ /*c*/ { } }",
        RewriteKind::Braces,
        &[],
        &[&[T(0), M("{"), T(1), T(2), M("}")]],
    ),
    // An escape may be where a comment may.
    (
        "{ a; //c§000a//d\n }",
        RewriteKind::Braces,
        &[&[M("{"), T(0), T(1), M("}"), T(2), T(3), T(4)]],
        &[],
    ),
];

#[test]
fn a_rewrite_holds_what_its_kind_asks_for_and_nothing_else() {
    let is_allowed = |text: &str, kind, adds: &[Add]| {
        let result = rewrite(text, kind, |b, t| {
            for add in adds {
                match add {
                    T(index) => b.token(t[*index]),
                    M(text) => b.made(made(text)),
                }
            }
        });
        result.is_ok()
    };
    for (text, kind, allowed, refused) in CASES {
        for (index, adds) in allowed.iter().enumerate() {
            assert!(
                is_allowed(text, kind, adds),
                "{text} {kind:?} allowed {index}"
            );
        }
        for (index, adds) in refused.iter().enumerate() {
            assert!(
                !is_allowed(text, kind, adds),
                "{text} {kind:?} refused {index}"
            );
        }
    }
}

/// A documentation comment that is filled has to be the only thing in a rewrite of that comment.
#[test]
fn a_filled_comment_is_only_in_the_rewrite_of_it() {
    let tokens = Lexed::new("{ /** a */ }");
    let range = tokens.range(tokens.written()[1]).unwrap();
    let source = Arc::new(SourceText::from_string(tokens.text().as_str().to_owned()).unwrap());
    let plan = || draft(&source, range, JavaVersion::NEWEST, false).unwrap();
    let is_allowed = |kind, rule: &dyn Fn(&mut Builder<'_>, u32)| {
        rewrite("{ /** a */ }", kind, |b, t| rule(b, t[0])).is_ok()
    };
    let kind = RewriteKind::DocComment;
    assert!(is_allowed(kind, &|b, _| b.filled(plan())));
    assert!(!is_allowed(kind, &|_, _| {}));
    assert!(!is_allowed(kind, &|b, comment| b.token(comment)));
    assert!(!is_allowed(kind, &|b, _| b.made(made("/** a */"))));
    assert!(!is_allowed(kind, &|b, _| {
        b.filled(plan());
        b.filled(plan());
    }));
    assert!(!is_allowed(kind, &|b, comment| {
        b.filled(plan());
        b.token(comment);
    }));
    assert!(!is_allowed(RewriteKind::LineCommentSpace, &|b, _| b.filled(plan())));
    assert_eq!(
        build("{ /** a */ }", |b, t| {
            add_all(b, t);
            b.filled(plan());
        }),
        Err(InternalError::MadeTextOutOfPlace)
    );
}

/// A rewrite that makes its own text for others than its tokens would lose or change them.
#[test]
fn text_that_is_laid_out_is_only_in_a_rewrite_of_tokens_of_its_kind() {
    /// Adds some text of the sort that a rewrite of a kind lays out.
    fn add_laid_out(b: &mut Builder<'_>, kind: RewriteKind) {
        let whole = |text: &str| {
            let source = SourceText::from_string(text.to_owned()).unwrap();
            let ends = [0, text.len()].map(|end| Offset::from_usize(end).unwrap());
            (source, TextRange::new(ends[0], ends[1]).unwrap())
        };
        match kind {
            RewriteKind::DocComment => {
                let (source, range) = whole("/** a */");
                b.filled(draft(&Arc::new(source), range, JavaVersion::NEWEST, false).unwrap());
            }
            RewriteKind::Strings => {
                let (source, range) = whole("\"a\"");
                b.strings(Strings::new(&source, 0, &[range]).unwrap());
            }
            _ => {
                let (source, range) = whole("\"\"\"\n  a\n  \"\"\"");
                b.text_block(TextBlock::new(&source, range).unwrap());
            }
        }
    }
    let finish = |text: &str, kind, laid_out, held: &[usize]| {
        let result = rewrite(text, kind, |b, t| {
            add_laid_out(b, laid_out);
            for &index in held {
                b.token(t[index]);
            }
        });
        result.map(|_| ())
    };
    let (comment, strings) = (RewriteKind::DocComment, RewriteKind::Strings);
    let block = RewriteKind::TextBlock;
    for (text, kind) in [
        ("{ /** a */ }", comment),
        ("{ /// a\n/// b\n }", comment),
        ("{ \"a\" }", strings),
        ("{ \"a\" + \"b\" + \"c\" }", strings),
        ("{ \"\"\"\n  a\n  \"\"\" }", block),
    ] {
        assert_eq!(finish(text, kind, kind, &[]), Ok(()), "{text}");
        // The text of another kind.
        for other in [comment, strings, block] {
            if other != kind {
                let result = finish(text, kind, other, &[]);
                assert_eq!(result, Err(InternalError::MadeTextOutOfPlace), "{text}");
            }
        }
    }
    // Each token that the rewrite does not leave out is added, so that only what it is of is wrong.
    for (text, kind, held) in [
        ("{ /** a */ b }", comment, &[1][..]),
        ("{ /// a\n /** b */ }", comment, &[]),
        ("{ \"\"\"\n  a\n  \"\"\" + b }", block, &[1, 2]),
        // The operand and the operator before a string, one after it, and another operator.
        ("{ a + \"b\" }", strings, &[0]),
        ("{ \"a\" + b }", strings, &[2]),
        ("{ \"a\" - \"b\" }", strings, &[1]),
        ("{ \"a\" + }", strings, &[]),
    ] {
        let result = finish(text, kind, kind, held);
        assert_eq!(result, Err(InternalError::RewriteOutOfPlace), "{text}");
    }
}

/// The rewrite leaves out all but comments, so anything else in it would be gone.
#[test]
fn an_unused_import_is_one_import_and_keeps_its_comments() {
    let finish = |text: &str, held: &[usize]| {
        let result = rewrite(text, RewriteKind::UnusedImport, |b, t| {
            for &index in held {
                b.token(t[index]);
            }
        });
        result.map(|_| ())
    };
    assert_eq!(finish("{ import a.b; }", &[]), Ok(()));
    assert_eq!(finish("{ import /*a*/ b; }", &[1]), Ok(()));
    let token = Lexed::new("{ import /*a*/ b; }").written()[2];
    let missing = InternalError::TokenMissing { token };
    assert_eq!(finish("{ import /*a*/ b; }", &[]), Err(missing));
    for text in [
        "{ a; }",
        "{ import a; b; }",
        "{ import a; import b; }",
        "{ import a }",
        "{ import a; b }",
        "{ import a; /*b*/ }",
    ] {
        let result = finish(text, &[]);
        assert_eq!(result, Err(InternalError::RewriteOutOfPlace), "{text}");
    }
}

/// Statements in another order are another program.
#[test]
fn only_imports_are_put_in_another_order_as_imports() {
    let finish = |text: &str| {
        let result = rewrite(text, RewriteKind::Imports, |b, t| {
            add_all(b, &t[3..]);
            add_all(b, &t[..3]);
        });
        result.map(|_| ())
    };
    assert_eq!(finish("{ import a; import b; }"), Ok(()));
    for text in ["{ import a; int b; }", "{ int a; import b; }"] {
        let result = finish(text);
        assert_eq!(result, Err(InternalError::RewriteOutOfPlace), "{text}");
    }
}

/// Whether the tokens of `words`, all but the first and the last, can be a run of modifiers in the
/// order `order`, which counts them from the first.
fn can_reorder(tokens: &Lexed, order: &[usize]) -> bool {
    let written = tokens.written();
    let [first, run @ .., last] = &written[..] else {
        panic!("too few tokens")
    };
    let mut builder = DocumentBuilder::new(tokens);
    builder.token(*first);
    builder.start_rewrite(RewriteKind::Modifiers, run[0]..run[run.len() - 1] + 1);
    for &index in order {
        builder.token(run[index]);
    }
    builder.end();
    builder.token(*last);
    builder.finish().is_ok()
}

#[test]
fn every_keyword_modifier_can_be_reordered() {
    for word in "public protected private abstract default static final transient volatile \
                 synchronized native strictfp"
        .split_whitespace()
    {
        assert!(
            can_reorder(&Lexed::new(&format!("{{ final {word} int")), &[1, 0]),
            "{word}"
        );
    }
    for kind in [SyntaxKind::SealedKw, SyntaxKind::TransitiveKw] {
        let tokens = Lexed::new("{ final word int");
        assert!(!can_reorder(&tokens, &[1, 0]));
        assert!(can_reorder(&tokens.with_kind(&[4], kind), &[1, 0]));
    }
}

#[test]
fn a_comment_among_modifiers_keeps_its_place() {
    for comment in ["/*a*/", "/**a*/", "//a\n", "///a\n"] {
        let tokens = Lexed::new(&format!("{{ static {comment} final int"));
        assert!(can_reorder(&tokens, &[2, 1, 0]), "{comment}");
        assert!(!can_reorder(&tokens, &[1, 2, 0]), "{comment}");
        assert!(!can_reorder(&tokens, &[2, 0]), "{comment}");
    }
}

#[test]
fn the_parts_of_a_non_sealed_stay_together() {
    // The run is `non-sealed /*a*/ public`, and its tokens are 2 to 4, 6 and 8.
    let text = "{ non-sealed /*a*/ public class";
    let tokens = Lexed::new(text).with_kind(&[2, 3, 4], SyntaxKind::NonSealedKw);
    for (order, allowed) in [
        // The comment is after one modifier, whichever that is.
        ([0, 1, 2, 3, 4], true),
        ([4, 3, 0, 1, 2], true),
        ([4, 0, 1, 2, 3], false),
        ([4, 3, 2, 1, 0], false),
        ([4, 3, 0, 2, 1], false),
        ([0, 4, 1, 2, 3], false),
        ([0, 1, 4, 3, 2], false),
        ([4, 3, 1, 2, 0], false),
        ([0, 1, 3, 2, 4], false),
    ] {
        assert_eq!(can_reorder(&tokens, &order), allowed, "{order:?}");
    }
}

#[test]
fn nothing_goes_between_the_parts_of_a_non_sealed() {
    let tokens = Lexed::new("non-sealed class").with_kind(&[0, 1, 2], SyntaxKind::NonSealedKw);
    let finish = |rule: fn(&mut Builder<'_>)| {
        let mut builder = DocumentBuilder::new(&tokens);
        rule(&mut builder);
        builder.finish().map(|_| ())
    };
    let out_of_place = |token| Err(InternalError::TokenOutOfPlace { token });
    let whole = |b: &mut Builder<'_>| {
        add_all(b, &[0, 1, 2]);
        b.space();
        b.token(4);
    };
    assert_eq!(finish(whole), Ok(()));
    assert_eq!(finish(|b| b.copy(0..5)), Ok(()));
    let apart = |b: &mut Builder<'_>| {
        b.token(0);
        b.space();
        add_all(b, &[1, 2, 4]);
    };
    assert_eq!(finish(apart), out_of_place(1));
    let copied = |b: &mut Builder<'_>| {
        b.copy(0..2);
        b.copy(2..5);
    };
    assert_eq!(finish(copied), out_of_place(0));
    let copied = |b: &mut Builder<'_>| {
        b.token(0);
        b.space();
        b.copy(1..5);
    };
    assert_eq!(finish(copied), out_of_place(1));
}

#[test]
fn an_annotation_may_have_a_long_name() {
    for (text, allowed) in [("@a.b.C()", true), ("a.b.C()", false), ("@()", false)] {
        let result = build(text, |b, t| {
            let (name, parentheses) = t.split_at(t.len() - 2);
            add_all(b, name);
            b.start_rewrite(
                RewriteKind::AnnotationParentheses,
                parentheses[0]..parentheses[1] + 1,
            );
            b.end();
        });
        assert_eq!(result.is_ok(), allowed, "{text}");
    }
}

#[test]
fn a_copy_in_a_rewrite_is_counted_as_its_tokens_are() {
    // It holds the parenthesis that is to be removed.
    for copy in [1..3, 2..4, 1..4] {
        let result = build("{ (a) ->", |b, _| {
            b.token(0);
            b.start_rewrite(RewriteKind::LambdaParentheses, 2..5);
            b.copy(copy.start + 1..copy.end + 1);
            b.end();
            b.token(6);
        });
        result.unwrap_err();
    }
    // It starts with a comment, which may be before the brace, and goes on past it.
    let result = rewrite("{ /*a*/ b; }", RewriteKind::Braces, |b, t| {
        b.copy(t[0]..t[1] + 1);
        b.made(made("{"));
        b.token(t[2]);
        b.made(made("}"));
    });
    result.unwrap_err();
    let result = rewrite("{ /*a*/ b; }", RewriteKind::Braces, |b, t| {
        b.made(made("{"));
        b.copy(t[0]..t[2] + 1);
        b.made(made("}"));
    });
    result.unwrap();
}

#[test]
fn a_token_of_another_place_is_a_mistake_in_a_rewrite() {
    for (text, kind) in [
        ("a static final d", RewriteKind::Modifiers),
        ("a b ; d", RewriteKind::Braces),
    ] {
        for index in [0, 3] {
            let result = build(text, |b, t| {
                b.token(t[0]);
                b.start_rewrite(kind, t[1]..t[2] + 1);
                if kind == RewriteKind::Braces {
                    b.made(made("{"));
                }
                b.token(t[index]);
            });
            let token = u32::try_from(index).unwrap() * 2;
            assert_eq!(result, Err(InternalError::TokenOutOfPlace { token }));
        }
    }
    // One that goes past the last token, and one of nothing.
    for range in [0..u32::MAX, 0..0, 1..2] {
        let result = build("a ;", |b, _| {
            b.start_rewrite(RewriteKind::Modifiers, range.clone());
        });
        let token = range.start;
        assert_eq!(result, Err(InternalError::TokenOutOfPlace { token }));
    }
}

#[test]
fn a_rewrite_may_hold_another_one_unless_both_are_of_modifiers() {
    // `if (a) if (b) 1l;` with both bodies in braces, and the suffix of the literal.
    let result = rewrite("{ x 1l ; }", RewriteKind::Braces, |b, t| {
        b.made(made("{"));
        b.token(t[0]);
        b.start_rewrite(RewriteKind::Braces, t[1]..t[2] + 1);
        b.made(made("{"));
        b.start_rewrite(RewriteKind::LongSuffix, t[1]..t[1] + 1);
        b.made(made("1L"));
        b.end();
        b.token(t[2]);
        b.made(made("}"));
        b.end();
        b.made(made("}"));
    });
    result.unwrap();
    let result = rewrite("{ static final }", RewriteKind::Modifiers, |b, t| {
        b.start_rewrite(RewriteKind::Modifiers, t[0]..t[1] + 1);
        b.token(t[1]);
        b.token(t[0]);
        b.end();
    });
    assert_eq!(result, Err(InternalError::RewriteOutOfPlace));
    // The space of a comment among them is the exception.
    let result = rewrite("{ static //a\nfinal }", RewriteKind::Modifiers, |b, t| {
        b.token(t[2]);
        b.start_rewrite(RewriteKind::LineCommentSpace, t[1]..t[1] + 1);
        b.made(made("// a"));
        b.end();
        b.token(t[0]);
    });
    result.unwrap();
}

#[test]
fn a_rewrite_names_the_bytes_that_it_replaces() {
    let elements = rewrite("a  static final  b", RewriteKind::Modifiers, |b, t| {
        b.token(t[1]);
        b.token(t[0]);
    });
    let range = TextRange::new(Offset::new(3), Offset::new(15)).unwrap();
    let kind = RewriteKind::Modifiers;
    assert_eq!(elements.unwrap()[1], Element::Rewrite { kind, range });
}

#[test]
fn a_copy_starts_and_ends_with_text() {
    for (text, range) in [
        ("a b", 0..2),
        ("a b", 1..3),
        ("a§0020b", 0..2),
        ("a§0020b", 1..3),
    ] {
        let token = range.start;
        let result = build(text, |b, _| b.copy(range));
        assert_eq!(
            result,
            Err(InternalError::TokenOutOfPlace { token }),
            "{text}"
        );
    }
}

#[test]
fn a_groups_width_is_what_it_holds_and_what_follows_it_on_its_line() {
    let elements = build("aaa bbbb ccccc dd e ffff", |b, t| {
        b.start_group();
        b.token(t[0]);
        b.line();
        b.start_group();
        b.token(t[1]);
        b.soft_line();
        b.token(t[2]);
        b.end();
        b.end();
        b.token(t[3]);
        b.space();
        b.token(t[4]);
        b.space();
        b.hard_line();
        b.token(t[5]);
    });
    // 3 + 1 + 4 + 5, and 4 + 5, and after both 2 + 1 + 1. The space before the break is nothing.
    assert_eq!(widths(&elements.unwrap()), [Some(17), Some(13)]);
}

#[test]
fn a_break_that_is_always_made_breaks_every_group_around_it_and_no_other() {
    let elements = build("a b c", |b, t| {
        b.start_group();
        b.start_group();
        b.token(t[0]);
        b.end();
        b.start_group();
        b.hard_line();
        b.token(t[1]);
        b.end();
        b.end();
        b.start_group();
        b.token(t[2]);
        b.end();
    });
    assert_eq!(widths(&elements.unwrap()), [None, Some(1), None, Some(1)]);
}

#[test]
fn text_that_spans_lines_breaks_its_groups_unless_it_is_a_comment() {
    // `a`, and then `b` with the first line of what is after it, and with `e` after a comment.
    for (text, breaks, widths_of_groups) in [
        ("a b \"\"\"\n d\"\"\" e", true, [Some(6), None]),
        ("a b /* c\n d */ e", false, [Some(8), Some(7)]),
    ] {
        let elements = build(text, |b, t| {
            b.start_group();
            b.token(t[0]);
            b.end();
            b.start_group();
            b.token(t[1]);
            b.space();
            b.token(t[2]);
            b.token(t[3]);
            b.end();
        });
        let elements = elements.unwrap();
        assert_eq!(widths(&elements), widths_of_groups, "{text}");
        let copied = elements.iter().find_map(|element| match element {
            Element::Copied { breaks, .. } => Some(*breaks),
            _ => None,
        });
        assert_eq!(copied, Some(breaks), "{text}");
    }
}

#[test]
fn a_width_counts_code_points() {
    let elements = build("\"😀中\" §0061", |b, t| {
        b.start_group();
        b.token(t[0]);
        b.token(t[1]);
        b.end();
    });
    // An escape counts as it is written, and here it is six characters.
    assert_eq!(widths(&elements.unwrap()), [Some(10)]);
}

#[test]
fn whitespace_that_meets_counts_once() {
    let elements = build("a b", |b, t| {
        b.start_group();
        b.token(t[0]);
        b.space();
        b.space();
        b.line();
        b.space();
        b.token(t[1]);
        b.end();
    });
    assert_eq!(widths(&elements.unwrap()), [Some(3)]);
}

#[test]
fn an_item_of_a_fill_is_measured_to_the_next_separator() {
    let elements = build("aaa bbbb ccccc dd", |b, t| {
        b.start_fill();
        b.token(t[0]);
        b.start_indent(IndentKind::Continuation);
        b.line();
        b.token(t[1]);
        b.soft_line();
        b.token(t[2]);
        b.end();
        b.end();
        b.token(t[3]);
    });
    // What follows the fill is on the line of its last item.
    assert_eq!(widths(&elements.unwrap()), [Some(4), Some(7)]);
}

#[test]
fn an_item_of_a_fill_that_holds_a_break_is_measured_to_that_break() {
    let elements = build("a bb ccc dddd ee", |b, t| {
        b.start_fill();
        b.token(t[0]);
        for item in [t[1], t[2]] {
            b.line();
            b.token(item);
            b.hard_line();
        }
        b.token(t[3]);
        b.end();
        b.token(t[4]);
    });
    assert_eq!(widths(&elements.unwrap()), [Some(2), Some(3)]);
}

#[test]
fn a_break_in_an_indent_in_a_fill_ends_each_item_that_holds_one() {
    let elements = build("a bb ccc dddd", |b, t| {
        b.start_fill();
        b.token(t[0]);
        b.start_indent(IndentKind::Continuation);
        for item in [t[1], t[2]] {
            b.line();
            b.token(item);
            b.hard_line();
        }
        b.token(t[3]);
        b.end();
        b.end();
    });
    assert_eq!(widths(&elements.unwrap()), [Some(2), Some(3)]);
}

#[test]
fn a_break_in_what_hangs_leaves_its_group_flat_after_the_first_line() {
    let forced = |ends_line: bool| {
        let elements = build("a b c d e", |b, t| {
            b.start_group();
            b.start_group();
            b.token(t[0]);
            b.start_hanging(true);
            b.token(t[1]);
            if ends_line {
                b.end_first_line();
            }
            b.hard_line();
            b.token(t[2]);
            b.end();
            b.token(t[3]);
            b.end();
            b.end();
            b.token(t[4]);
        });
        let groups = elements.unwrap().into_iter().filter_map(|element| {
            if let Element::Group { forced, width, .. } = element {
                Some((forced, width))
            } else {
                None
            }
        });
        groups.collect::<Vec<_>>()
    };
    let [outer, inner] = forced(true)[..] else {
        panic!("two groups");
    };
    // The group is as wide as its line up to the break.
    assert_eq!((outer.0, inner), (true, (false, 2)));
    assert!(forced(false).iter().all(|(forced, _)| *forced));
}

#[test]
fn a_line_element_in_a_group_in_a_fill_is_no_separator() {
    let elements = build("a b c", |b, t| {
        b.start_fill();
        b.token(t[0]);
        b.line();
        b.start_group();
        b.token(t[1]);
        b.line();
        b.token(t[2]);
        b.end();
        b.end();
    });
    assert_eq!(widths(&elements.unwrap()), [Some(3), Some(3)]);
}

#[test]
fn the_break_after_a_line_comment_is_owed_until_the_next_text() {
    let breaks = |elements: &[Element]| {
        elements
            .iter()
            .position(|element| *element == Element::HardLine)
    };
    // The comment ends its group, which is not broken by it, and neither is the next one.
    let elements = build("a //b\n c", |b, t| {
        b.start_group();
        b.token(t[0]);
        b.token(t[1]);
        b.end();
        b.start_group();
        b.space();
        b.token(t[2]);
        b.end();
    });
    let elements = elements.unwrap();
    assert_eq!(widths(&elements), [Some(4), Some(1)]);
    assert_eq!(breaks(&elements), Some(4));

    // A line element after the comment is that break, whatever it is.
    let lines: [fn(&mut Builder<'_>); 3] = [|b| b.line(), |b| b.soft_line(), |b| b.hard_line()];
    for line in lines {
        let elements = build("a //b\n c", |b, t| {
            b.start_group();
            b.token(t[0]);
            b.token(t[1]);
            line(b);
            b.token(t[2]);
            b.end();
        });
        let elements = elements.unwrap();
        assert_eq!(widths(&elements), [None]);
        assert_eq!((breaks(&elements), elements.len()), (Some(3), 6));
    }

    // Nothing is owed at the end of the file.
    let elements = build("//b", |b, t| b.token(t[0]));
    assert_eq!(breaks(&elements.unwrap()), None);
}

#[test]
fn copied_and_made_text_that_ends_in_a_line_comment_owes_a_break_too() {
    let elements = build("{ a //b\n }", |b, t| {
        b.token(t[0]);
        b.copy(t[1]..t[2] + 1);
        b.token(t[3]);
    });
    assert!(elements.unwrap().contains(&Element::HardLine));
    let elements = rewrite("{ //a\n }", RewriteKind::LineCommentSpace, |b, _| {
        b.made(made("// a"));
    });
    assert!(elements.unwrap().contains(&Element::HardLine));
}

/// The case `comments/trailing-spaces` of the reference formatter shows that it does so.
#[test]
fn whitespace_at_the_end_of_a_line_comment_is_left_off() {
    let length = |text: &str| {
        let elements = build(text, add_all);
        match elements.unwrap()[0] {
            Element::Token { len, .. } => len,
            ref other => panic!("{other:?}"),
        }
    };
    assert_eq!(length("//a \t\u{C}"), 3);
    assert_eq!(length("//a \n"), 3);
    // Without the space, the two backslashes would meet, and there would be no escape.
    assert_eq!(length("//a\\ §000a"), 5);
}

#[test]
fn whitespace_that_is_an_escape_takes_no_part_in_the_layout() {
    let elements = build("a§0020b", |b, t| {
        b.start_group();
        b.token(t[0]);
        b.space();
        b.token(t[1]);
        b.space();
        b.token(t[2]);
        b.end();
    });
    let elements = elements.unwrap();
    assert_eq!(widths(&elements), [Some(3)]);
    let spaces = elements
        .iter()
        .filter(|element| **element == Element::Space);
    assert_eq!(spaces.count(), 1);
}

/// The text of the tokens and the breaks of a document, with `|` for a break and `§` for an escape.
fn shape(text: &str, rule: impl FnOnce(&mut Builder<'_>, &[u32])) -> String {
    let tokens = Lexed::new(text);
    let elements = build(text, rule).unwrap();
    let texts = elements.iter().map(|element| match element {
        Element::Token { token, .. } | Element::Escaped { token } => {
            token_text(&tokens, *token).replace("\\u", "§")
        }
        Element::HardLine => "|".to_owned(),
        Element::BlankLine => "||".to_owned(),
        other => format!("{other:?}"),
    });
    texts.collect::<Vec<_>>().join(" ")
}

#[test]
fn an_escape_after_a_line_comment_is_never_put_into_it() {
    // The terminator that ends the comment stays on its line, and the break is still owed.
    assert_eq!(shape("//b§000ac", add_all), "//b §000a | c");
    assert_eq!(shape("//b§000a§0020c", add_all), "//b §000a §0020 | c");
    // Any other escape was on a later line, and stays on one.
    assert_eq!(shape("//b\n§0020c", add_all), "//b | §0020 c");
    assert_eq!(shape("//b\n§000ac", add_all), "//b | §000a c");
    // Also when the comment ends text that is copied.
    let copied = |text| {
        let elements = build(text, |b, t| {
            b.copy(t[0]..t[1] + 1);
            add_all(b, &t[2..]);
        });
        let elements = elements.unwrap();
        elements.iter().position(|e| *e == Element::HardLine)
    };
    assert_eq!(copied("a //b§000ac"), Some(2));
    assert_eq!(copied("a //b\n§000ac"), Some(1));
}

#[test]
fn breaks_that_are_asked_for_are_in_the_document() {
    let text = shape("//b\nc", |b, t| {
        b.token(t[0]);
        b.blank_line();
        b.token(t[1]);
    });
    assert_eq!(text, "//b || c");
}

#[test]
fn a_space_at_the_end_of_a_line_has_no_width() {
    type Rule = fn(&mut Builder<'_>, &[u32]);
    let cases: [(Rule, &[Option<u32>]); 7] = [
        // In a group that ends its line, and in one that does not.
        (
            |b, t| {
                b.start_group();
                b.token(t[0]);
                b.space();
                b.end();
                b.hard_line();
                b.copy(t[1]..t[2] + 1);
            },
            &[Some(3)],
        ),
        (
            |b, t| {
                b.start_group();
                b.start_group();
                b.token(t[0]);
                b.line();
                b.end();
                b.end();
                b.copy(t[1]..t[2] + 1);
            },
            // The copy is `bbb ccc`.
            &[Some(11), Some(11)],
        ),
        // Before the group.
        (
            |b, t| {
                b.token(t[0]);
                b.space();
                b.start_group();
                b.end();
                b.copy(t[1]..t[2] + 1);
            },
            &[Some(7)],
        ),
        // In an item of a fill.
        (
            |b, t| {
                b.start_fill();
                b.token(t[0]);
                b.line();
                b.token(t[1]);
                b.space();
                b.line();
                b.token(t[2]);
                b.space();
                b.end();
            },
            &[Some(3), Some(3)],
        ),
        (
            |b, t| {
                b.start_fill();
                b.token(t[0]);
                b.line();
                b.token(t[1]);
                b.space();
                b.hard_line();
                b.end();
                b.token(t[2]);
            },
            &[Some(3)],
        ),
        (
            |b, t| {
                b.start_fill();
                b.token(t[0]);
                b.line();
                b.token(t[1]);
                b.space();
                b.end();
                b.token(t[2]);
            },
            &[Some(7)],
        ),
        // The space of a separator is not in the item after it.
        (
            |b, t| {
                b.start_fill();
                b.token(t[0]);
                b.line();
                b.end();
                b.copy(t[1]..t[2] + 1);
            },
            &[Some(7)],
        ),
    ];
    for (index, (rule, expected)) in cases.into_iter().enumerate() {
        let elements = build("aaa bbb ccc", rule).unwrap();
        assert_eq!(widths(&elements), expected, "{index}");
    }
}

#[test]
fn an_item_of_a_fill_ends_at_its_first_break_and_may_be_in_a_rewrite() {
    let elements = rewrite("a bb ccc ; e", RewriteKind::Braces, |b, t| {
        b.made(made("{"));
        b.start_fill();
        b.start_rewrite(RewriteKind::Braces, t[0]..t[2] + 1);
        b.made(made("{"));
        b.line();
        b.token(t[0]);
        b.hard_line();
        b.token(t[1]);
        b.hard_line();
        b.token(t[2]);
        b.made(made("}"));
        b.end();
        b.end();
        b.made(made("}"));
    });
    assert_eq!(widths(&elements.unwrap()), [Some(2)]);
}

#[test]
fn whitespace_that_a_moved_comment_loses_has_no_width() {
    let width = |text: &str| {
        let elements = build(text, |b, t| b.token(t[0])).unwrap();
        match elements[0] {
            Element::Copied { width, kind, .. } => (width, kind),
            ref other => panic!("{other:?}"),
        }
    };
    assert_eq!(width("/* c \t\n d */"), (4, CopyKind::Comment));
    // One on a line of its own keeps the space before its end.
    let elements = build("/* c */ a", |b, t| b.copy(t[0]..t[1] + 1)).unwrap();
    assert!(matches!(
        elements[0],
        Element::Copied {
            width: 9,
            breaks: false,
            ..
        }
    ));
    assert_eq!(width("/** c \t\n d */"), (5, CopyKind::Comment));
    // The whitespace of a text block may be part of it.
    assert_eq!(width("\"\"\" \n d\"\"\""), (4, CopyKind::AsWritten));
    let elements = build("/* c \n d */ a", |b, t| b.copy(t[0]..t[1] + 1)).unwrap();
    assert!(matches!(
        elements[0],
        Element::Copied {
            width: 5,
            kind: CopyKind::AsWritten,
            breaks: true,
            ..
        }
    ));
}

/// Groups, fills, rewrites and line comments, each inside the one before, and as many again side by
/// side.
fn many(size: usize) -> (Lexed, impl FnOnce(&Lexed)) {
    let tokens = Lexed::new(&format!("{}a;", "a; //b\n".repeat(size)));
    let build = move |tokens: &Lexed| {
        let written = tokens.written();
        let last = written.last().unwrap() + 1;
        let mut builder = DocumentBuilder::new(tokens);
        for (index, token) in written.iter().enumerate() {
            builder.start_group();
            builder.start_rewrite(RewriteKind::Braces, *token..last);
            builder.start_fill();
            builder.made(made("{"));
            builder.token(*token);
            builder.line();
            if index % 5 == 0 {
                builder.hard_line();
            }
        }
        for _ in written {
            builder.end();
            builder.made(made("}"));
            builder.end();
            builder.end();
        }
        builder.finish().unwrap();
    };
    (tokens, build)
}

#[test]
fn the_work_grows_with_the_file_and_no_faster() {
    let steps = |size| {
        let (tokens, build) = many(size);
        crate::work::of(|| build(&tokens))
    };
    let (small, large) = (steps(100), steps(1000));
    assert!(large < small * 11, "{small} steps, and then {large}");
}

#[test]
fn directives_go_in_any_order_as_a_whole() {
    let is_allowed = |kinds: [SyntaxKind; 2], order: &[usize]| {
        let tokens = Lexed::new("uses a; requires b; }");
        let text: Vec<u32> = (0..tokens.count())
            .filter(|&token| role(&tokens, token) == Role::Text)
            .collect();
        let tokens = tokens
            .with_kind(&[text[0]], kinds[0])
            .with_kind(&[text[3]], kinds[1]);
        let mut builder = DocumentBuilder::new(&tokens);
        builder.start_rewrite(RewriteKind::Directives, text[0]..text[5] + 1);
        for &index in order {
            builder.token(text[index]);
        }
        builder.end();
        builder.token(text[6]);
        builder.finish().is_ok()
    };
    let kinds = [SyntaxKind::UsesKw, SyntaxKind::RequiresKw];
    assert!(is_allowed(kinds, &[3, 4, 5, 0, 1, 2]));
    assert!(is_allowed(kinds, &[0, 1, 2, 3, 4, 5]));
    for order in [
        &[3, 4, 5][..],
        &[3, 4, 2, 0, 1, 5],
        &[0, 1, 2, 0, 1, 2, 3, 4, 5],
    ] {
        assert!(!is_allowed(kinds, order), "{order:?}");
    }
    let is_import = [SyntaxKind::UsesKw, SyntaxKind::ImportKw];
    assert!(!is_allowed(is_import, &[0, 1, 2, 3, 4, 5]));
}
