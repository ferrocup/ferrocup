//! The Markdown inside the hand-written comments whose files are named `commonmark-*`.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::iter;

use expect_test::expect_file;
use ferrocup_java_doc::{DocComment, DocNode, DocPiece, NodeKind, PieceKind, parse_markdown};
use ferrocup_java_version::JavaVersion;

use crate::answers::{Comment, Record};
use crate::differences::{Difference, show};
use crate::records::{offsets, translated};
use crate::{comments, inputs, is_markdown, markdown};

/// Compares the Markdown of a comment, and its links to program elements, with what the JDK gives.
pub(crate) fn compare(
    comment: &DocComment,
    theirs: &Comment<'_>,
    text: &str,
) -> Result<Vec<Difference>, String> {
    let content = &markdown::content(comment);
    let mut ours = Vec::new();
    for node in comment.nodes() {
        if node.kind() == NodeKind::Description {
            add_nodes(node, 0, &mut ours);
        }
    }
    let ours = in_order(ours, content);
    let mut applied = Vec::new();
    let tags = comment.nodes();
    let tags = tags.filter(|it| matches!(it.kind(), NodeKind::InlineTag | NodeKind::Erroneous));
    let tags: Vec<_> = tags.map(|it| offsets(it.range())).collect();
    let mut nodes = their_nodes(&theirs.markdown, text, &tags, &mut applied);
    let range = offsets(comment.range());
    let is_inside = |place: Option<usize>| place.is_none_or(|at| (range.0..=range.1).contains(&at));
    if !nodes
        .iter()
        .all(|it| is_inside(it.start) && is_inside(it.end))
    {
        return Err("the JDK's parser has a place outside the comment".to_owned());
    }
    // The JDK's parser reads Markdown in what refers to a program element.
    let references = comment.nodes();
    let references = references.filter(|it| it.kind() == NodeKind::Reference);
    let references: Vec<_> = references.map(|it| offsets(it.range())).collect();
    nodes.retain(|node| {
        !references.iter().any(|(start, end)| {
            Some(*start) <= node.start && node.end <= Some(*end) && node.start.is_some()
        })
    });
    let nodes = in_order(nodes, content);
    for at in 0..ours.len().max(nodes.len()) {
        let (our, their) = (ours.get(at).copied(), nodes.get(at).copied());
        if our == their {
            continue;
        }
        if ends_before_a_lazy_line(&ours[at..], their, text) {
            applied.push(Difference::ContainerOfALazyLine);
        } else {
            return Err(format!(
                "Ferrocup has the Markdown {}, and the JDK {}",
                show(our, text),
                show(their, text)
            ));
        }
    }
    let links = links(comment);
    let their_links = theirs.links.iter();
    let their_links: Vec<_> = their_links.map(|it| without_space(it)).collect();
    if links != their_links {
        return Err(format!(
            "Ferrocup has the links {links:?}, and the JDK {their_links:?}"
        ));
    }
    Ok(applied)
}

/// Whether the JDK ends the first of these nodes before a line that goes on with a paragraph in it, though
/// the line has not the marks of the container (CommonMark 5.1). It does when the last line of the
/// paragraph is as long as what is before the container on its first line.
fn ends_before_a_lazy_line(ours: &[Record<'_>], their: Option<Record<'_>>, text: &str) -> bool {
    let Some((our, their)) = ours.first().zip(their) else {
        return false;
    };
    let (Some(start), Some(end), Some(other)) = (our.start, our.end, their.end) else {
        return false;
    };
    let inside = ours[1..].iter().take_while(|it| it.depth > our.depth);
    let paragraph = inside.filter(|it| it.kind == "Paragraph").last();
    // The lines, from what is after their `///`.
    let content = |before: &str| {
        before
            .rfind("///")
            .map_or(0, |mark| before[mark + 3..].chars().count())
    };
    let Some(between) = text.get(other..end) else {
        return false;
    };
    let rest_of_line = text[end..].split(['\r', '\n']).next().unwrap_or_default();
    let last_line = content(&text[..end]) + rest_of_line.chars().count();
    matches!(our.kind, "List" | "ListItem" | "BlockQuote")
        && (our.depth, our.kind, our.start) == (their.depth, their.kind, their.start)
        && paragraph.is_some_and(|it| it.end == our.end && it.start < their.end)
        && between
            .trim_start_matches([' ', '\t'])
            .starts_with(['\r', '\n'])
        && between.matches("///").count() == 1
        && last_line == content(&text[..start])
}

/// Where a place in a cell of a table is, which the JDK's parser gives a character too early for each `\|`
/// before it. `cell` is where the cell starts.
fn after_pipes(cell: usize, place: usize, text: &str, tags: &[(usize, usize)]) -> usize {
    // The characters of the JDK are those of UTF-16, and a tag is one.
    let mut characters = Vec::new();
    let mut at = cell;
    while let Some(character) = text.get(at..).and_then(|rest| rest.chars().next())
        && !matches!(character, '\r' | '\n')
    {
        let tag = tags.iter().find(|(start, _)| *start == at);
        let end = tag.map_or(at + character.len_utf8(), |(_, end)| *end);
        let count = if tag.is_some() {
            1
        } else {
            character.len_utf16()
        };
        characters.extend(iter::repeat_n((at, character), count));
        at = end;
    }
    characters.push((at, '\n'));
    let Some(mut index) = characters.iter().position(|(start, _)| *start >= place) else {
        return place;
    };
    let mut passed = 0;
    while passed < index {
        let pair = [passed, passed + 1].map(|at| characters.get(at).map(|(_, value)| *value));
        if pair == [Some('\\'), Some('|')] {
            index += 1;
            passed += 1;
        }
        passed += 1;
    }
    characters.get(index).map_or(place, |(start, _)| *start)
}

/// Adds the Markdown in a node. A description in a tag is a document of its own.
fn add_nodes(node: DocNode<'_>, depth: usize, records: &mut Vec<Record<'static>>) {
    for child in node.children() {
        // The JDK's parser knows nothing of program elements, and has the text of such a link.
        let mut children = child.children();
        if children.any(|it| it.kind() == NodeKind::Reference)
            && child.kind() != NodeKind::InlineTag
        {
            add_nodes(child, depth, records);
            continue;
        }
        let kind = match child.kind() {
            NodeKind::Paragraph => "Paragraph",
            NodeKind::Heading => "Heading",
            NodeKind::BlockQuote => "BlockQuote",
            NodeKind::List => "List",
            NodeKind::ListItem => "ListItem",
            NodeKind::CodeBlock => "CodeBlock",
            NodeKind::HtmlBlock => "HtmlBlock",
            NodeKind::ThematicBreak => "ThematicBreak",
            NodeKind::Table => "Table",
            NodeKind::TableRow => "TableRow",
            NodeKind::TableCell => "TableCell",
            NodeKind::LinkDefinition => "LinkDefinition",
            NodeKind::CodeSpan => "CodeSpan",
            NodeKind::Emphasis => "Emphasis",
            NodeKind::Strong => "Strong",
            NodeKind::Link | NodeKind::Autolink => "Link",
            NodeKind::Image => "Image",
            NodeKind::HtmlInline => "HtmlInline",
            NodeKind::HardBreak => "HardBreak",
            // The JDK's parser has a tag as a character, and gives the rest as text.
            _ => continue,
        };
        let (start, end) = offsets(child.range());
        records.push(Record {
            depth,
            start: Some(start),
            end: Some(end),
            kind,
        });
        add_nodes(child, depth + 1, records);
    }
}

/// The nodes of the JDK's parser in Ferrocup's terms.
fn their_nodes<'a>(
    nodes: &[Record<'a>],
    text: &str,
    tags: &[(usize, usize)],
    applied: &mut Vec<Difference>,
) -> Vec<Record<'a>> {
    let mut records = Vec::new();
    // The depths of the head and the body of a table around a node. Ferrocup has its rows in the table.
    let mut parts: Vec<usize> = Vec::new();
    let mut cell = None;
    for node in nodes {
        while parts.last().is_some_and(|part| *part >= node.depth) {
            parts.pop();
        }
        let kind = match node.kind {
            "Paragraph" => "Paragraph",
            "Heading" => "Heading",
            "BlockQuote" => "BlockQuote",
            "BulletList" | "OrderedList" => "List",
            "ListItem" => "ListItem",
            "FencedCodeBlock" | "IndentedCodeBlock" => "CodeBlock",
            "HtmlBlock" => "HtmlBlock",
            "ThematicBreak" => "ThematicBreak",
            "TableBlock" => "Table",
            "TableRow" => "TableRow",
            "TableCell" => "TableCell",
            "LinkReferenceDefinition" => "LinkDefinition",
            "Code" => "CodeSpan",
            "Emphasis" => "Emphasis",
            "StrongEmphasis" => "Strong",
            "Link" => "Link",
            "Image" => "Image",
            "HtmlInline" => "HtmlInline",
            "HardLineBreak" => "HardBreak",
            "TableHead" | "TableBody" => {
                parts.push(node.depth);
                continue;
            }
            "Text" | "SoftLineBreak" => continue,
            kind => kind,
        };
        let mut record = Record {
            depth: node.depth - parts.len(),
            start: node.start,
            end: node.end,
            kind,
        };
        if matches!(kind, "TableCell") || cell.is_some_and(|(depth, _)| depth >= node.depth) {
            cell = None;
        }
        if let Some((_, start)) = cell {
            let found =
                |place: Option<usize>| place.map(|place| after_pipes(start, place, text, tags));
            record.start = found(node.start);
            record.end = found(node.end);
            if (record.start, record.end) != (node.start, node.end) {
                applied.push(Difference::PlaceAfterAPipe);
            }
        } else if kind == "TableCell" {
            cell = node.start.map(|start| (node.depth, start));
        }
        records.push(record);
    }
    records
}

/// The blocks of all descriptions in the order of the file, each node without the white space around it.
fn in_order<'a>(records: Vec<Record<'a>>, content: &BTreeSet<usize>) -> Vec<Record<'a>> {
    let mut blocks: Vec<Vec<Record<'a>>> = Vec::new();
    for record in records {
        // The JDK gives no place for the end of a line, and none for a cell with nothing in it.
        let trimmed = match record.kind {
            "HardBreak" => None,
            _ => markdown::trim(record, content),
        };
        if record.kind == "TableCell" && trimmed.is_none() {
            continue;
        }
        let record = trimmed.unwrap_or(Record {
            start: None,
            end: None,
            ..record
        });
        if record.depth == 0 || blocks.is_empty() {
            blocks.push(Vec::new());
        }
        let block = blocks.last_mut().expect("a node is in a block");
        block.push(record);
    }
    blocks.sort_by_key(|block| block[0].start);
    blocks.concat()
}

/// What each link to a program element refers to.
fn links(comment: &DocComment) -> Vec<String> {
    let links = comment.nodes().filter(|it| it.kind() == NodeKind::Link);
    let references = links.filter_map(|link| {
        let mut children = link.children();
        children.find(|it| it.kind() == NodeKind::Reference)
    });
    references
        .map(|reference| {
            let mut written = String::new();
            let mut is_line_start = false;
            for piece in reference.descendants().flat_map(DocNode::pieces) {
                match piece.kind() {
                    PieceKind::LineBreak => is_line_start = true,
                    PieceKind::LineMarker | PieceKind::Margin | PieceKind::Whitespace => {}
                    // The `>` of a quote, and a backslash, are no part of what is referred to.
                    PieceKind::Mark if piece.text() == ">" && is_line_start => {}
                    PieceKind::Mark if piece.text() == "\\" => {}
                    _ => {
                        is_line_start = false;
                        written.push_str(&translated(piece.text()));
                    }
                }
            }
            written
        })
        .collect()
}

fn without_space(text: &str) -> String {
    text.split_whitespace().collect()
}

/// What the lines of a file have before the content of a comment.
const MARGIN: &str = "\n    ///";

/// The nodes that each comment gives. They were compared with those of the JDK's parser.
#[test]
fn the_nodes_of_every_comment_are_as_they_were() {
    let mut written = String::new();
    for (name, text, _) in inputs() {
        if !name.starts_with("commonmark-") {
            continue;
        }
        writeln!(written, "## {name}").expect("a string can be written to");
        for lines in comments(&text, JavaVersion::NEWEST) {
            if !is_markdown(&text, lines[0]) {
                continue;
            }
            let comment = parse_markdown(&text, &lines, JavaVersion::NEWEST).expect(&name);
            let shown = |node: DocNode<'_>| {
                let text = &text.as_str()[node.range().to_usize()];
                text.replace(MARGIN, "\n")
            };
            writeln!(written, "\n{:?}", shown(comment.root())).expect("a string can be written to");
            for node in comment.nodes() {
                if matches!(node.kind(), NodeKind::Comment | NodeKind::Description) {
                    continue;
                }
                let around = iter::successors(node.parent(), |node| node.parent());
                let indentation = "  ".repeat(around.count());
                writeln!(written, "{indentation}{:?} {:?}", node.kind(), shown(node))
                    .expect("a string can be written to");
            }
            let marks = comment.pieces();
            let marks = marks.filter(|piece| piece.kind() == PieceKind::Mark);
            let marks: Vec<&str> = marks.map(DocPiece::text).collect();
            writeln!(written, "    marks: {}", marks.join(" "))
                .expect("a string can be written to");
        }
        written.push('\n');
    }
    expect_file![concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/snapshots/commonmark.txt"
    )]
    .assert_eq(&written);
}
