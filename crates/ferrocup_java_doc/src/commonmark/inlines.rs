//! The inlines of a block (section 6).

use std::collections::BTreeMap;
use std::ops::Range;

use crate::content::Item;
use crate::readings::Readings;
use crate::reference::{self, Event, LoneName};
use crate::{NodeKind, PieceKind};

use super::html::{self, Characters, Title};
use super::{TAG, Text, punctuation};

/// Finds the inlines in the lines of a block.
pub(super) fn read(
    text: &mut Text<'_>,
    items: &[Item],
    readings: Readings,
    lines: &[Range<usize>],
) {
    let mut characters = Vec::new();
    let mut places = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            characters.push('\n');
            // The end of the line before, with the white space there.
            let before = lines.get(index - 1).map_or(line.start, |line| line.end);
            places.push(before);
        }
        let cells = text.cells.get(line.clone()).unwrap_or_default();
        characters.extend(cells.iter().map(|cell| cell.value));
        places.extend(line.clone());
    }
    let characters = Characters::new(characters, text.steps);
    let mut code_marks: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut at = 0;
    while at < characters.len() {
        let length = html::count(&characters, at, |c| c == '`');
        if length > 0 {
            code_marks.entry(length).or_default().push(at);
        }
        at += length.max(1);
    }
    let mut inlines = Inlines {
        text,
        items,
        readings,
        characters,
        places,
        code_marks,
        without_end: Vec::new(),
        runs: Vec::new(),
        brackets: Vec::new(),
        inactive: 0,
    };
    let mut at = 0;
    while at < inlines.characters.len() {
        at = inlines.inline(at).max(at + 1);
    }
    inlines.emphasis(0);
}

/// A run of `*` or of `_` that may be a mark of emphasis (section 6.2).
#[derive(Clone, Copy, Debug)]
struct Run {
    mark: char,
    /// What is left of it.
    start: usize,
    end: usize,
    /// How long it was.
    length: usize,
    can_open: bool,
    can_close: bool,
}

/// A `[` or a `![` that no `]` has met.
#[derive(Clone, Copy, Debug)]
struct Bracket {
    start: usize,
    /// Where the text after it starts.
    text: usize,
    is_image: bool,
    /// How many runs are before it.
    runs: usize,
    /// Whether another `[` comes after it. What it opens is then no label.
    holds_another: bool,
    /// Whether a link to a program element is in it.
    holds_reference: bool,
}

struct Inlines<'a, 'b> {
    text: &'a mut Text<'b>,
    items: &'a [Item],
    readings: Readings,
    /// The characters of the block, with one `\n` between two lines.
    characters: Characters<'b>,
    /// The cell of each.
    places: Vec<usize>,
    /// Where the runs of backticks start, by their length.
    code_marks: BTreeMap<usize, Vec<usize>>,
    /// What was looked for as the end of an HTML inline, and is not in the rest of the text.
    without_end: Vec<&'static str>,
    runs: Vec<Run>,
    brackets: Vec<Bracket>,
    /// How many brackets are before the last link, which has to be in no other.
    inactive: usize,
}

impl Inlines<'_, '_> {
    fn value(&self, at: usize) -> Option<char> {
        self.characters.get(at)
    }

    /// The cell of the character at `at`.
    fn place(&self, at: usize) -> usize {
        self.places.get(at).copied().unwrap_or_default()
    }

    /// The cells of a range of characters, which is not empty.
    fn cells(&self, range: Range<usize>) -> Range<usize> {
        self.place(range.start)..self.place(range.end - 1) + 1
    }

    fn mark(&mut self, range: Range<usize>) {
        if !range.is_empty() {
            let cells = self.cells(range);
            self.text.mark(cells);
        }
    }

    fn node(&mut self, kind: NodeKind, range: Range<usize>) {
        let cells = self.cells(range);
        self.text.node(kind, cells.start, cells.end);
    }

    /// Reads what starts at `at`. Gives where it ends.
    fn inline(&mut self, at: usize) -> usize {
        let Some(value) = self.value(at) else {
            return at;
        };
        match value {
            '\\' => self.backslash(at),
            '\n' => {
                self.line_end(at);
                at + 1
            }
            '`' => self.code(at),
            '<' => self.angle_bracket(at),
            '&' => {
                let Some(end) = html::entity(&self.characters, at) else {
                    return at + 1;
                };
                self.node(NodeKind::Entity, at..end);
                self.mark(at..at + 1);
                let name = self.cells(at + 1..end - 1);
                self.text.set(name, PieceKind::Name);
                self.mark(end - 1..end);
                end
            }
            '*' | '_' => self.run(at, value),
            '[' => self.open_bracket(at, at + 1),
            '!' if self.value(at + 1) == Some('[') => self.open_bracket(at, at + 2),
            ']' => self.close_bracket(at),
            _ => at + 1,
        }
    }

    /// Section 2.4, and section 6.7 for one at the end of a line.
    fn backslash(&mut self, at: usize) -> usize {
        match self.value(at + 1) {
            Some('\n') if self.text.value(self.place(at) + 1) == Some('\n') => {
                let start = self.place(at);
                self.text.node(NodeKind::HardBreak, start, start + 2);
                self.mark(at..at + 1);
                at + 2
            }
            Some(next) if next.is_ascii_punctuation() => {
                self.node(NodeKind::BackslashEscape, at..at + 2);
                self.mark(at..at + 1);
                at + 2
            }
            _ => at + 1,
        }
    }

    /// Two spaces or more at the end of a line break it (section 6.7).
    fn line_end(&mut self, at: usize) {
        let start = self.place(at);
        let rest = self.text.cells.get(start..).unwrap_or_default();
        let blanks = rest.iter().take_while(|cell| cell.value != '\n').count();
        self.text.step(blanks);
        let spaces = rest.get(..blanks).unwrap_or_default().iter().rev();
        if spaces.take_while(|cell| cell.value == ' ').count() >= 2 {
            self.text
                .node(NodeKind::HardBreak, start, start + blanks + 1);
        }
    }

    /// Section 6.1.
    fn code(&mut self, at: usize) -> usize {
        let length = html::count(&self.characters, at, |c| c == '`');
        let after = at + length;
        let starts = self.code_marks.get(&length);
        let close = starts.and_then(|starts| {
            let next = starts.partition_point(|start| *start < after);
            starts.get(next).copied()
        });
        let Some(close) = close else {
            return after;
        };
        self.node(NodeKind::CodeSpan, at..close + length);
        self.mark(at..after);
        self.mark(close..close + length);
        close + length
    }

    /// An address or HTML (sections 6.5 and 6.6).
    fn angle_bracket(&mut self, at: usize) -> usize {
        if let Some(end) = html::autolink(&self.characters, at) {
            self.node(NodeKind::Autolink, at..end);
            self.mark(at..at + 1);
            self.mark(end - 1..end);
            return end;
        }
        let Some(end) = self.html(at) else {
            return at + 1;
        };
        self.node(NodeKind::HtmlInline, at..end);
        end
    }

    fn html(&mut self, at: usize) -> Option<usize> {
        let starts = |wanted: &str| html::starts_with(&self.characters, at, wanted);
        if starts("<!-->") {
            return Some(at + 5);
        }
        if starts("<!--->") {
            return Some(at + 6);
        }
        if starts("<!--") {
            return self.end_of(at + 4, "-->");
        }
        if starts("<?") {
            return self.end_of(at + 2, "?>");
        }
        if starts("<![CDATA[") {
            return self.end_of(at + 9, "]]>");
        }
        if starts("<!") {
            let is_declaration = self.value(at + 2)?.is_ascii_alphabetic();
            return is_declaration.then(|| self.end_of(at + 2, ">")).flatten();
        }
        html::tag(&self.characters, at)
    }

    /// Where the first `wanted` from `at` on ends.
    fn end_of(&mut self, at: usize, wanted: &'static str) -> Option<usize> {
        if self.without_end.contains(&wanted) {
            return None;
        }
        let mut places = at..self.characters.len();
        let found = places.find(|at| html::starts_with(&self.characters, *at, wanted));
        self.text.step(found.unwrap_or(self.characters.len()) - at);
        if found.is_none() {
            self.without_end.push(wanted);
        }
        found.map(|found| found + wanted.len())
    }

    // Emphasis.

    fn run(&mut self, at: usize, mark: char) -> usize {
        let length = html::count(&self.characters, at, |c| c == mark);
        let end = at + length;
        let before = at.checked_sub(1).and_then(|before| self.value(before));
        let after = self.value(end);
        let is_space = |c: Option<char>| c.is_none_or(is_white_space);
        let is_punctuation = |c: Option<char>| c.is_some_and(punctuation::is_punctuation);
        let is_left = !is_space(after)
            && (!is_punctuation(after) || is_space(before) || is_punctuation(before));
        let is_right = !is_space(before)
            && (!is_punctuation(before) || is_space(after) || is_punctuation(after));
        let is_word = mark == '_';
        self.runs.push(Run {
            mark,
            start: at,
            end,
            length,
            can_open: is_left && (!is_word || !is_right || is_punctuation(before)),
            can_close: is_right && (!is_word || !is_left || is_punctuation(after)),
        });
        end
    }

    /// Pairs the runs from `first` on (Appendix, "process emphasis"), and forgets them.
    fn emphasis(&mut self, first: usize) {
        let runs = self.runs.split_off(first.min(self.runs.len()));
        let mut openers: Vec<Run> = Vec::new();
        // For each kind of run that closes, how many of the first openers it cannot pair with.
        let mut checked = [0_usize; 12];
        for mut run in runs {
            let kind =
                usize::from(run.mark == '_') * 6 + usize::from(run.can_open) * 3 + run.length % 3;
            while run.can_close && run.start < run.end {
                let bottom = checked.get(kind).copied().unwrap_or_default();
                let candidates = openers.get(bottom..).unwrap_or_default();
                let found = candidates.iter().rposition(|opener| pairs(opener, &run));
                let looked_at = found.map_or(candidates.len(), |found| candidates.len() - found);
                self.text.step(looked_at + 1);
                let Some(found) = found else {
                    if let Some(checked) = checked.get_mut(kind) {
                        *checked = openers.len();
                    }
                    break;
                };
                openers.truncate(bottom + found + 1);
                let Some(opener) = openers.last_mut() else {
                    break;
                };
                let is_strong = opener.end - opener.start >= 2 && run.end - run.start >= 2;
                let (kind, length) = if is_strong {
                    (NodeKind::Strong, 2)
                } else {
                    (NodeKind::Emphasis, 1)
                };
                opener.end -= length;
                let start = opener.end;
                let is_used = opener.start == opener.end;
                let end = run.start + length;
                self.node(kind, start..end);
                self.mark(start..start + length);
                self.mark(run.start..end);
                run.start = end;
                if is_used {
                    openers.pop();
                }
                for checked in &mut checked {
                    *checked = openers.len().min(*checked);
                }
            }
            if run.can_open && run.start < run.end {
                openers.push(run);
            }
        }
    }

    // Links and images (sections 6.3 and 6.4).

    fn open_bracket(&mut self, start: usize, text: usize) -> usize {
        if let Some(last) = self.brackets.last_mut() {
            last.holds_another = true;
        }
        self.brackets.push(Bracket {
            start,
            text,
            is_image: text - start == 2,
            runs: self.runs.len(),
            holds_another: false,
            holds_reference: false,
        });
        text
    }

    fn close_bracket(&mut self, at: usize) -> usize {
        let after = at + 1;
        let Some(bracket) = self.brackets.pop() else {
            return after;
        };
        let is_active = bracket.is_image || self.brackets.len() >= self.inactive;
        self.inactive = self.inactive.min(self.brackets.len());
        let whole = self.text.whole.len();
        let end = is_active.then(|| self.link_end(bracket, at)).flatten();
        let is_reference = self.text.whole.len() > whole;
        if ((is_reference && !bracket.is_image) || bracket.holds_reference)
            && let Some(around) = self.brackets.last_mut()
        {
            around.holds_reference = true;
        }
        let Some(end) = end else {
            return after;
        };
        let close = self.place(at);
        let last = self.text.whole.last();
        if is_reference && last.is_some_and(|(cells, _)| cells.start < close) {
            // The reference is between these brackets, not in a label after them. A `_` in a name is no
            // mark.
            self.runs.truncate(bracket.runs);
        } else {
            self.emphasis(bracket.runs);
        }
        let kind = if bracket.is_image {
            NodeKind::Image
        } else {
            NodeKind::Link
        };
        self.node(kind, bracket.start..end);
        self.mark(bracket.start..bracket.text);
        self.mark(at..after);
        // The JDK has a link around a link to a program element, though none around another.
        if !bracket.is_image && !is_reference {
            self.inactive = self.brackets.len();
        }
        end
    }

    /// Where the link or the image ends whose text ends with the `]` at `close`, if it is one.
    fn link_end(&mut self, bracket: Bracket, close: usize) -> Option<usize> {
        let after = close + 1;
        if let Some(end) = self.address(after) {
            self.mark(after..after + 1);
            self.mark(end - 1..end);
            return Some(end);
        }
        if let Some(end) = html::label(&self.characters, after) {
            self.text.step(end - after);
            if end - after > 2 {
                let is_defined = self.is_label(after + 1..end - 1, bracket, end);
                if is_defined {
                    self.mark(after..after + 1);
                    self.mark(end - 1..end);
                }
                return is_defined.then_some(end);
            }
            let is_defined =
                !bracket.holds_another && self.is_label(bracket.text..close, bracket, end);
            if is_defined {
                self.mark(after..end);
            }
            return is_defined.then_some(end);
        }
        let is_defined =
            !bracket.holds_another && self.is_label(bracket.text..close, bracket, after);
        is_defined.then_some(after)
    }

    /// Where the address and the title in parentheses after the text of a link end.
    fn address(&mut self, at: usize) -> Option<usize> {
        let text = &self.characters;
        if text.get(at) != Some('(') {
            return None;
        }
        let space = |at: usize| at + html::count(text, at, html::is_space);
        let start = space(at + 1);
        let address = html::destination(text, start)?;
        let mut end = space(address);
        if end > address
            && let Title::End(title) = html::title(text, end)
        {
            end = space(title);
        }
        self.text.step(end - at);
        if text.get(end) != Some(')') {
            return None;
        }
        Some(end + 1)
    }

    /// Whether a label is that of a link: a definition has it, or it is a reference to a program element.
    /// The JDK's parser makes a link of such a reference, and Ferrocup makes a node of it. The link or
    /// the image ends at `end`.
    fn is_label(&mut self, range: Range<usize>, bracket: Bracket, end: usize) -> bool {
        if self.is_defined(range.clone()) {
            return true;
        }
        // A link to a program element has no other in it. An image may. But `javadoc` makes no image of
        // such a reference, so the brackets are the text of a link when an address or a label follows.
        let can_refer = if bracket.is_image {
            !self.is_link_text_before(end)
        } else {
            !bracket.holds_reference
        };
        can_refer && self.reference(range)
    }

    /// Whether what is at `at` makes a link of the brackets before it: an address, or a label that a
    /// definition has. Such a label is a link of its own when a reference to a program element follows.
    fn is_link_text_before(&mut self, at: usize) -> bool {
        if self.address(at).is_some() {
            return true;
        }
        let Some(end) = html::label(&self.characters, at) else {
            return false;
        };
        if !self.is_defined(at + 1..end - 1) {
            return false;
        }
        let Some(next) = html::label(&self.characters, end) else {
            return true;
        };
        let whole = self.text.whole.len();
        let refers = !self.is_defined(end + 1..next - 1) && self.reference(end + 1..next - 1);
        // The label is read again when its own link is.
        self.text.whole.truncate(whole);
        !refers
    }

    /// Whether a definition has a label.
    fn is_defined(&mut self, label: Range<usize>) -> bool {
        // A label is no longer than that.
        if label.is_empty() || label.len() > 999 {
            return false;
        }
        self.text.step(label.len());
        let label = self.characters.slice(label).unwrap_or_default();
        html::normalized(label).is_some_and(|name| self.text.labels.contains(&name))
    }

    /// Whether a label is a reference to a program element, which is then read.
    fn reference(&mut self, range: Range<usize>) -> bool {
        if range.len() > 999 {
            return false;
        }
        // White space may be between any two parts of the reference.
        let is_space = |at: usize| self.value(at).is_some_and(html::is_space);
        let mut parts: Vec<usize> = Vec::new();
        let mut at = range.start;
        while at < range.end {
            let has = |mark: &str| html::starts_with(&self.characters, at, mark);
            if is_space(at) {
                let after = at + html::count(&self.characters, at, html::is_space);
                // Between two words, or two `#`, it is what keeps them apart.
                let is_between = |is_part: &dyn Fn(char) -> bool| {
                    let is_part = |at: usize| self.value(at).is_some_and(is_part);
                    parts.last().is_some_and(|last| is_part(*last)) && is_part(after)
                };
                let last = parts.last().and_then(|last| self.value(*last));
                if last == Some('/') && self.value(after) == Some('#') {
                    return false;
                }
                let continues_name = |value| self.readings.continues_name(value);
                if is_between(&continues_name) || is_between(&|value| value == '#') {
                    parts.push(at);
                }
                at = after;
            } else if has("\\[\\]") && at + 4 <= range.end {
                // A label has a backslash before each bracket of an array.
                parts.extend([at + 1, at + 3]);
                at += 4;
            } else if self.value(at) == Some(TAG) {
                return false;
            } else {
                parts.push(at);
                at += 1;
            }
        }
        let (Some(first), Some(last)) = (parts.first(), parts.last()) else {
            return false;
        };
        // The JDK has these exceptions.
        let ends_with = |mark| self.value(*last) == Some(mark);
        if (is_space(range.start) && self.value(*first) == Some('#'))
            || (is_space(range.end - 1) && (ends_with(')') || ends_with('/')))
        {
            return false;
        }
        let cells = self.cells(*first..last + 1);
        let kept = parts
            .iter()
            .filter_map(|at| self.text.cells.get(self.place(*at)));
        let kept: Vec<usize> = kept.map(|cell| cell.start).collect();
        let items = kept.iter().filter_map(|at| self.items.get(*at).copied());
        let items: Vec<Item> = items.collect();
        let mut read = Vec::new();
        let lone_name = LoneName::Type;
        if reference::read(&items, 0, items.len(), lone_name, self.readings, &mut read).is_err() {
            return false;
        }
        let mut events = Vec::with_capacity(read.len());
        // Where the next piece starts.
        let mut next = self.text.cells.get(cells.start).map(|cell| cell.start);
        for event in read {
            let Event::Piece(kind, from, to) = event else {
                events.push(event);
                continue;
            };
            let mut piece: Option<(usize, usize)> = None;
            for &at in kept.get(from..to).unwrap_or_default() {
                if let Some(next) = next.filter(|next| *next < at) {
                    events.extend(piece.take().map(|(from, to)| Event::Piece(kind, from, to)));
                    events.push(Event::Piece(PieceKind::Mark, next, at));
                }
                piece = Some((piece.map_or(at, |(from, _)| from), at + 1));
                next = Some(at + 1);
            }
            events.extend(piece.map(|(from, to)| Event::Piece(kind, from, to)));
        }
        self.text.whole.push((cells, events));
        true
    }
}

/// Whether a run can close what another one opens (section 6.2, rules 9 and 10).
fn pairs(opener: &Run, closer: &Run) -> bool {
    let is_either = opener.can_close || closer.can_open;
    let is_multiple = |length: usize| length.is_multiple_of(3);
    opener.mark == closer.mark
        && (!is_either
            || !is_multiple(opener.length + closer.length)
            || (is_multiple(opener.length) && is_multiple(closer.length)))
}

/// White space of Unicode (section 2.1).
fn is_white_space(value: char) -> bool {
    value.is_whitespace() && !matches!(value, '\u{B}' | '\u{85}' | '\u{2028}' | '\u{2029}')
}
