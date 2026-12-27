//! A module declaration and its directives. `docs/design/format-style.md` has the layout, under
//! "Modules".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode};

use super::names;
use super::type_declarations::end_body;
use super::{add, children, first_token};
use crate::directives::{DirectiveSection, PlacedDirective};
use crate::document::IndentKind;
use crate::formatter::{EmptyLine, Formatter};
use crate::rewrites::{RewriteKind, is_modifier};

/// Lays out a module declaration: each annotation on a line of its own, then the header and the body.
pub(super) fn module<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let mut parts = children(node).peekable();
    let is_modifiers = |part: &SyntaxElement<'t>| part.kind() == SyntaxKind::Modifiers;
    if let Some(SyntaxElement::Node(modifiers)) = parts.next_if(is_modifiers) {
        let mut annotations = children(modifiers).peekable();
        while let Some(annotation) = annotations.next() {
            add(f, annotation);
            if let Some(next) = annotations.peek().or_else(|| parts.peek()) {
                f.line_break_before(first_token(*next), EmptyLine::Never);
            }
        }
    }
    words(f, parts, continued);
}

/// Lays out the body of a module.
///
/// A line is empty between two directives of different kinds, and next to a comment that has an empty
/// line beside it in the file.
pub(super) fn body<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    let close = node.last_token();
    let mut children = children(node);
    if let Some(open) = children.next() {
        add(f, open);
    }
    f.start_indent(IndentKind::Block);
    if let Some(section) = f.directive_section(node) {
        reordered(f, node, &section);
        return end_body(f, close, false, [EmptyLine::Never; 3]);
    }
    let mut previous = None;
    for directive in children.filter(|child| first_token(*child) != close) {
        let kind = directive.kind();
        let first = first_token(directive);
        if previous.is_none() {
            f.comments_on_line(first);
        }
        // A comment has the empty line that the file has beside it.
        let as_in_file = if f.has_comments_before(first) {
            EmptyLine::AsInFile
        } else {
            EmptyLine::Never
        };
        match previous {
            Some(previous) if previous != kind => f.line_break_before(first, EmptyLine::Always),
            _ => f.line_break_before(first, as_in_file),
        }
        add(f, directive);
        previous = Some(kind);
    }
    end_body(f, close, previous.is_none(), [EmptyLine::Never; 3]);
}

/// Lays out the directives of a module in another order than the file has them in.
fn reordered<'t>(f: &mut Formatter<'t>, body: SyntaxNode<'t>, section: &DirectiveSection<'t>) {
    let Some(first) = body.first_child().map(SyntaxNode::first_token) else {
        return;
    };
    // The comments that go with no directive stay in front.
    let has_comment = section
        .directives
        .first()
        .is_some_and(PlacedDirective::has_comment_before);
    f.comments_on_line(first);
    let has_head = f.has_comments_up_to(section.tokens.start);
    let empty = if has_head {
        EmptyLine::AsInFile
    } else {
        EmptyLine::Never
    };
    f.line_break_before(first, empty);
    f.comments_up_to(section.tokens.start, has_comment);
    f.reordered(RewriteKind::Directives, section.tokens.clone(), |f| {
        let mut previous = None;
        for directive in &section.directives {
            let kind = directive.node.kind();
            let start = directive.tokens.start;
            match previous {
                None => {}
                Some(previous) if previous != kind => f.blank_line(),
                Some(_) if directive.has_comment_before() && f.is_after_empty_line(start) => {
                    f.blank_line();
                }
                Some(_) => f.hard_line(),
            }
            f.part(directive.tokens.clone(), true, |f| f.node(directive.node));
            previous = Some(kind);
        }
    });
}

/// Lays out a directive. Its later lines are at a continuation.
pub(super) fn directive<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    f.comments_before(node.first_token());
    f.start_indent(IndentKind::Continuation);
    let mut parts = children(node).peekable();
    if let Some(keyword) = parts.next() {
        add(f, keyword);
        f.space();
    }
    let modifiers: Vec<_> = std::iter::from_fn(|| {
        let token = parts.peek()?.token()?;
        parts.next_if(|_| is_modifier(token.kind()))?.token()
    })
    .collect();
    if !modifiers.is_empty() {
        f.keywords(&modifiers);
        f.space();
    }
    words(f, parts, part);
    f.end();
}

/// Lays out the names after a `to` or a `with`, each on a line of its own.
pub(super) fn clause<'t>(f: &mut Formatter<'t>, node: SyntaxNode<'t>) {
    for child in children(node) {
        if child.kind() == SyntaxKind::Name {
            f.line_break_before(first_token(child), EmptyLine::Never);
        }
        continued(f, child);
    }
}

/// Adds keywords, names and a body with a space between each two, and a `;` with none.
fn words<'t>(
    f: &mut Formatter<'t>,
    parts: impl Iterator<Item = SyntaxElement<'t>>,
    part: impl Fn(&mut Formatter<'t>, SyntaxElement<'t>),
) {
    for (index, child) in parts.enumerate() {
        if index > 0 && child.kind() != SyntaxKind::Semi {
            f.space();
        }
        part(f, child);
    }
}

/// Adds a keyword, a sign, a name or what else a module has.
fn part<'t>(f: &mut Formatter<'t>, child: SyntaxElement<'t>) {
    match child {
        SyntaxElement::Node(name) if name.kind() == SyntaxKind::Name => names::breaking(f, name),
        _ => add(f, child),
    }
}

/// Adds the same, with the later lines of a name at a continuation.
fn continued<'t>(f: &mut Formatter<'t>, child: SyntaxElement<'t>) {
    if child.kind() == SyntaxKind::Name {
        f.comments_before(first_token(child));
        f.indent(IndentKind::Continuation, |f| part(f, child));
    } else {
        add(f, child);
    }
}
