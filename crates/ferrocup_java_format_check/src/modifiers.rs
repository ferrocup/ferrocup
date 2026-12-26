//! What is allowed of keyword modifiers: that those next to each other are in the style's order.
//!
//! `docs/design/format-style.md` says when, under "Reordering modifiers".

use std::ops::Range;

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::SyntaxKind;

use crate::entries::Entry;

/// Puts each run of keyword modifiers of `before`, the entries of a file, in the style's order, where
/// `after`, those of the result, has it so.
///
/// A run has only comments, and whitespace that is an escape, between its keywords. Those keep their
/// places. A list that formatting is turned off in stays as it is.
pub(crate) fn allow(before: &mut [Entry<'_>], after: &[Entry<'_>], settings: &FormatterSettings) {
    if !settings.reorder_modifiers {
        return;
    }
    for index in 0..before.len() {
        let Some(node) = before.get(index) else {
            continue;
        };
        let is_list = node.kind == SyntaxKind::Modifiers && !node.is_off;
        if !is_list && node.kind != SyntaxKind::RequiresDirective {
            continue;
        }
        let inside = index + 1..index + 1 + node.beneath;
        for run in runs(before, inside) {
            allow_run(before, after, &run);
        }
    }
}

/// The runs right in a node whose entries are `inside`, each as the places of its keywords. The three
/// tokens of a `non-sealed` have one place.
fn runs(entries: &[Entry<'_>], inside: Range<usize>) -> Vec<Vec<Range<usize>>> {
    let mut runs: Vec<Vec<Range<usize>>> = vec![Vec::new()];
    let mut index = inside.start;
    while let Some(entry) = entries.get(index).filter(|_| index < inside.end) {
        let is_space = matches!(
            entry.kind,
            SyntaxKind::Whitespace | SyntaxKind::LineTerminator
        );
        let len = if entry.kind == SyntaxKind::NonSealedKw {
            3
        } else {
            1 + entry.beneath
        };
        if place(entry.kind).is_some() {
            if let Some(run) = runs.last_mut() {
                run.push(index..index + len);
            }
        } else if !entry.kind.is_comment() && !is_space {
            runs.push(Vec::new());
        }
        index += len;
    }
    runs
}

/// The place of a keyword in the order of section 4.8.7 of the guide.
fn place(keyword: SyntaxKind) -> Option<usize> {
    use SyntaxKind as Kind;
    let order = [
        &[Kind::PublicKw, Kind::ProtectedKw, Kind::PrivateKw][..],
        &[Kind::AbstractKw, Kind::DefaultKw],
        // Of a `requires`, which has only this one and `static`.
        &[Kind::TransitiveKw],
        &[Kind::StaticKw, Kind::FinalKw],
        &[Kind::SealedKw, Kind::NonSealedKw],
        &[Kind::TransientKw, Kind::VolatileKw, Kind::SynchronizedKw],
        &[Kind::NativeKw, Kind::StrictfpKw],
    ];
    order
        .into_iter()
        .flatten()
        .position(|&kind| kind == keyword)
}

/// Puts one run in order, where the result has it so.
fn allow_run(before: &mut [Entry<'_>], after: &[Entry<'_>], run: &[Range<usize>]) {
    let [Some(first), Some(last)] = [run.first(), run.last()] else {
        return;
    };
    let whole = first.start..last.end;
    let Some(written) = before.get(whole.clone()) else {
        return;
    };
    if written.iter().any(|entry| entry.is_off) {
        return;
    }
    let mut keywords: Vec<&Range<usize>> = run.iter().collect();
    keywords.sort_by_key(|keyword| before.get(keyword.start).map(|entry| place(entry.kind)));
    let mut ordered = Vec::with_capacity(written.len());
    let mut end = first.start;
    for (at, keyword) in run.iter().zip(keywords) {
        for part in [end..at.start, keyword.clone()] {
            ordered.extend(before.get(part).unwrap_or_default().iter().cloned());
        }
        end = at.end;
    }
    let is_result = after.get(whole.clone()).is_some_and(|after| {
        let mut both = ordered.iter().zip(after);
        ordered.len() == after.len() && both.all(|(before, after)| before.is_like(after))
    });
    if is_result && let Some(written) = before.get_mut(whole) {
        written.clone_from_slice(&ordered);
    }
}
