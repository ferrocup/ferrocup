//! The statements that decide what runs next: `if`, the loops, jumps, labels, `assert` and
//! `synchronized`. `docs/design/format-style.md` has the layout, under "Control flow".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use super::annotations::Modifiers;
use super::statements::BlockStyle;
use super::variables::variables;
use super::{add, children, first_token, separated};
use crate::document::IndentKind;
use crate::formatter::{EmptyLine, Formatter};

/// Lays out an `if` with what comes after each `else`. An `else` is on the line of the `}` before it,
/// and starts a line after a body without braces.
pub(super) fn if_statement<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut follows_block = false;
    for part in children(node) {
        match part {
            SyntaxElement::Token(keyword) => {
                if follows_block {
                    f.space();
                } else {
                    f.line_break_before(keyword, EmptyLine::Never);
                }
                f.token(keyword);
            }
            SyntaxElement::Node(clause) if clause.kind() == SyntaxKind::IfClause => {
                if clause.first_token() != node.first_token() {
                    f.space();
                }
                f.node(clause);
                follows_block = clause
                    .children()
                    .last()
                    .is_some_and(|body| is_block(f, body));
            }
            SyntaxElement::Node(statement) => body(f, statement),
        }
    }
}

/// Whether a statement is a block, or becomes one.
fn is_block<'t>(f: &Formatter<'t>, statement: SyntaxNode<'t>) -> bool {
    statement.kind() == SyntaxKind::Block || f.new_braces(statement).is_some()
}

/// Lays out an `if (a) b();` or a `while (a) b();`.
pub(super) fn with_condition<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut is_after = false;
    for part in children(node) {
        match part {
            SyntaxElement::Node(statement) if is_after => body(f, statement),
            _ => {
                if part.kind() == SyntaxKind::LParen {
                    f.space();
                }
                add(f, part);
                is_after = part.kind() == SyntaxKind::RParen;
            }
        }
    }
}

/// Adds the statement that a header is for.
///
/// A block is on the line of the header. So is any other statement if it fits there on one line, and
/// otherwise it starts the next line. An empty one always does. One that is put in braces is a block.
fn body<'t>(f: &mut Formatter<'t>, statement: SyntaxNode<'t>) {
    if let Some(tokens) = f.new_braces(statement) {
        f.space();
        let is_kept_together = BlockStyle::of(statement).is_kept_together;
        return f.in_braces(statement, tokens, is_kept_together);
    }
    match statement.kind() {
        SyntaxKind::Block => {
            f.space();
            f.node(statement);
        }
        SyntaxKind::EmptyStmt => f.indent(IndentKind::Block, |f| {
            f.line_break_before(statement.first_token(), EmptyLine::Never);
            f.node(statement);
        }),
        _ => {
            f.group(|f| {
                f.indent(IndentKind::Block, |f| {
                    f.line();
                    f.node(statement);
                });
            });
        }
    }
}

/// Lays out a `do`. Its `while` is on the line of the `}`, and starts a line after a body without
/// braces, unless the `do` is itself such a body and fits on the line of its header.
pub(super) fn do_statement<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut parts = children(node);
    let (Some(keyword), Some(SyntaxElement::Node(statement))) = (parts.next(), parts.next()) else {
        return;
    };
    let is_body = node.parent().is_some_and(|parent| {
        matches!(
            parent.kind(),
            SyntaxKind::IfStmt
                | SyntaxKind::IfClause
                | SyntaxKind::WhileStmt
                | SyntaxKind::DoStmt
                | SyntaxKind::ForStmt
                | SyntaxKind::ForEachStmt
        )
    });
    add(f, keyword);
    body(f, statement);
    for part in parts {
        match part {
            SyntaxElement::Token(token) if token.kind() == SyntaxKind::WhileKw => {
                if is_block(f, statement) {
                    f.space();
                } else if is_body {
                    f.line();
                } else {
                    f.line_break_before(token, EmptyLine::Never);
                }
            }
            SyntaxElement::Token(token) if token.kind() == SyntaxKind::LParen => f.space(),
            _ => {}
        }
        add(f, part);
    }
}

/// Lays out a `for` with three parts. They go one to a line when they do not fit on that of the `for`.
pub(super) fn for_statement<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let [
        keyword,
        open,
        header @ ..,
        close,
        SyntaxElement::Node(statement),
    ] = parts.as_slice()
    else {
        return;
    };
    add(f, *keyword);
    f.space();
    add(f, *open);
    f.group(|f| {
        f.indent(IndentKind::Continuation, |f| {
            if let Some(first) = header.first() {
                f.comments_before(first_token(*first));
            }
            let mut semicolons = 0;
            for (index, part) in header.iter().enumerate() {
                match part {
                    SyntaxElement::Node(list) if list.kind() == SyntaxKind::ExprList => {
                        if semicolons == 0 {
                            initializers(f, *list);
                        } else {
                            updates(f, *list);
                        }
                    }
                    SyntaxElement::Token(semicolon)
                        if semicolons == 0
                            && index > 0
                            && header.first().is_some_and(|first| declares_one(*first)) =>
                    {
                        // After a declaration of one variable, a `;` that a comment puts on a
                        // line of its own is at
                        // one more continuation.
                        f.continue_after_comments(*semicolon);
                        add(f, *part);
                    }
                    _ => add(f, *part),
                }
                if part.kind() == SyntaxKind::Semi {
                    semicolons += 1;
                    // The last one has a space after it also when nothing comes before the `)`, but
                    // for a line comment, which breaks the header at each `;` then.
                    if semicolons == 2 && index + 1 == header.len() && !f.ends_in_line_comment() {
                        f.space();
                    } else {
                        f.line();
                    }
                }
            }
        });
    });
    add(f, *close);
    body(f, *statement);
}

/// Adds the expressions that a `for` starts with, which go one to a line when they do not fit.
fn initializers<'t>(f: &mut Formatter<'t>, list: SyntaxNode<'t>) {
    if children(list).nth(1).is_none() {
        separated(f, children(list));
    } else {
        f.group(|f| f.indent(IndentKind::Continuation, |f| separated(f, children(list))));
    }
}

/// Adds what a `for` does after each round. As many go to a line as fit, and one after another that
/// takes several lines starts a line.
fn updates<'t>(f: &mut Formatter<'t>, list: SyntaxNode<'t>) {
    f.comments_before(list.first_token());
    let mut parts = children(list);
    let Some(first) = parts.next() else {
        return;
    };
    let rest: Vec<_> = parts.collect();
    if rest.is_empty() {
        return add(f, first);
    }
    f.indent(IndentKind::Continuation, |f| {
        // A comment can break the lines, and those would then not be the same the next time.
        if f.has_comments_before(list.last_token()) {
            f.group(|f| separated(f, children(list)));
            return;
        }
        let (mut previous, ()) = f.group(|f| add(f, first));
        for part in rest {
            if part.kind() == SyntaxKind::Comma {
                add(f, part);
            } else {
                let (_, (update, ())) = f.group_breaking_with(previous, |f| {
                    f.line();
                    f.group(|f| add(f, part))
                });
                previous = update;
            }
        }
    });
}

/// Lays out a list of expressions in the parentheses of a `for`.
pub(super) fn expressions<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    f.group(|f| separated(f, children(node)));
}

/// Lays out a `for` over the elements of something, which goes to the next line when it does not fit.
pub(super) fn for_each<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let [
        keyword,
        open,
        variable,
        colon,
        iterated,
        close,
        SyntaxElement::Node(statement),
    ] = parts.as_slice()
    else {
        return;
    };
    add(f, *keyword);
    f.space();
    add(f, *open);
    add(f, *variable);
    f.indent(IndentKind::Continuation, |f| {
        f.space();
        add(f, *colon);
        f.group(|f| {
            f.line();
            add(f, *iterated);
        });
    });
    add(f, *close);
    body(f, *statement);
}

/// Lays out the variables that are declared in the parentheses of a `for` or a `try`. The type goes to
/// the next line, after the annotations, when they do not fit. In a `try` it also does when one of the
/// annotations has an argument.
pub(super) fn variables_in_header<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let (modifiers, rest) = match parts.as_slice() {
        [first, rest @ ..] if first.kind() == SyntaxKind::Modifiers => (Some(*first), rest),
        all => (None, all),
    };
    let Some((declared_type, declarators)) = rest.split_first() else {
        return;
    };
    let modifiers = modifiers.map(|modifiers| Modifiers::before_type(f, modifiers));
    let Some(modifiers) = modifiers else {
        return variables(f, &[], *declared_type, declarators, None);
    };
    let of_type = Modifiers::of_type(Some(&modifiers));
    if !modifiers.are_placed() {
        modifiers.on_the_line(f);
        return variables(f, of_type, *declared_type, declarators, None);
    }
    let header = node.parent().map(SyntaxNode::kind);
    let is_resource = header == Some(SyntaxKind::Resources);
    f.comments_before(node.first_token());
    f.group(|f| {
        // The parts of a `for` with a `;` are at a continuation already.
        let is_indented = header == Some(SyntaxKind::ForStmt);
        if !is_indented {
            f.start_indent(IndentKind::Continuation);
        }
        if is_resource && modifiers.have_arguments() {
            modifiers.on_lines(f, first_token(*declared_type));
        } else {
            modifiers.on_one_line(f);
        }
        variables(f, of_type, *declared_type, declarators, None);
        if !is_indented {
            f.end();
        }
    });
}

/// Lays out a statement with a label, which has a line of its own.
pub(super) fn labeled<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    for part in children(node) {
        if let SyntaxElement::Node(statement) = part {
            f.line_break_before(statement.first_token(), EmptyLine::Never);
        }
        add(f, part);
    }
}

/// Lays out a `break` or a `continue`. What a comment puts on a line of its own is at a continuation.
pub(super) fn jump_to_label<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    f.comments_before(node.first_token());
    f.indent(IndentKind::Continuation, |f| jump(f, node));
}

/// Lays out a `return`, a `throw` or a `yield`. What starts with a text block goes to the next line, at a
/// continuation, because a text block starts a line. After a `throw` it stays, as in
/// google-java-format.
pub(super) fn jump<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    for (index, part) in children(node).enumerate() {
        if index > 0
            && node.kind() != SyntaxKind::ThrowStmt
            && first_token(part).kind() == SyntaxKind::TextBlock
        {
            f.indent(IndentKind::Continuation, |f| {
                f.hard_line();
                add(f, part);
            });
            continue;
        }
        if index > 0 && part.kind() != SyntaxKind::Semi {
            f.space();
        }
        add(f, part);
    }
}

/// Lays out an `assert`. When it does not fit, its `:` starts the next line.
pub(super) fn assertion<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let [keyword, condition, colon, detail, semicolon] = parts.as_slice() else {
        return jump(f, node);
    };
    add(f, *keyword);
    f.space();
    f.comments_before(first_token(*condition));
    f.indent(IndentKind::Continuation, |f| {
        f.group(|f| {
            add(f, *condition);
            f.line();
            add(f, *colon);
            f.space();
            add(f, *detail);
        });
    });
    add(f, *semicolon);
}

/// Lays out a `synchronized`. What it locks goes to the next line when it does not fit.
pub(super) fn synchronized<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let parts: Vec<_> = children(node).collect();
    let [keyword, open, lock, close, block] = parts.as_slice() else {
        return;
    };
    add(f, *keyword);
    f.space();
    add(f, *open);
    f.group(|f| {
        f.indent(IndentKind::Continuation, |f| {
            f.soft_line();
            add(f, *lock);
        });
    });
    add(f, *close);
    f.space();
    add(f, *block);
}

/// Whether a statement goes on after a block of it, on the line of the `}`.
pub(super) fn goes_on_after(block: SyntaxNode<'_>) -> bool {
    let Some(parent) = block.parent() else {
        return false;
    };
    match parent.kind() {
        SyntaxKind::DoStmt => true,
        SyntaxKind::TryStmt => parent.last_token() != block.last_token(),
        SyntaxKind::IfClause | SyntaxKind::CatchClause => parent
            .parent()
            .is_some_and(|whole| whole.last_token() != block.last_token()),
        _ => false,
    }
}

/// Whether a block is one of several that an `if` or a `try` has.
pub(super) fn is_one_of_several(block: SyntaxNode<'_>) -> bool {
    let clause = block.parent();
    clause.is_some_and(|clause| match clause.kind() {
        SyntaxKind::IfStmt | SyntaxKind::CatchClause | SyntaxKind::FinallyClause => true,
        SyntaxKind::TryStmt => clause.last_token() != block.last_token(),
        SyntaxKind::IfClause => clause.parent().is_some_and(|whole| {
            whole.first_token() != clause.first_token() || whole.last_token() != clause.last_token()
        }),
        _ => false,
    })
}

/// Whether the first part of a `for` header is a declaration of one variable.
fn declares_one(first: SyntaxElement<'_>) -> bool {
    first.kind() != SyntaxKind::ExprList
        && first.node().is_some_and(|declaration| {
            let declarators = declaration
                .children()
                .filter(|part| part.kind() == SyntaxKind::VariableDeclarator);
            declarators.count() == 1
        })
}
