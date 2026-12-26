//! The Markdown between the tags of a documentation comment, as version 0.31.2 of the CommonMark
//! specification reads it, with pipe tables. The sections that are named here are its sections.
//!
//! A tag is one character to it, which it does not look inside. Blocks are found first, then the inlines
//! of each block that has some (Appendix, "A parsing strategy").

mod blocks;
mod html;
mod inlines;
mod punctuation;

use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::ops::Range;

use ferrocup_text::TextRange;

use crate::content::Item;
use crate::readings::Readings;
use crate::reference::Event;
use crate::{DocProblem, DocProblemKind, NESTING_LIMIT, NodeKind, PieceKind};

/// What stands for a tag. It is a symbol, which decides whether a mark beside it can be one of emphasis.
const TAG: char = '\u{FFFC}';

/// One character of a text, or a tag in it.
#[derive(Clone, Copy, Debug)]
struct Unit {
    value: char,
    /// Where it is in the content of the comment.
    start: usize,
    end: usize,
}

/// A node, whose range is one of cells.
#[derive(Clone, Copy, Debug)]
struct Node {
    kind: NodeKind,
    start: usize,
    end: usize,
}

/// What is known of a text while it is read.
#[derive(Debug)]
struct Text<'a> {
    cells: Vec<Unit>,
    /// What each cell is a piece of.
    kinds: Vec<PieceKind>,
    /// The nodes. Of two with the same range the first is around the other.
    nodes: Vec<Node>,
    /// The tags and the references: the cells of each, and the events that make it.
    whole: Vec<(Range<usize>, Vec<Event>)>,
    /// The labels that a link reference definition gives an address (section 4.7).
    labels: BTreeSet<String>,
    steps: &'a Cell<u64>,
}

impl Text<'_> {
    fn step(&self, count: usize) {
        self.steps.set(self.steps.get() + count as u64);
    }

    fn value(&self, at: usize) -> Option<char> {
        self.cells.get(at).map(|cell| cell.value)
    }

    fn set(&mut self, range: Range<usize>, kind: PieceKind) {
        if let Some(kinds) = self.kinds.get_mut(range) {
            kinds.fill(kind);
        }
    }

    fn mark(&mut self, range: Range<usize>) {
        self.set(range, PieceKind::Mark);
    }

    fn node(&mut self, kind: NodeKind, start: usize, end: usize) -> usize {
        self.nodes.push(Node { kind, start, end });
        self.nodes.len() - 1
    }
}

/// Reads the text of every description among the events of a comment as Markdown. Gives the events with
/// its nodes, and the steps that it took.
pub(crate) fn read(
    items: &[Item],
    readings: Readings,
    events: Vec<Event>,
    problems: &mut Vec<DocProblem>,
) -> (Vec<Event>, u64) {
    let steps = Cell::new(0);
    let mut read = Vec::with_capacity(events.len());
    let mut open = Vec::new();
    for event in events {
        if event == Event::Finish
            && let Some((NodeKind::Description, start)) = open.pop()
        {
            let mut text = text(items, read.split_off(start), &steps);
            for content in blocks::read(&mut text) {
                inlines::read(&mut text, items, readings, &content);
            }
            write(text, items, &mut read, problems);
        }
        read.push(event);
        if let Event::Start(kind) = event {
            open.push((kind, read.len()));
        }
    }
    (read, steps.get())
}

/// The text that the events of a description describe.
fn text<'a>(items: &[Item], events: Vec<Event>, steps: &'a Cell<u64>) -> Text<'a> {
    let mut text = Text {
        cells: Vec::new(),
        kinds: Vec::new(),
        nodes: Vec::new(),
        whole: Vec::new(),
        labels: BTreeSet::new(),
        steps,
    };
    let mut depth = 0_usize;
    let mut tag = Vec::new();
    for event in events {
        if let (0, Event::Piece(_, start, end)) = (depth, event) {
            let range = items.get(start..end).unwrap_or_default();
            text.cells
                .extend((start..).zip(range).map(|(start, item)| Unit {
                    value: item.value,
                    start,
                    end: start + 1,
                }));
            continue;
        }
        match event {
            Event::Start(_) => depth += 1,
            Event::Finish => depth = depth.saturating_sub(1),
            Event::Piece(..) => {}
        }
        tag.push(event);
        if depth > 0 {
            continue;
        }
        let events = std::mem::take(&mut tag);
        let mut pieces = events.iter().filter_map(|event| match event {
            Event::Piece(_, start, end) => Some((*start, *end)),
            _ => None,
        });
        if let Some((start, end)) = pieces.next() {
            let end = pieces.next_back().map_or(end, |(_, end)| end);
            let at = text.cells.len();
            text.cells.push(Unit {
                value: TAG,
                start,
                end,
            });
            text.whole.push((at..at + 1, events));
        }
    }
    text.kinds = vec![PieceKind::Text; text.cells.len()];
    text
}

/// Writes down the nodes and the pieces of a text.
///
/// Blocks and inlines nest as deep as the limit. What is deeper is erroneous.
fn write(text: Text<'_>, items: &[Item], events: &mut Vec<Event>, problems: &mut Vec<DocProblem>) {
    text.step(text.cells.len() + text.nodes.len());
    let Text {
        cells,
        kinds,
        mut nodes,
        mut whole,
        ..
    } = text;
    nodes.retain(|node| node.start < node.end);
    nodes.sort_by_key(|node| (node.start, Reverse(node.end)));
    let mut nodes = nodes.into_iter().peekable();
    whole.sort_by_key(|(range, _)| range.start);
    let mut whole = whole.into_iter().peekable();

    // The end of each open node, and whether it counts for the limit.
    let mut open: Vec<(usize, bool)> = Vec::new();
    let mut depth = 0;
    let mut erroneous_to = 0;
    let mut at = 0;
    loop {
        while let Some((_, counts)) = open.pop_if(|(end, _)| *end <= at) {
            depth -= usize::from(counts);
            events.push(Event::Finish);
        }
        let Some(cell) = cells.get(at) else {
            return;
        };
        while let Some(node) = nodes.next_if(|node| node.start <= at) {
            let around = open.last().map_or(cells.len(), |(end, _)| *end);
            // What is in a reference has no nodes of its own.
            if node.start < at || node.end > around || at < erroneous_to {
                continue;
            }
            let counts = nests(node.kind);
            let mut kind = node.kind;
            if counts && depth == NESTING_LIMIT {
                kind = NodeKind::Erroneous;
                erroneous_to = node.end;
                report(&cells, node, items, problems);
            }
            depth += usize::from(counts);
            open.push((node.end, counts));
            events.push(Event::Start(kind));
        }
        // What is erroneous has no reference in it, but it has tags.
        let is_left_out = |(range, events): &(Range<usize>, Vec<Event>)| {
            let is_reference = events.first() == Some(&Event::Start(NodeKind::Reference));
            range.start < at || (range.start == at && at < erroneous_to && is_reference)
        };
        while whole.next_if(is_left_out).is_some() {}
        if let Some((range, tag)) = whole.next_if(|(range, _)| range.start == at) {
            events.extend(tag);
            at = range.end;
            continue;
        }
        let kind = |at: usize| match kinds.get(at) {
            Some(kind) if at >= erroneous_to => *kind,
            _ => PieceKind::Text,
        };
        // A piece goes on up to the next node, tag or other kind.
        let mut end = open.last().map_or(cells.len(), |(end, _)| *end);
        if let Some(node) = nodes.peek() {
            end = end.min(node.start);
        }
        if let Some((range, _)) = whole.peek() {
            end = end.min(range.start);
        }
        let next = (at + 1..end).find(|next| kind(*next) != kind(at));
        let last = next.unwrap_or(end.max(at + 1));
        let to = cells.get(last - 1).map_or(cell.end, |cell| cell.end);
        events.push(Event::Piece(kind(at), cell.start, to));
        at = last;
    }
}

/// Whether nodes of a kind can be in one another. An item of a list counts for its list.
fn nests(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::BlockQuote
            | NodeKind::ListItem
            | NodeKind::Emphasis
            | NodeKind::Strong
            | NodeKind::Link
            | NodeKind::Image
    )
}

fn report(cells: &[Unit], node: Node, items: &[Item], problems: &mut Vec<DocProblem>) {
    if let (Some(first), Some(last)) = (cells.get(node.start), cells.get(node.end - 1))
        && let (Some(first), Some(last)) = (items.get(first.start), items.get(last.end - 1))
        && let Some(range) = TextRange::new(first.start, last.end)
    {
        let kind = DocProblemKind::NestingTooDeep;
        problems.push(DocProblem { kind, range });
    }
}
