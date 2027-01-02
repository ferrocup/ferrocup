//! Lists in brackets, with commas between their items. `docs/design/format-style.md` has the layout,
//! under "Types and lists".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};
use ferrocup_text::text_width;

use super::calls::is_kept_in_condition;
use super::rows::{add_rows, rows_of};
use super::{add, children, first_token, lambdas, separated};
use crate::document::{GroupId, IndentKind};
use crate::formatter::Formatter;

/// The width of an argument that is short.
pub(super) const SHORT: usize = 9;

/// Lays out the parameters of a method or the components of a record, and gives the group of the
/// items, which is broken when there is one to a line. It gives none when a comment puts the `)` on a
/// line of its own, because there is room after that for what follows.
///
/// They are all on the line of the `(` if they fit, or else all on the next line, or else one to a
/// line. The `)` is outside the group, so that a line comment before it does not break the list.
pub(super) fn parameters<'t>(
    f: &mut Formatter<'t>,
    list: SyntaxNode<'t>,
    breaks_with: Option<GroupId>,
) -> Option<GroupId> {
    let (open, close) = (list.first_token(), list.last_token());
    let is_item = |child: &SyntaxElement<'t>| !matches!(child, SyntaxElement::Token(token) if [open, close].contains(token));
    f.token(open);
    let mut items = children(list).filter(is_item).peekable();
    let Some(first) = items.peek() else {
        end_empty(f, close);
        return None;
    };
    let first = first_token(*first);
    f.start_indent(IndentKind::Continuation);
    let contents = |f: &mut Formatter<'t>| {
        f.soft_line();
        // One on a line of its own does not break the items.
        f.comments_before(first);
        f.group(|f| {
            let mut items = items.peekable();
            while let Some(item) = items.next() {
                // A `,` that a line comment puts on a line of its own is at a continuation.
                if item.kind() == SyntaxKind::Comma {
                    f.continue_after_comments(first_token(item));
                }
                add(f, item);
                if item.kind() == SyntaxKind::Comma && items.peek().is_some() {
                    f.line();
                }
            }
        })
    };
    let (_, (group, ())) = match breaks_with {
        Some(other) => f.group_breaking_with(other, contents),
        None => f.group(contents),
    };
    f.comments_before(close);
    let is_alone = f.starts_line();
    f.token(close);
    f.end();
    (!is_alone).then_some(group)
}

/// Lays out the arguments of an annotation, which go one to a line when they do not fit, and always
/// when `is_broken`. The `)` is in their group, so that a line comment before it breaks them.
pub(super) fn annotation_arguments<'t>(
    f: &mut Formatter<'t>,
    list: SyntaxNode<'t>,
    is_broken: bool,
) {
    let (open, close) = (list.first_token(), list.last_token());
    let is_item = |child: &SyntaxElement<'t>| !matches!(child, SyntaxElement::Token(token) if [open, close].contains(token));
    f.token(open);
    let mut items = children(list).filter(is_item).peekable();
    let Some(first) = items.peek() else {
        return end_empty(f, close);
    };
    let first = first_token(*first);
    f.indent(IndentKind::Continuation, |f| {
        f.group(|f| {
            if is_broken {
                f.hard_line();
            } else {
                f.soft_line();
            }
            f.comments_before(first);
            separated(f, items);
            f.token(close);
        });
    });
}

/// Adds the only argument of an annotation to a group and an indent that the caller has started, and
/// ends both. It goes to a line of its own when the group does not fit.
pub(super) fn argument_with_name<'t>(f: &mut Formatter<'t>, list: SyntaxNode<'t>) {
    let (open, close) = (list.first_token(), list.last_token());
    f.token(open);
    f.soft_line();
    for argument in list.children() {
        f.comments_before(argument.first_token());
        f.node(argument);
    }
    f.token(close);
    f.end();
    f.end();
}

/// Adds type parameters or type arguments to a group that the caller has started, and ends the group.
/// It is broken after the `<` when it does not fit, with the types on the next line or one to a line.
///
/// The `>` is outside the group, so that a line comment before it does not break the list.
///
/// Gives the group of the items, when there are any.
pub(super) fn type_list<'t>(f: &mut Formatter<'t>, list: SyntaxNode<'t>) -> Option<GroupId> {
    let (open, close) = (list.first_token(), list.last_token());
    let is_item = |child: &SyntaxElement<'t>| !matches!(child, SyntaxElement::Token(token) if [open, close].contains(token));
    f.token(open);
    let mut items = children(list).filter(is_item).peekable();
    let Some(first) = items.peek() else {
        f.end();
        end_empty(f, close);
        return None;
    };
    let first = first_token(*first);
    let of_items = f.indent(IndentKind::Continuation, |f| {
        f.soft_line();
        f.comments_before(first);
        let (group, ()) = f.group(|f| separated(f, items));
        f.comments_before(close);
        group
    });
    f.end();
    f.token(close);
    Some(of_items)
}

/// Which lambdas stay on the line of the `(` when they are the only argument and do not fit there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hanging {
    None,
    /// Those that give an expression, which is indented as the other arguments of the call are.
    Expressions,
    /// Those that give an expression, which is indented from the line that the lambda starts on.
    ExpressionsFromLine,
    /// All of them, with what they give indented from the line that the lambda starts on.
    All,
}

/// Lays out the arguments of a call, or of an object or a constant that is created.
pub(super) fn call_arguments<'t>(f: &mut Formatter<'t>, list: SyntaxNode<'t>) {
    let created = list.parent();
    let hanging = match created {
        Some(call) if is_condition(call) || is_kept_in_condition(call) => Hanging::None,
        // The body of a class follows them.
        Some(call) if call.last_token() != list.last_token() => Hanging::ExpressionsFromLine,
        _ => Hanging::All,
    };
    arguments(f, list, hanging);
}

/// Whether an expression is all that is in the parentheses after a keyword, where nothing in it hangs.
pub(super) fn is_condition(expression: SyntaxNode<'_>) -> bool {
    let Some(parent) = expression.parent() else {
        return false;
    };
    match parent.kind() {
        SyntaxKind::IfClause
        | SyntaxKind::WhileStmt
        | SyntaxKind::SwitchStmt
        | SyntaxKind::SwitchExpr => true,
        // The first expression of a `for`.
        SyntaxKind::ExprList => {
            let before = std::iter::successors(expression.first_token().previous(), |token| {
                token.previous()
            });
            let before = before.into_iter().find(|token| !token.is_skipped());
            before.is_some_and(|before| before.kind() == SyntaxKind::LParen)
        }
        _ => false,
    }
}

/// Lays out the patterns for the components of a record, which go one to a line when they do not fit. The
/// `)` is outside their group, so that a line comment before it does not break them.
pub(super) fn component_patterns<'t>(f: &mut Formatter<'t>, list: SyntaxNode<'t>) {
    let (open, close) = (list.first_token(), list.last_token());
    let is_item = |child: &SyntaxElement<'t>| !matches!(child, SyntaxElement::Token(token) if [open, close].contains(token));
    f.token(open);
    let mut items = children(list).filter(is_item).peekable();
    let Some(first) = items.peek() else {
        return end_empty(f, close);
    };
    let first = first_token(*first);
    f.indent(IndentKind::Continuation, |f| {
        f.group(|f| {
            f.soft_line();
            f.comments_before(first);
            separated(f, items);
        });
    });
    f.token(close);
}

/// Lays out the arguments of a call. `hanging` says which lambda stays on the line of the `(`.
///
/// They are all on the line of the `(` if they fit, or else all on the next line, or else one to a
/// line. When each is short, as many go to a line as fit. When they do not fit on the next line
/// and the first is a format string, that is on a line of its own, and the others are a list after it. The
/// `)` is in their group, so that a line comment before it breaks them.
pub(super) fn arguments<'t>(f: &mut Formatter<'t>, list: SyntaxNode<'t>, hanging: Hanging) {
    let (open, close) = (list.first_token(), list.last_token());
    let is_item = |child: &SyntaxElement<'t>| !matches!(child, SyntaxElement::Token(token) if [open, close].contains(token));
    f.token(open);
    let items: Vec<_> = children(list).filter(is_item).collect();
    let Some((first, rest)) = items.split_first() else {
        return end_empty(f, close);
    };
    if let SyntaxElement::Node(lambda) = *first
        && rest.is_empty()
        && lambda.kind() == SyntaxKind::LambdaExpr
        && hanging != Hanging::None
    {
        let has_block = lambdas::has_block(lambda);
        if !has_block || hanging == Hanging::All {
            let group = f.start_group();
            f.indent_if_broken(group, |f| {
                f.soft_line();
                f.comments_before(lambda.first_token());
                f.hanging(hanging != Hanging::Expressions, |f| f.node(lambda));
                f.token(close);
            });
            return f.end();
        }
    }
    let rows = if f.has_region(list) {
        None
    } else {
        rows_of(f, list)
    };
    let add_list = |f: &mut Formatter<'t>, items: &[SyntaxElement<'t>], can_fill: bool| {
        let nodes = items.iter().filter_map(|item| item.node());
        let is_filled = can_fill && items.len() > 1 && are_short(f, nodes);
        let add_items = |f: &mut Formatter<'t>| separated(f, items.iter().copied());
        if is_filled {
            f.fill(add_items);
        } else {
            f.group(add_items);
        }
    };
    f.indent(IndentKind::Continuation, |f| {
        f.group(|f| {
            f.soft_line();
            let can_fill = f.has_only_comments_to_fill_with(close);
            f.comments_before(first_token(*first));
            match rest {
                _ if let Some(rows) = rows => add_rows(f, list, items.iter().copied(), rows),
                [comma, rest @ ..] if first.node().is_some_and(is_format_string) => {
                    f.group(|f| {
                        add(f, *first);
                        add(f, *comma);
                        f.line();
                        let can_fill = f.has_only_comments_to_fill_with(close);
                        if let Some(first) = rest.first() {
                            f.comments_before(first_token(*first));
                        }
                        add_list(f, rest, can_fill);
                    });
                }
                _ => add_list(f, &items, can_fill),
            }
            f.token(close);
        });
    });
}

/// Whether each argument or value of a list is so short that the list is filled. A line comment that
/// follows one on its line, before the comma, counts for its width. With a line comment in one, or a
/// comment on lines of its own, the list is not filled.
pub(super) fn are_short<'t>(
    f: &Formatter<'t>,
    items: impl Iterator<Item = SyntaxNode<'t>>,
) -> bool {
    let mut items = items;
    items.all(|item| {
        // What is between those tokens is gone through with the one after it.
        let is_added =
            |token: &SyntaxToken<'t>| !token.is_skipped() && !f.is_left_out(token.id().get());
        let mut added = item.tokens().filter(is_added);
        let beside = width_of_comment_before_first(f, item.first_token())
            + width_of_comment_after(f, item.last_token());
        let is_short = flat_width(f, item, SHORT).is_some_and(|width| width + beside <= SHORT);
        is_short && !has_line_comment(f, item) && !added.any(|token| follows_own_line(f, token))
    })
}

/// Whether a line comment is between the tokens of an argument or a value, which then takes several lines.
fn has_line_comment<'t>(f: &Formatter<'t>, item: SyntaxNode<'t>) -> bool {
    item.tokens().any(|token| {
        #[cfg(test)]
        crate::work::add(1);
        // The one that ends a region is no comment of the list.
        f.is_plain_line_comment(token) && !f.is_inside_region(token)
    })
}

/// The width of the block comments between the `(` of a list and its first argument, each with the
/// space after it. Those before a later argument do not count, as google-java-format 2.0.0 has it.
fn width_of_comment_before_first<'t>(f: &Formatter<'t>, token: SyntaxToken<'t>) -> usize {
    let mut width = 0;
    let mut before = token.previous();
    while let Some(previous) = before.filter(|previous| previous.is_skipped()) {
        #[cfg(test)]
        crate::work::add(1);
        if previous.kind() == SyntaxKind::BlockComment && !f.is_left_out(previous.id().get()) {
            width += text_width(previous.text()) + 1;
        }
        before = previous.previous();
    }
    let is_first = before.is_some_and(|before| before.kind() == SyntaxKind::LParen);
    if is_first { width } else { 0 }
}

/// The width of a line comment that follows a token on its line, with the space before it.
fn width_of_comment_after<'t>(f: &Formatter<'t>, token: SyntaxToken<'t>) -> usize {
    let after = std::iter::successors(token.next(), |token| token.next());
    let mut on_the_line = after.take_while(|token| {
        #[cfg(test)]
        crate::work::add(1);
        token.is_skipped() && token.kind() != SyntaxKind::LineTerminator
    });
    let comment = on_the_line.find(|token| f.is_plain_line_comment(*token));
    comment
        // The one that ends a region is no comment of the list.
        .filter(|comment| !f.is_inside_region(*comment))
        .map_or(0, |comment| 1 + f.line_comment_width(comment))
}

/// Whether a comment on lines of its own is before a token, what is left out apart.
fn follows_own_line<'t>(f: &Formatter<'t>, token: SyntaxToken<'t>) -> bool {
    let mut ends_line = false;
    let mut is_comment = false;
    let before = std::iter::successors(token.previous(), |token| token.previous());
    let is_between =
        |token: &SyntaxToken<'t>| token.is_skipped() || f.is_left_out(token.id().get());
    for token in before.take_while(is_between) {
        #[cfg(test)]
        crate::work::add(1);
        if token.kind() == SyntaxKind::LineTerminator {
            if is_comment {
                return true;
            }
            ends_line = true;
        } else if token.kind().is_comment() {
            // The one that ends a region is no comment of the list.
            is_comment = ends_line && (is_comment || !f.is_inside_region(token));
        }
    }
    false
}

/// Whether an argument or an operand is so short that a list of such ones is filled. The case
/// `types/arguments` shows the width.
pub(super) fn is_short<'t>(f: &Formatter<'t>, argument: SyntaxNode<'t>) -> bool {
    flat_width(f, argument, SHORT).is_some()
}

/// The width that an expression has on one line, or none when that is more than `most` or when it takes
/// several lines.
pub(super) fn flat_width<'t>(
    f: &Formatter<'t>,
    node: SyntaxNode<'t>,
    most: usize,
) -> Option<usize> {
    let mut width = 0;
    let mut previous = None;
    let is_added =
        |token: &SyntaxToken<'t>| !token.is_skipped() && !f.is_left_out(token.id().get());
    for token in node.tokens().filter(is_added) {
        let has_space = previous.is_some_and(|previous| has_space(previous, token));
        width += text_width(token.text()) + usize::from(has_space);
        // A block or a body with something in it takes several lines.
        let is_in_body = previous.is_some_and(|previous| {
            previous.kind() == SyntaxKind::LBrace
                && matches!(
                    previous.parent().kind(),
                    SyntaxKind::Block | SyntaxKind::ClassBody
                )
                && token.kind() != SyntaxKind::RBrace
        });
        // So does an array that a comma ends.
        let ends_in_comma = token.kind() == SyntaxKind::RBrace
            && previous.is_some_and(|previous| previous.kind() == SyntaxKind::Comma)
            && token.parent().children().next().is_some();
        if width > most || is_in_body || ends_in_comma || token.kind() == SyntaxKind::TextBlock {
            return None;
        }
        previous = Some(token);
    }
    Some(width)
}

/// Whether the layout has a space between two tokens of a short expression on one line.
fn has_space(before: SyntaxToken<'_>, after: SyntaxToken<'_>) -> bool {
    let is_word = |token: SyntaxToken<'_>| {
        let mut text = token.text().chars();
        text.next()
            .is_some_and(|first| !first.is_ascii_punctuation() || "_$\\\"'".contains(first))
    };
    let is_between = |token: SyntaxToken<'_>| {
        matches!(
            token.parent().kind(),
            SyntaxKind::BinaryExpr
                | SyntaxKind::AssignExpr
                | SyntaxKind::ConditionalExpr
                | SyntaxKind::LambdaExpr
                | SyntaxKind::InstanceofExpr
                | SyntaxKind::IntersectionType
        )
    };
    // The tokens of `>>` are one operator.
    let is_joined = before.kind() == SyntaxKind::Gt
        && before.parent() == after.parent()
        && before.range().end() == after.range().start();
    let ends_cast =
        before.kind() == SyntaxKind::RParen && before.parent().kind() == SyntaxKind::CastExpr;
    let ends_annotation = before.kind() == SyntaxKind::RParen
        && before.parent().kind() == SyntaxKind::AnnotationArguments;
    let are_prefixes = [SyntaxKind::Plus, SyntaxKind::Minus].contains(&before.kind())
        && [before, after].map(|token| token.parent().kind()) == [SyntaxKind::PrefixExpr; 2];
    let starts_braces = after.kind() == SyntaxKind::LBrace
        && ![SyntaxKind::LBrace, SyntaxKind::LParen].contains(&before.kind());
    (is_word(before) && (is_word(after) || after.kind() == SyntaxKind::At))
        || ends_annotation
        || are_prefixes
        || starts_braces
        || ((is_between(before) || is_between(after)) && !is_joined)
        || before.kind() == SyntaxKind::Comma
        || ends_cast
}

/// Whether an argument is a string with a `%`, or strings joined by `+` of which one has a `%`. The
/// reference formatter takes such a one for a format string, whatever is called.
fn is_format_string(argument: SyntaxNode<'_>) -> bool {
    let is_string = |node: SyntaxNode<'_>| {
        node.kind() == SyntaxKind::LiteralExpr
            && matches!(
                node.first_token().kind(),
                SyntaxKind::StringLiteral | SyntaxKind::TextBlock
            )
    };
    let has_percent = |node: SyntaxNode<'_>| {
        let text = node.first_token().text();
        text.contains('%') || has_escaped_percent(text)
    };
    if argument.kind() == SyntaxKind::BinaryExpr {
        let is_plus = |part: SyntaxElement<'_>| match part {
            SyntaxElement::Node(node) => is_string(node),
            SyntaxElement::Token(token) => token.kind() == SyntaxKind::Plus,
        };
        children(argument).all(is_plus) && argument.children().any(has_percent)
    } else {
        is_string(argument) && has_percent(argument)
    }
}

/// Whether a text has a `%` that is written as a Unicode escape. A `\\` is not the start of one (JLS
/// 3.3).
fn has_escaped_percent(text: &str) -> bool {
    let mut rest = text;
    while let Some((_, after)) = rest.split_once('\\') {
        if after.starts_with('u') && after.trim_start_matches('u').starts_with("0025") {
            return true;
        }
        rest = after.strip_prefix('\\').unwrap_or(after);
    }
    false
}

/// Adds the bracket that ends a list without an item. A comment in the list stays there, with a space
/// after it.
pub(super) fn end_empty<'t>(f: &mut Formatter<'t>, close: SyntaxToken<'t>) {
    if f.has_comments_before(close) {
        f.indent(IndentKind::Continuation, |f| {
            f.comments_before(close);
            f.space();
            f.token(close);
        });
    } else {
        f.token(close);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ferrocup_config::FormatterSettings;
    use ferrocup_java_parser::parse;
    use ferrocup_java_version::JavaVersion;
    use ferrocup_text::SourceText;

    use super::*;

    fn with_argument<T>(
        argument: &str,
        read: impl for<'t> FnOnce(&Formatter<'t>, SyntaxNode<'t>) -> T,
    ) -> T {
        let text = SourceText::from_string(format!("enum A {{ B({argument}) }}")).unwrap();
        let parsed = parse(&Arc::new(text), JavaVersion::JAVA_26).unwrap();
        assert_eq!(parsed.errors, []);
        let is_list = |node: &SyntaxNode<'_>| node.kind() == SyntaxKind::Arguments;
        let mut nodes = parsed.tree.root().descendants();
        let settings = FormatterSettings::default();
        let formatter = Formatter::new(&parsed.tree, &settings);
        let list = nodes.find(is_list).unwrap();
        read(&formatter, list.children().next().unwrap())
    }

    /// Nine columns are short and ten are not, however the input writes the spaces of the layout.
    #[test]
    fn the_width_of_an_argument_is_that_of_its_layout() {
        for (argument, is_as_expected) in [
            ("1 + 2 + 3", true),
            ("1+2+34", false),
            ("a?b:c", true),
            ("a?b:cd", false),
            ("(A&B)c", true),
            ("(A&B)cd", false),
            ("a->1234", true),
            ("a->12345", false),
            ("a>>>123", true),
            ("a>>>1234", false),
            ("(int)123", true),
            ("(int)1234", false),
            ("f(1,2,3)", false),
            ("new A[]{}", false),
            ("new A(){}", false),
            ("new @B C()", false),
            ("(@Bcd() A)e", false),
            // What is left out has no width.
            ("(@Bc() A)d", true),
            ("(a)->1234", true),
            ("(a)->12345", false),
            ("- -12345", true),
            ("- -1234567", false),
            ("new €bc()", true),
            ("new €bcd()", false),
            ("a->{}", true),
            ("a->{;}", true),
            ("a->{b();}", false),
        ] {
            assert_eq!(
                with_argument(argument, is_short),
                is_as_expected,
                "{argument}"
            );
        }
    }

    /// Looking for a comment before each token of a short argument goes through what is left out once.
    #[test]
    fn the_work_grows_with_what_is_left_out_and_no_faster() {
        let work = |semicolons: usize| {
            let argument = format!("a -> {{{}}}", ";\n".repeat(semicolons));
            with_argument(&argument, |f, argument| {
                crate::work::of(|| assert!(are_short(f, std::iter::once(argument))))
            })
        };
        let (few, many) = (work(1_000), work(10_000));
        assert!(few >= 1_000 && many < 11 * few, "{few} and {many}");
    }

    #[test]
    fn a_format_string_has_a_percent_sign_that_can_be_an_escape() {
        let escape = format!("{}u", '\\');
        for (argument, is_as_expected) in [
            ("\"%s\"".to_owned(), true),
            ("\"a\" + \"%s\"".to_owned(), true),
            ("\"%s\" + a".to_owned(), false),
            ("\"u0025\"".to_owned(), false),
            (format!("\"{escape}0025\""), true),
            (format!("\"{escape}u0025\""), true),
            (format!("\"\\{escape}0025\""), false),
        ] {
            assert_eq!(
                with_argument(&argument, |_, argument| is_format_string(argument)),
                is_as_expected,
                "{argument}"
            );
        }
    }
}
