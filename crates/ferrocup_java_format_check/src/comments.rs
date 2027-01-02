//! What is allowed of `//` comments: that one which does not fit on its line is written as several.
//!
//! `docs/design/format-style.md` says when, under "Comments".

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::ops::Bound;

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::{SyntaxKind, SyntaxTree};
use ferrocup_text::{TextRange, text_width};

use crate::entries::Entry;

const BLANKS: [char; 3] = [' ', '\t', '\u{c}'];

/// Makes one comment again of the comments of a result that a comment of the file was cut into, in
/// the entries of the result.
///
/// They are on lines that follow one another with nothing else on them, each after the first starts
/// with `// `, and together they say what the one says, which was cut at spaces. The one did not fit
/// on a line where the first of them starts.
///
/// Where several comments of the file can be the one, it is the one that follows the one last found,
/// as the comments stay in their order unless a rewrite moves them. One that a rewrite moved is looked
/// for by how it starts. A part can be all of another comment, so no count of what the result has
/// tells which were cut.
pub(crate) fn join(
    after_tree: &SyntaxTree,
    before: &[Entry<'_>],
    after: &mut Vec<Entry<'_>>,
    settings: &FormatterSettings,
) {
    let comments: Vec<&str> = before
        .iter()
        .filter(|entry| is_cut_from(entry))
        .map(|entry| &*entry.text)
        .collect();
    // Where each is last.
    let places: BTreeMap<&str, usize> = comments.iter().copied().zip(0..).collect();
    let source = after_tree.text().as_str();
    // How many entries before each one go.
    let mut gone = vec![false; after.len()];
    // The comment of the file that is next in order.
    let mut next = 0;
    let mut index = 0;
    while index < after.len() {
        let Some(first) = after.get(index).filter(|first| is_cut_from(first)) else {
            index += 1;
            continue;
        };
        let second = after.get(index + 1).filter(|second| is_cut_from(second));
        let is_in_order = comments.get(next) == Some(&&*first.text)
            // One that is cut can start with all of one that is before it.
            && second.is_none_or(|second| comments.get(next + 1) == Some(&&*second.text));
        let cut_into = |comment: &str| {
            let column = column(source, first.range)?;
            (column + text_width(comment) > usize::from(settings.line_width))
                .then(|| pieces(source, after, index, comment))
                .flatten()
        };
        // Most comments have none after them, and are not looked for.
        let found = second.filter(|_| !is_in_order).and_then(|_| {
            let in_order = comments
                .get(next)
                .and_then(|comment| Some((cut_into(comment)?, (*comment).to_owned())));
            in_order.or_else(|| {
                // It was cut at a space or a tab.
                [' ', '\t'].into_iter().find_map(|blank| {
                    let piece = format!("{}{blank}", first.text);
                    let from = (Bound::Excluded(piece.as_str()), Bound::Unbounded);
                    places
                        .range::<str, _>(from)
                        .take_while(|(comment, _)| comment.starts_with(&piece))
                        .find_map(|(comment, _)| Some((cut_into(comment)?, (*comment).to_owned())))
                })
            })
        });
        let Some((last, comment)) = found else {
            next = if comments.get(next) == Some(&&*first.text) {
                next + 1
            } else {
                places.get(&*first.text).map_or(next, |place| place + 1)
            };
            index += 1;
            continue;
        };
        next = if comments.get(next) == Some(&comment.as_str()) {
            next + 1
        } else {
            places.get(comment.as_str()).map_or(next, |place| place + 1)
        };
        let end = after.get(last).map(|last| last.range.end());
        if let Some(first) = after.get_mut(index) {
            first.range = end
                .and_then(|end| TextRange::new(first.range.start(), end))
                .unwrap_or(first.range);
            first.text = Cow::Owned(comment);
        }
        gone.get_mut(index + 1..=last)
            .unwrap_or_default()
            .fill(true);
        index = last + 1;
    }
    remove(after, &gone);
}

/// Takes out the entries that are marked as gone.
fn remove(entries: &mut Vec<Entry<'_>>, gone: &[bool]) {
    let mut before = Vec::with_capacity(entries.len() + 1);
    let mut count = 0;
    for is_gone in gone {
        before.push(count);
        count += usize::from(*is_gone);
    }
    before.push(count);
    for (index, entry) in entries.iter_mut().enumerate() {
        let gone_up_to = |index: usize| before.get(index).copied().unwrap_or(count);
        entry.beneath -= gone_up_to(index + 1 + entry.beneath) - gone_up_to(index + 1);
    }
    let mut is_gone = gone.iter();
    entries.retain(|_| is_gone.next() != Some(&true));
}

/// Whether an entry is a comment that can be cut, or a part of one.
fn is_cut_from(entry: &Entry<'_>) -> bool {
    entry.kind == SyntaxKind::LineComment && !entry.is_off && entry.text.starts_with("//")
}

/// The index of the last entry of those from `first` on that `comment` was cut into, if they are
/// that.
fn pieces(source: &str, after: &[Entry<'_>], first: usize, comment: &str) -> Option<usize> {
    let mut previous = after.get(first)?;
    // A part has words: an empty comment before another is none.
    let has_words = |text: &str| !text.trim_start_matches('/').trim_matches(BLANKS).is_empty();
    if !has_words(&previous.text) {
        return None;
    }
    let mut rest = comment.strip_prefix(&*previous.text)?;
    let mut last = first;
    while !rest.is_empty() {
        let next = after
            .get(last + 1)
            .filter(|next| is_cut_from(next) && !next.lacks_space)?;
        let between = source.get(previous.range.end().to_usize()..next.range.start().to_usize())?;
        let breaks = between.replace("\r\n", "\n").matches(['\n', '\r']).count();
        if breaks != 1 || !between.trim().is_empty() {
            return None;
        }
        // The part starts with the space that the line was cut at, and any more that followed it.
        // What is gone is only blanks before those.
        let part = next.text.strip_prefix("//")?;
        let words = part.trim_start_matches(BLANKS);
        let left = rest.trim_start_matches(BLANKS);
        let cut = rest.strip_suffix(left)?;
        let kept = part.strip_suffix(words)?;
        if words.is_empty() || !kept.starts_with([' ', '\t']) || !cut.ends_with(kept) {
            return None;
        }
        rest = left.strip_prefix(words)?;
        previous = next;
        last += 1;
    }
    (last > first).then_some(last)
}

/// The column of a comment with nothing before it on its line, or `None` for any other.
fn column(source: &str, comment: TextRange) -> Option<usize> {
    let before = source.get(..comment.start().to_usize())?;
    let line = before.rsplit(['\n', '\r']).next().unwrap_or(before);
    line.trim().is_empty().then(|| text_width(line))
}
