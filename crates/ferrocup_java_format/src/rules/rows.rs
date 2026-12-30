//! Lists whose items the file has in rows, which stay. `docs/design/format-style.md` says when, under
//! "Lambdas, method references, arrays and patterns".

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken};
use ferrocup_text::text_width;

use super::{add, children, first_token};
use crate::document::IndentKind;
use crate::formatter::Formatter;
use crate::tokens::{Role, is_doc_block, is_line_comment, role};

/// How many tokens before an item are read to find its column. Lists in each other on one line would
/// each read all of it.
const MOST_BEFORE: usize = 256;

/// The rows of a list.
#[derive(Clone, Copy, Debug)]
pub(super) struct Rows {
    /// How many items each row has.
    count: usize,
    /// Whether each row starts with an array, in an array.
    are_of_arrays: bool,
}

/// Whether the values of an array start with an array, and each is on a line of its own. That is how
/// [`add_rows`] splits rows, and then such values stay so when they do not fit on one line.
pub(super) fn is_split(list: SyntaxNode<'_>) -> bool {
    let mut items = list.children().peekable();
    items.next().is_some_and(is_array) && items.peek().is_some() && items.all(starts_line)
}

fn starts_line(item: SyntaxNode<'_>) -> bool {
    matches!(line_start(item.first_token()), LineStart::At(_))
}

fn is_array(item: SyntaxNode<'_>) -> bool {
    ItemKind::of(item) == ItemKind::named(SyntaxKind::ArrayInitializer)
}

/// The rows that a list has in the file, if they stay.
///
/// Each row starts at the column of the first item. A line that starts further right goes on with the row
/// before it, which is how one that does not fit is laid out.
pub(super) fn rows_of<'t>(f: &Formatter<'t>, list: SyntaxNode<'t>) -> Option<Rows> {
    let is_call = list.kind() == SyntaxKind::Arguments;
    let mut items = list.children();
    let first = items.next()?.first_token();
    if matches!(line_start(first), LineStart::Unknown) {
        return None;
    }
    let mut commas = children(list).filter(|part| part.kind() == SyntaxKind::Comma);
    // Rows start a line after an item whose comment passes the longest line, and a filled list does not. So
    // one with such a comment can look like rows, and would change the next time.
    let ends_rows = |comma| follows_escape(comma) || follows_line_comment(comma);
    if commas.any(|comma| ends_rows(first_token(comma))) {
        return None;
    }
    // The column of the first item, which is only needed once a line starts with another.
    let mut start = None;
    let mut count = None;
    let mut current = 1;
    let mut rows = 1;
    for item in items {
        match line_start(item.first_token()) {
            LineStart::Code => {}
            LineStart::Unknown => return None,
            LineStart::At(column) => {
                let start = match start {
                    Some(start) => start,
                    None => *start.insert(column_of(first)?),
                };
                if column < start {
                    return None;
                }
                if column == start {
                    // The row before this item is complete.
                    if *count.get_or_insert(current) != current {
                        return None;
                    }
                    rows += 1;
                    current = 0;
                }
            }
        }
        current += 1;
    }
    let count = count?;
    let full = if current == count { rows } else { rows - 1 };
    let is_counted = if is_call {
        count == 2 && current == count
    } else {
        current <= count
    };
    let is_kept = is_counted
        && full >= 2
        && has_two_values(list.children().take(count))
        && has_same_kinds(f, list, count);
    let are_of_arrays = !is_call && list.children().next().is_some_and(is_array);
    // Without rows, such an empty line is taken out. Rows that were split can have one.
    let has_empty_line = || {
        let mut rest = list.children().skip(1);
        rest.any(|item| has_empty_line_before_comment(item.first_token()))
    };
    (is_kept || (are_of_arrays && count == 1 && has_empty_line())).then_some(Rows {
        count,
        are_of_arrays,
    })
}

/// Adds the items of a list and the commas between them in rows. An item that does not fit in its row
/// goes to the next line, and so does one after an item that takes several lines.
pub(super) fn add_rows<'t>(
    f: &mut Formatter<'t>,
    list: SyntaxNode<'t>,
    items: impl Iterator<Item = SyntaxElement<'t>>,
    rows: Rows,
) {
    if rows.are_of_arrays {
        return add_rows_of_arrays(f, list, items, rows.count);
    }
    // The group of the item before in the row.
    let mut before = None;
    let mut index = 0;
    for part in items {
        if part.kind() == SyntaxKind::Comma {
            add(f, part);
            continue;
        }
        let starts_row = index % rows.count == 0;
        if starts_row {
            if index > 0 {
                f.broken_line();
            }
            f.comments_before(first_token(part));
            before = None;
        }
        index += 1;
        // Without this, a later line of a row would look like the start of a row the next time.
        f.start_indent(IndentKind::Continuation);
        let group = match before {
            None => f.group(|f| add(f, part)).0,
            Some(before) => {
                let add_item = |f: &mut Formatter<'t>| {
                    f.line();
                    f.comments_before(first_token(part));
                    f.group(|f| add(f, part)).0
                };
                f.group_breaking_with(before, add_item).1
            }
        };
        before = Some(group);
        f.end();
    }
}

/// Adds rows that start with arrays. When one of them does not fit on its line, or takes several lines,
/// each item of each row is on a line of its own, at the column of the first. The next time, that is a
/// row for each, or [`is_split`] finds it.
fn add_rows_of_arrays<'t>(
    f: &mut Formatter<'t>,
    list: SyntaxNode<'t>,
    items: impl Iterator<Item = SyntaxElement<'t>>,
    count: usize,
) {
    let mut items = items.peekable();
    let is_comma = |part: &SyntaxElement<'t>| part.kind() == SyntaxKind::Comma;
    // The line always breaks here, which the comments before the first item have to know.
    f.hard_line();
    f.rows(|f, rows| {
        let mut is_first = true;
        while let Some(first) = items.next() {
            if !is_first {
                f.broken_line();
            }
            f.comments_before(first_token(first));
            f.row(rows, |f| {
                if is_first && has_long_comment(f, list) {
                    f.break_groups();
                }
                is_first = false;
                add(f, first);
                for _ in 1..count {
                    if let Some(comma) = items.next_if(is_comma) {
                        add(f, comma);
                    }
                    let Some(item) = items.next() else {
                        break;
                    };
                    f.line();
                    f.comments_before(first_token(item));
                    add(f, item);
                }
            });
            // A comment after it is in no row.
            if let Some(comma) = items.next_if(is_comma) {
                add(f, comma);
            }
        }
    });
}

/// Whether whitespace that is an escape is between a token and the code before it.
fn follows_escape(token: SyntaxToken<'_>) -> bool {
    let before = std::iter::successors(token.previous(), |token| token.previous());
    before.take_while(|token| token.is_skipped()).any(is_escape)
}

/// Whether a line comment is between a token and the code before it.
pub(super) fn follows_line_comment(token: SyntaxToken<'_>) -> bool {
    let before = std::iter::successors(token.previous(), |token| token.previous());
    before
        .take_while(|token| token.is_skipped())
        .any(|token| is_line_comment(Some(token.kind())))
}

/// What is before a token on its line.
enum LineStart {
    /// Something other than whitespace and comments.
    Code,
    /// Whitespace that is an escape, also on a line before. Its width is not known, and the layout can put
    /// it on another side of a line break.
    Unknown,
    /// Nothing else. This is the column after the whitespace that the line starts with.
    At(usize),
}

fn line_start(token: SyntaxToken<'_>) -> LineStart {
    let mut column = 0;
    let mut starts_line = false;
    let mut before = token.previous();
    while let Some(token) = before {
        match token.kind() {
            _ if is_escape(token) => return LineStart::Unknown,
            SyntaxKind::LineTerminator => starts_line = true,
            _ if !token.is_skipped() => break,
            _ if starts_line => {}
            SyntaxKind::Whitespace => column += text_width(token.text()),
            _ => column = 0,
        }
        before = token.previous();
    }
    if starts_line {
        LineStart::At(column)
    } else {
        LineStart::Code
    }
}

/// Whether a comment of several lines is in a list, between two values or beside one. One after a comma
/// or after the `{` is beside none when the layout ends the line after it.
///
/// The one before the `}` counts wherever it is, because the layout can put it beside the last value. One
/// inside a value is found when that is added. A documentation comment does not count: it always has lines
/// of its own, and the layout can change how many.
pub(super) fn has_long_comment<'t>(f: &Formatter<'t>, list: SyntaxNode<'t>) -> bool {
    children(list).map(first_token).skip(1).any(|end| {
        let before = std::iter::successors(end.previous(), |token| token.previous());
        let mut between = Vec::new();
        let mut after = None;
        for token in before {
            if !token.is_skipped() {
                after = Some(token.kind());
                break;
            }
            if token.kind() != SyntaxKind::Whitespace {
                between.push(token);
            }
        }
        between.reverse();
        match after {
            Some(SyntaxKind::Comma | SyntaxKind::LBrace) if end.kind() == SyntaxKind::RBrace => {
                false
            }
            Some(SyntaxKind::Comma) => has_long_comment_beside(f, &between, true),
            // The first line after a `{` starts with the comment.
            Some(SyntaxKind::LBrace) => has_long_comment_beside(f, &between, false),
            _ => between.into_iter().any(|token| is_long_comment(f, token)),
        }
    })
}

/// Whether one of the comments before a value is of several lines, with more on the line that it ends on.
/// `follows_code` says whether they start on a line with code.
///
/// Of comments that start a line, each comes to be on a line of its own.
fn has_long_comment_beside(
    f: &Formatter<'_>,
    between: &[SyntaxToken<'_>],
    follows_code: bool,
) -> bool {
    let is_documentation = |token: SyntaxToken<'_>| is_doc_block(token.kind(), token.text());
    let mut follows_code = follows_code;
    for (index, token) in between.iter().enumerate() {
        let ends_line = match between.get(index + 1) {
            None => false,
            Some(next) => {
                next.kind() == SyntaxKind::LineTerminator
                    || is_documentation(*next)
                    || !follows_code
            }
        };
        if is_long_comment(f, *token) && !ends_line {
            return true;
        }
        follows_code &= token.kind() != SyntaxKind::LineTerminator && !is_documentation(*token);
    }
    false
}

/// Whether a token is a comment of several lines that can have something beside it. A documentation comment
/// cannot.
fn is_long_comment(f: &Formatter<'_>, token: SyntaxToken<'_>) -> bool {
    token.kind().is_comment()
        && f.spans_lines(token.text())
        && !is_doc_block(token.kind(), token.text())
}

/// Whether an empty line is before a comment between a token and the code before it.
fn has_empty_line_before_comment(token: SyntaxToken<'_>) -> bool {
    let before = std::iter::successors(token.previous(), |token| token.previous());
    let mut has_comment = false;
    let mut breaks = 0;
    for token in before.take_while(|token| token.is_skipped()) {
        if token.kind().is_comment() {
            has_comment = true;
            breaks = 0;
        } else if token.kind() == SyntaxKind::LineTerminator {
            breaks += 1;
            if has_comment && breaks == 2 {
                return true;
            }
        }
    }
    false
}

/// The column of a token in the file, or that of the first comment before it on its line. It is none
/// when that is too far into the line to look for.
fn column_of(token: SyntaxToken<'_>) -> Option<usize> {
    let mut column = 0;
    let mut is_beside = true;
    let mut before = token.previous();
    for _ in 0..MOST_BEFORE {
        let Some(token) = before else {
            return Some(column);
        };
        let text = token.text();
        if is_escape(token) {
            return None;
        }
        is_beside &= token.is_skipped();
        if is_beside && token.kind().is_comment() {
            // One of several lines starts on the line that counts.
            column = 0;
        } else if let Some(end) = text.rfind(['\n', '\r']) {
            return Some(column + text_width(text.get(end + 1..).unwrap_or_default()));
        } else {
            column += text_width(text);
        }
        before = token.previous();
    }
    None
}

/// Whether a token is whitespace that is written as a Unicode escape.
fn is_escape(token: SyntaxToken<'_>) -> bool {
    role(token.tree(), token.id().get()) == Role::Escaped
}

/// Whether items have at least two values that are no arrays, the values in an array included.
fn has_two_values<'t>(items: impl Iterator<Item = SyntaxNode<'t>>) -> bool {
    let mut items: Vec<_> = items.collect();
    let mut values = 0;
    while let Some(item) = items.pop() {
        let array = match item.kind() {
            SyntaxKind::ArrayInitializer | SyntaxKind::ElementArray => Some(item),
            SyntaxKind::ArrayCreationExpr => item
                .children()
                .find(|child| child.kind() == SyntaxKind::ArrayInitializer),
            _ => None,
        };
        match array {
            Some(array) => items.extend(array.children()),
            None => values += 1,
        }
        if values == 2 {
            return true;
        }
    }
    false
}

/// Whether the items that start the rows are all of one kind, and each other column has one kind in more
/// than half of the rows. A last row that is short counts as one of them.
///
/// While long strings are split, strings joined by `+` count both as a sum and as a string. A string that
/// is split in a row becomes such a sum, and the next time the rows have to be found again.
fn has_same_kinds<'t>(f: &Formatter<'t>, list: SyntaxNode<'t>, count: usize) -> bool {
    let kinds = |is_string: fn(usize) -> bool| -> Vec<_> {
        let kind = |item| {
            if f.pieces_of(item).is_some_and(is_string) {
                ItemKind::STRING
            } else {
                ItemKind::of(item)
            }
        };
        list.children().map(kind).collect()
    };
    // Strings that were several in the file can have been joined into one.
    let all = [kinds(|pieces| pieces == 1), kinds(|_| true)];
    (0..count).all(|column| {
        let is_same = |kinds: &Vec<_>| is_of_one_kind(kinds, column, count);
        all.iter().any(is_same)
    })
}

/// Whether a column of the rows of `count` items has one kind, as [`has_same_kinds`] says.
fn is_of_one_kind(kinds: &[ItemKind], column: usize, count: usize) -> bool {
    let rows = kinds.len().div_ceil(count);
    let kinds = kinds.iter().skip(column).step_by(count);
    // A kind that more than half have is left over when each other one is taken away with one of it.
    let mut most = None;
    let mut votes = 0;
    for kind in kinds.clone() {
        if votes == 0 {
            most = Some(kind);
        }
        if most == Some(kind) {
            votes += 1;
        } else {
            votes -= 1;
        }
    }
    let same = kinds.filter(|kind| most == Some(kind)).count();
    same * 2 > rows && (column > 0 || same == rows)
}

/// The kind that the reference formatter takes an item for: that of the expression, with its operator or
/// with the kind of literal. A sign or another operator with one operand does not count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ItemKind {
    kind: SyntaxKind,
    /// The first token of the operator, or the literal.
    token: Option<SyntaxKind>,
    /// The number of tokens of the operator.
    len: usize,
}

impl ItemKind {
    /// That of a string literal.
    const STRING: Self = Self {
        kind: SyntaxKind::LiteralExpr,
        token: Some(SyntaxKind::StringLiteral),
        len: 1,
    };

    fn of(item: SyntaxNode<'_>) -> Self {
        match item.kind() {
            SyntaxKind::PrefixExpr => item.children().next().map_or_else(
                || Self::named(SyntaxKind::PrefixExpr),
                |operand| Self::without_operator(operand),
            ),
            SyntaxKind::ChainExpr => {
                let mut steps: Vec<_> = item.children().collect();
                if steps
                    .last()
                    .is_some_and(|last| last.kind() == SyntaxKind::PostfixStep)
                {
                    steps.pop();
                }
                steps.last().map_or_else(
                    || Self::named(SyntaxKind::ChainExpr),
                    |last| Self::without_operator(*last),
                )
            }
            _ => Self::without_operator(item),
        }
    }

    fn without_operator(item: SyntaxNode<'_>) -> Self {
        let kind = match item.kind() {
            SyntaxKind::LiteralExpr => {
                return Self {
                    kind: SyntaxKind::LiteralExpr,
                    token: Some(match item.first_token().kind() {
                        SyntaxKind::False => SyntaxKind::True,
                        SyntaxKind::TextBlock => SyntaxKind::StringLiteral,
                        kind => kind,
                    }),
                    len: 1,
                };
            }
            SyntaxKind::BinaryExpr | SyntaxKind::AssignExpr | SyntaxKind::PrefixExpr => {
                return Self::with_operator(item);
            }
            SyntaxKind::ChainExpr => {
                let last = item.children().last();
                return last.map_or_else(
                    || Self::named(SyntaxKind::ChainExpr),
                    |last| Self::named(last.kind()),
                );
            }
            kind => kind,
        };
        Self::named(kind)
    }

    /// The last operator of an expression is the one that all of it is an operation of.
    fn with_operator(item: SyntaxNode<'_>) -> Self {
        let operator = |token: &SyntaxElement<'_>| matches!(token, SyntaxElement::Token(_));
        let parts: Vec<_> = children(item).collect();
        let last = parts.rsplitn(3, |part| !operator(part)).nth(1);
        let last = last.unwrap_or_default();
        Self {
            kind: item.kind(),
            token: last.first().map(|token| token.kind()),
            len: last.len(),
        }
    }

    fn named(kind: SyntaxKind) -> Self {
        let kind = match kind {
            SyntaxKind::ThisExpr => SyntaxKind::NameExpr,
            SyntaxKind::ClassLiteralExpr | SyntaxKind::ThisStep => SyntaxKind::FieldStep,
            SyntaxKind::CallStep => SyntaxKind::CallExpr,
            SyntaxKind::NewStep => SyntaxKind::NewExpr,
            SyntaxKind::ArrayCreationExpr | SyntaxKind::ElementArray => {
                SyntaxKind::ArrayInitializer
            }
            kind => kind,
        };
        Self {
            kind,
            token: None,
            len: 0,
        }
    }
}
