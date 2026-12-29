//! The comparison of one Markdown comment. Its text is raw to the JDK, so that only places can differ.

use std::collections::BTreeSet;

use ferrocup_java_doc::{DocComment, DocNode, PieceKind};

use crate::answers::Record;
use crate::differences::{Difference, is_in_the_last_escape, lost, show};
use crate::records::offsets;

/// Where the bytes of a comment are that are more than white space and what the form takes off a line.
pub(crate) fn content(comment: &DocComment) -> BTreeSet<usize> {
    let pieces = comment.root().descendants().flat_map(DocNode::pieces);
    let content = pieces.filter(|piece| {
        !matches!(
            piece.kind(),
            PieceKind::Whitespace
                | PieceKind::LineBreak
                | PieceKind::Margin
                | PieceKind::LineMarker
        )
    });
    content
        .flat_map(|piece| {
            let (start, end) = offsets(piece.range());
            start..end
        })
        .collect()
}

/// Compares the records of one comment. Gives the differences that applied, each as often as it did,
/// or says where the two part.
pub(crate) fn compare(
    ours: Vec<Record<'_>>,
    theirs: Vec<Record<'_>>,
    comment: &DocComment,
    version: u8,
    text: &str,
) -> Result<Vec<Difference>, String> {
    let content = &content(comment);
    let mut applied = Vec::new();
    let mut ours = join(ours, content);
    let mut theirs = join(theirs, content);
    if let Some((difference, end)) = lost(&ours, &theirs, version, text) {
        applied.push(difference);
        // What is left has to agree, to the end of the comment.
        ours.retain(|our| our.start < Some(end));
        ours[0].end = Some(end);
        if let Some(last) = ours.iter_mut().rfind(|our| our.depth == 1) {
            last.end = Some(end);
        }
    }
    // The JDK may have such text where Ferrocup has none, or have none.
    if ours.len() != theirs.len() {
        let has_words =
            |record: &Record<'_>| record.kind != "MARKDOWN" || trim(*record, content).is_some();
        ours.retain(has_words);
        theirs.retain(has_words);
        applied.push(Difference::SpaceAroundMarkdown);
    }
    // No place of the JDK's is outside the comment.
    let range = offsets(comment.range());
    let is_inside = |their: &Record<'_>| their.start >= Some(range.0) && their.end <= Some(range.1);
    if !theirs.iter().all(is_inside) {
        return Err("the JDK has a place outside the comment".to_owned());
    }

    for at in 0..ours.len().max(theirs.len()) {
        let (our, their) = (ours.get(at).copied(), theirs.get(at).copied());
        if our == their {
            continue;
        }
        if let (Some(our), Some(their)) = (our, their)
            && (our.kind, our.depth, our.start) == (their.kind, their.depth, their.start)
            && let (Some(end), Some(other)) = (our.end, their.end)
            && is_in_the_last_escape(text, version, end, other)
        {
            applied.push(Difference::InsideAUnicodeEscape);
        } else if let (Some(our), Some(their)) = (our, their)
            && matches!(our.kind, "MARKDOWN" | "DOC_COMMENT")
            && trim(our, content).is_some()
            && trim(our, content) == trim(their, content)
            && (their.start == our.start
                || (their.start < our.start && starts_a_line(comment, our.start)))
            && (their.end == our.end || ends_at_a_tag(our, their, text))
        {
            applied.push(Difference::SpaceAroundMarkdown);
        } else {
            return Err(format!(
                "Ferrocup has {}, and the JDK {}",
                show(our, text),
                show(their, text)
            ));
        }
    }
    Ok(applied)
}

/// Whether the content of a line starts at a place, right after what the form takes off the line.
fn starts_a_line(comment: &DocComment, at: Option<usize>) -> bool {
    let mut pieces = comment.root().descendants().flat_map(DocNode::pieces);
    pieces.any(|piece| {
        matches!(piece.kind(), PieceKind::Margin | PieceKind::LineMarker)
            && Some(offsets(piece.range()).1) == at
    })
}

/// Whether the JDK's text leaves out the white space in front of an inline tag, or has that in front of a
/// block tag.
fn ends_at_a_tag(our: Record<'_>, their: Record<'_>, text: &str) -> bool {
    let starts = |end: Option<usize>, tag| {
        let after = end.and_then(|end| text.get(end..));
        after.is_some_and(|after| after.starts_with(tag))
    };
    our.kind == "MARKDOWN"
        && ((their.end < our.end && starts(our.end, "{@"))
            || (their.end > our.end && starts(their.end, "@")))
}

/// A record without the white space around it, or none when there is nothing else in it.
pub(crate) fn trim<'a>(record: Record<'a>, content: &BTreeSet<usize>) -> Option<Record<'a>> {
    let mut inside = content.range(record.start?..record.end?.max(record.start?));
    let start = *inside.next()?;
    let end = inside.next_back().unwrap_or(&start) + 1;
    Some(Record {
        start: Some(start),
        end: Some(end),
        ..record
    })
}

/// Joins the texts that follow one another with nothing between them. The JDK cuts text at the end of
/// the first sentence.
fn join<'a>(records: Vec<Record<'a>>, content: &BTreeSet<usize>) -> Vec<Record<'a>> {
    let mut joined: Vec<Record<'a>> = Vec::new();
    for record in records {
        if let Some(last) = joined.last_mut()
            && (last.kind, record.kind) == ("MARKDOWN", "MARKDOWN")
            && last.depth == record.depth
            && let (Some(end), Some(start)) = (last.end, record.start)
            && end <= start
            && content.range(end..start).next().is_none()
        {
            last.end = record.end;
        } else {
            joined.push(record);
        }
    }
    joined
}
