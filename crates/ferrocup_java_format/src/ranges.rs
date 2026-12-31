//! What of a file is formatted when a range of it is.
//!
//! `docs/design/formatter.md` says what a unit is, under "A range is formatted by formatting the file
//! and keeping some edits".

use ferrocup_java_lexer::lex;
use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};

use crate::edits::{LINE_ENDS, Piece, Printed};
use crate::tokens::{Role, is_comment, role};

/// Whether each piece that was printed is in a unit that one of the ranges touches, in the order of the
/// pieces. A range that holds no more than whitespace touches none.
pub(crate) fn touched(tree: &SyntaxTree, printed: &Printed, ranges: &[TextRange]) -> Vec<bool> {
    let pieces = printed.pieces();
    let mut ranges: Vec<_> = ranges.iter().filter(|range| !range.is_empty()).collect();
    ranges.sort_unstable_by_key(|range| range.start());
    let mut is_touched = vec![false; pieces.len()];
    let mut piece = 0;
    let mut next = Offset::default();
    for range in ranges {
        let first = tree.token_at(range.start().max(next));
        let mut tokens = std::iter::successors(first, |token| token.next());
        while let Some(token) = tokens.next()
            && token.range().start() < range.end()
        {
            next = token.range().end();
            if role(tree, token.id().get()) == Role::Layout {
                continue;
            }
            while pieces
                .get(piece)
                .is_some_and(|piece| piece.input.end() <= token.range().start())
            {
                piece += 1;
            }
            if let Some(is_touched) = is_touched.get_mut(piece) {
                *is_touched = true;
            }
        }
    }
    let starts = unit_starts(tree, printed);
    let ends = starts.iter().skip(1).copied().chain([pieces.len()]);
    for (start, end) in starts.iter().copied().zip(ends) {
        if let Some(unit) = is_touched.get_mut(start..end) {
            let any = unit.contains(&true);
            unit.fill(any);
        }
    }
    is_touched
}

/// The numbers of the pieces that a unit starts with, in order.
fn unit_starts(tree: &SyntaxTree, printed: &Printed) -> Vec<usize> {
    let pieces = printed.pieces();
    let mut starts = vec![0];
    let mut together = Vec::new();
    for item in items(tree, pieces) {
        starts.extend(start(tree, printed, &item));
        if item.start < item.last {
            together.extend(piece_at(pieces, item.start).zip(piece_at(pieces, item.last)));
        }
    }
    starts.sort_unstable();
    starts.dedup();
    // Nothing starts after the first and up to the last of what goes together.
    together.sort_unstable();
    let mut together = together.into_iter().peekable();
    starts.retain(|&start| {
        while together.next_if(|&(_, last)| last < start).is_some() {}
        together.peek().is_none_or(|&(first, _)| start <= first)
    });
    starts
}

/// The number of the piece that the unit of an item starts with: the item, or the first comment that
/// leads it, if that starts a line in the file and in the output. `None` when it goes with what is before
/// it.
///
/// What is left out ends no run of comments, because it is not there the next time.
fn start(tree: &SyntaxTree, printed: &Printed, item: &Item) -> Option<usize> {
    let pieces = printed.pieces();
    let is_removed = |place: usize| pieces.get(place).is_some_and(|it| it.output.is_empty());
    let mut place = piece_at(pieces, item.start)?;
    // What is left out has no line of its own in the output.
    let is_removed_import = item.is_import && is_removed(place);
    let mut start = (is_removed_import && has_break_before(tree, pieces, place)).then_some(place);
    loop {
        #[cfg(test)]
        crate::work::add(1);
        if !is_removed(place) && printed.starts_line(place) {
            // A comment that gets a line of its own leads what follows the next time. Where the output
            // has no break to start a unit at, such as on its first line, both go with what is before.
            let can_start = printed.breaks_before(place) && has_break_before(tree, pieces, place);
            start = can_start.then_some(place);
        }
        if place == 0 {
            break;
        }
        place -= 1;
        let leaves_comments = |it| leaves_comments(tree, printed, it);
        if !is_removed(place) && !pieces.get(place).is_some_and(leaves_comments) {
            break;
        }
    }
    start
}

/// Whether a piece starts a line of the file. One that does not is laid out with what is before it: where
/// a line breaks says how comments and rows are laid out, so a new break there would change that.
/// Whitespace that is a Unicode escape is laid out with what is around it too.
fn has_break_before(tree: &SyntaxTree, pieces: &[Piece], place: usize) -> bool {
    let before = place.checked_sub(1).and_then(|place| pieces.get(place));
    let Some((before, piece)) = before.zip(pieces.get(place)) else {
        return false;
    };
    let is_escape = |piece: &Piece| {
        tree.token_at(piece.input.start())
            .is_some_and(|token| role(tree, token.id().get()) == Role::Escaped)
    };
    let gap = before.input.to_usize().end..piece.input.to_usize().start;
    let gap = tree.text().as_str().get(gap);
    gap.is_some_and(|gap| gap.contains(LINE_ENDS)) && !is_escape(before) && !is_escape(piece)
}

/// What starts a unit if it starts a line.
struct Item {
    start: Offset,
    /// Where the last starts of what goes together with it, such as the next semicolons.
    last: Offset,
    is_import: bool,
    is_semicolon: bool,
}

/// Each statement, member, import and other part of a file that has lines of its own, and each brace
/// that ends some. What is inside an expression is a part of its statement.
fn items(tree: &SyntaxTree, pieces: &[Piece]) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    let mut expression_end = Offset::default();
    for node in tree.nodes() {
        if node.range().start() < expression_end {
            continue;
        }
        if is_in_expression(node) {
            expression_end = node.range().end();
        } else if holds_items(node.kind()) {
            let mut is_after_semicolon = false;
            let children = node.children_with_tokens();
            for child in children.filter(|child| !is_between(child.kind())) {
                let is_item = match child {
                    SyntaxElement::Node(_) => true,
                    SyntaxElement::Token(token) => {
                        let kinds = [SyntaxKind::RBrace, SyntaxKind::Semi, SyntaxKind::Eof];
                        kinds.contains(&token.kind())
                    }
                };
                // Which semicolons next to each other go is one change.
                let is_semicolon = matches!(child.kind(), SyntaxKind::Semi | SyntaxKind::EmptyStmt);
                let start = child.range().start();
                if is_semicolon && is_after_semicolon {
                    if let Some(first) = items.last_mut() {
                        first.last = start;
                    }
                } else if is_item {
                    items.push(Item {
                        start,
                        last: start,
                        is_import: child.kind() == SyntaxKind::ImportDecl,
                        is_semicolon,
                    });
                }
                is_after_semicolon = is_semicolon;
            }
        }
    }
    let is_changed = |item: &Item| {
        let piece = piece_at(pieces, item.start).and_then(|place| pieces.get(place));
        let import = tree.token_at(item.start);
        item.is_import && piece.map(|it| it.input) != import.map(SyntaxToken::range)
    };
    // The order of the imports and which there are is one change.
    if items.iter().any(is_changed) {
        let first = items.iter().position(|item| item.is_import);
        let last = items.iter().rposition(|item| item.is_import);
        if let (Some(first), Some(last)) = (first, last) {
            let last = items.drain(first + 1..=last).next_back();
            if let Some((first, last)) = items.get_mut(first).zip(last) {
                first.last = last.last;
            }
        }
    }
    // Semicolons beside the imports hold comments and empty lines of theirs, which say what is sorted.
    items.dedup_by(|item, before| {
        let is_beside =
            item.is_import && before.is_semicolon || item.is_semicolon && before.is_import;
        if is_beside {
            before.last = item.last;
            before.is_import = true;
        }
        is_beside
    });
    items
}

/// Whether a kind is of what can be between any two tokens.
fn is_between(kind: SyntaxKind) -> bool {
    matches!(kind, SyntaxKind::Whitespace | SyntaxKind::LineTerminator) || is_comment(kind)
}

const fn holds_items(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::CompilationUnit
            | SyntaxKind::ModuleBody
            | SyntaxKind::ClassBody
            | SyntaxKind::EnumBody
            | SyntaxKind::Block
            | SyntaxKind::SwitchBlock
            | SyntaxKind::SwitchGroup
    )
}

/// Whether a node is what an expression can hold lines of code in.
fn is_in_expression(node: SyntaxNode<'_>) -> bool {
    let is_creation =
        |parent: SyntaxNode<'_>| matches!(parent.kind(), SyntaxKind::NewExpr | SyntaxKind::NewStep);
    matches!(node.kind(), SyntaxKind::LambdaExpr | SyntaxKind::SwitchExpr)
        || node.kind() == SyntaxKind::ClassBody && node.parent().is_some_and(is_creation)
}

/// The number of the piece that holds what starts at an offset. That of the end of the file is one more
/// than the last.
fn piece_at(pieces: &[Piece], offset: Offset) -> Option<usize> {
    let after = pieces.partition_point(|piece| piece.input.start() <= offset);
    let place = after.checked_sub(1)?;
    let is_inside = pieces.get(place)?.input.end() > offset;
    Some(if is_inside { place } else { after })
}

/// Whether nothing but comments is written for a piece: it holds no code, or is an import that is removed.
fn leaves_comments(tree: &SyntaxTree, printed: &Printed, piece: &Piece) -> bool {
    let first = tree.token_at(piece.input.start());
    let is_import = first.is_some_and(|token| token.kind() == SyntaxKind::ImportKw);
    if is_import {
        // It is all of the imports when they are sorted, and can start with a comment then too.
        let output = printed.text().get(piece.output.clone());
        let output = output.and_then(|text| SourceText::from_string(text.to_owned()).ok());
        return output.is_some_and(|text| {
            let tokens = lex(&text, JavaVersion::NEWEST).tokens;
            #[cfg(test)]
            crate::work::add(tokens.len());
            let kinds = tokens.iter().map(|token| token.kind);
            let mut kinds = kinds.map(SyntaxKind::from_token_kind);
            kinds.all(|kind| is_between(kind) || kind == SyntaxKind::Eof)
        });
    }
    let mut tokens = std::iter::successors(first, |token| token.next())
        .take_while(|token| token.range().start() < piece.input.end());
    tokens.all(|token| is_between(token.kind()))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ferrocup_config::FormatterSettings;
    use ferrocup_java_parser::parse;

    use super::*;
    use crate::print_tree;

    #[test]
    fn the_work_grows_with_the_file_and_no_faster() {
        const IN_CLASS: [&str; 2] = ["class A {{ switch (a) { case 0:\n", "}}}"];
        for part in [
            ";",
            "/*a*/;",
            "/*a*/\n;\n",
            "a();\n",
            "//a\n",
            "{}",
            "case 1:",
            "import a.B;\n",
            "//a\nimport a.B;\n",
            "/*a*/;import a.B;",
        ] {
            let is_import = part.contains("import");
            let [before, after] = if is_import {
                ["", "class A {}"]
            } else {
                IN_CLASS
            };
            let steps = |size: usize| {
                let text = [before, &part.repeat(size), after].concat();
                let text = Arc::new(SourceText::from_string(text).unwrap());
                // The last version in which a semicolon can be between imports.
                let tree = parse(&text, JavaVersion::JAVA_20).unwrap().tree;
                let printed = print_tree(&tree, &FormatterSettings::default()).unwrap();
                crate::work::of(|| drop(touched(&tree, &printed, &[tree.root().range()])))
            };
            assert!(steps(1000) <= 11 * steps(100), "{part}");
        }
    }
}
