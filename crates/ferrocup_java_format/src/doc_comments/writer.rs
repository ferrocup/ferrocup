//! The rules of the layout: which parts of a comment start a line, how far in, and what is between.

use super::structure::{LineStart, Part, PartKind, Structure};
use super::{Glue, Paragraph, TraditionalLayout, Word, WordText};

/// The most columns that the lines of a comment are indented by, after the star and its space: what
/// eight `<li>` in each other take, and half of a line of 100. Without a limit, the result could have the
/// square of the size of the comment.
const MOST_INDENT: usize = 48;

/// The last thing that was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Last {
    Nothing,
    /// A word.
    Text,
    /// The name of a block tag.
    Tag,
    /// The start of a paragraph, an item or a heading. The next word is right after it.
    Start,
    /// A `<br>`, after which an empty line starts no paragraph.
    Break,
    /// An HTML comment, after which none does either.
    Comment,
    /// A list, a quote, a heading or copied text, after which none does.
    Block,
}

/// A list that is open, or an item outside of any list.
#[derive(Debug)]
struct Level {
    is_list: bool,
    /// The width of the start tag of its item, which the later lines of the item go past.
    item: usize,
}

/// How many line breaks are before the next word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Breaks {
    None,
    Line,
    Blank,
}

#[derive(Debug)]
struct Writer {
    filled: TraditionalLayout,
    breaks: Breaks,
    last: Last,
    is_in_tag: bool,
    levels: Vec<Level>,
    /// Whether an end tag was left out right before, or with only HTML comments after it.
    has_left_out: bool,
    /// Whether that was the end of an item, which a paragraph, a list and the like do not end.
    has_left_out_item: bool,
}

/// The paragraphs of a comment, or `None` when a rule would change what the comment says, or when a line
/// would start too far in.
pub(super) fn write(structure: &Structure) -> Option<TraditionalLayout> {
    let mut writer = Writer {
        filled: TraditionalLayout {
            has_margin: structure.has_margin,
            ..TraditionalLayout::default()
        },
        breaks: Breaks::None,
        last: Last::Nothing,
        is_in_tag: false,
        levels: Vec::new(),
        has_left_out: false,
        has_left_out_item: false,
    };
    for part in &structure.parts {
        writer.part(part)?;
    }
    Some(writer.filled)
}

/// What stands before a part: a space where white space is, and otherwise `glue`.
fn glue(part: &Part, glue: Glue) -> Glue {
    if part.is_spaced { Glue::Space } else { glue }
}

impl Writer {
    /// Writes a part, or gives `None` when a rule would change what the comment says, or when the lines
    /// after it would start too far in.
    fn part(&mut self, part: &Part) -> Option<()> {
        let has_left_out = std::mem::take(&mut self.has_left_out);
        let has_left_out_item = std::mem::take(&mut self.has_left_out_item);
        match part.kind {
            PartKind::Tag | PartKind::Item | PartKind::ListEnd | PartKind::QuoteEnd => {}
            PartKind::ParagraphEnd | PartKind::ItemEnd | PartKind::Comment => {
                self.has_left_out_item = has_left_out_item;
            }
            // Without the end tag, this would be in the item.
            _ if has_left_out_item => return None,
            _ => {}
        }
        let text = || WordText::Source(part.lines.clone());
        match part.kind {
            PartKind::Word => {
                self.before_words(part, has_left_out)?;
                // The JDK would read a block tag there.
                if part.line_start == LineStart::AtSign
                    && (self.last == Last::Nothing || self.breaks > Breaks::None)
                {
                    return None;
                }
                let glue = match part {
                    _ if self.last == Last::Start || !part.is_spaced => Glue::Tight,
                    part if part.line_start != LineStart::Any => Glue::Bound,
                    _ => Glue::Space,
                };
                self.put(text(), glue, Last::Text);
            }
            PartKind::HeadingEnd => {
                self.before_words(part, has_left_out)?;
                let glue = glue(part, Glue::Tight);
                self.put(text(), glue, Last::Block);
                self.ask(Breaks::Blank);
            }
            PartKind::Tag => {
                let is_first = !self.filled.has_tags;
                self.ask(if is_first {
                    Breaks::Blank
                } else {
                    Breaks::Line
                });
                self.levels.clear();
                self.is_in_tag = false;
                self.put(text(), Glue::Space, Last::Tag);
                self.is_in_tag = true;
                self.filled.has_tags = true;
                self.hang();
            }
            // One before all text says nothing.
            PartKind::Paragraph { is_plain: true } if self.last == Last::Nothing => {}
            PartKind::Paragraph { is_plain: true } => {
                self.start_paragraph(WordText::Marker("<p>"));
            }
            PartKind::Paragraph { is_plain: false } => self.start_paragraph(text()),
            PartKind::ParagraphEnd => self.has_left_out = true,
            PartKind::ItemEnd => {
                self.has_left_out = true;
                self.has_left_out_item = true;
            }
            PartKind::Break { is_plain } => {
                // What the tag ended would not end before the line break.
                if has_left_out && self.last != Last::Block {
                    return None;
                }
                let marker = is_plain.then_some(WordText::Marker("<br>"));
                let glue = glue(part, Glue::Soft);
                self.put(marker.unwrap_or_else(text), glue, Last::Break);
                self.ask(Breaks::Line);
            }
            PartKind::ListStart => {
                self.on_a_line(Breaks::Blank, text(), Last::Block, Breaks::Line);
                self.levels.push(Level {
                    is_list: true,
                    item: 0,
                });
            }
            PartKind::Item => self.item(text(), part),
            PartKind::ListEnd => {
                if let Some(list) = self.levels.iter().rposition(|level| level.is_list) {
                    self.levels.truncate(list);
                    // What ends in the list has no empty line after it.
                    self.breaks = self.breaks.min(Breaks::Line);
                }
                self.on_a_line(Breaks::Line, text(), Last::Block, Breaks::Blank);
            }
            PartKind::QuoteStart => {
                self.on_a_line(Breaks::Blank, text(), Last::Block, Breaks::Line);
            }
            PartKind::QuoteEnd => self.on_a_line(Breaks::Line, text(), Last::Block, Breaks::Blank),
            PartKind::HeadingStart => {
                self.ask(Breaks::Blank);
                self.put(text(), Glue::Space, Last::Start);
            }
            PartKind::Block => self.on_a_line(Breaks::Blank, text(), Last::Block, Breaks::Blank),
            // White space would come between it and the text.
            PartKind::Comment if self.last == Last::Text && !part.is_spaced => return None,
            PartKind::Comment => {
                // It ends nothing, so the text after it can still come to be in what the tag ended.
                self.has_left_out = has_left_out && self.last != Last::Block;
                self.on_a_line(Breaks::Line, text(), Last::Comment, Breaks::Line);
            }
        }
        (self.indent() <= MOST_INDENT).then_some(())
    }

    /// Does what is due before words, or before the end of a heading: words that an empty line is
    /// before start a paragraph.
    fn before_words(&mut self, part: &Part, has_left_out: bool) -> Option<()> {
        let is_word = part.kind == PartKind::Word;
        let starts_paragraph = is_word && part.is_apart && self.last == Last::Text;
        // An HTML comment gets lines of its own, so white space has to be there already.
        if self.last == Last::Comment && !part.is_spaced {
            return None;
        }
        // Without the end tag that was left out, this text would be in what the tag ended.
        if has_left_out && !starts_paragraph && self.last != Last::Block {
            return None;
        }
        if starts_paragraph {
            self.start_paragraph(WordText::Marker("<p>"));
        }
        Some(())
    }

    /// Writes what has lines of its own, with the line breaks around it.
    fn on_a_line(&mut self, before: Breaks, text: WordText, last: Last, after: Breaks) {
        self.ask(before);
        self.put(text, Glue::Space, last);
        self.ask(after);
    }

    fn start_paragraph(&mut self, text: WordText) {
        self.ask(Breaks::Blank);
        self.put(text, Glue::Space, Last::Start);
    }

    /// Writes the start tag of an item, and has the later lines go past it.
    fn item(&mut self, text: WordText, part: &Part) {
        // The item before it ends here.
        if self.levels.last().is_some_and(|level| !level.is_list) {
            self.levels.pop();
        }
        if let Some(list) = self.levels.last_mut() {
            list.item = 0;
        }
        self.ask(Breaks::Line);
        self.put(text, Glue::Space, Last::Start);
        let item = part.width;
        match self.levels.last_mut() {
            Some(list) => list.item = item,
            None => self.levels.push(Level {
                is_list: false,
                item,
            }),
        }
        self.hang();
    }

    /// Asks for line breaks before the next word. Nothing is before the first one.
    fn ask(&mut self, breaks: Breaks) {
        if self.last != Last::Nothing {
            self.breaks = self.breaks.max(breaks);
        }
    }

    fn indent(&self) -> usize {
        let levels = self.levels.iter();
        let levels = levels.map(|level| level.item + if level.is_list { 2 } else { 0 });
        levels.sum::<usize>() + if self.is_in_tag { 4 } else { 0 }
    }

    /// Writes a word, on a new line when line breaks were asked for.
    fn put(&mut self, text: WordText, glue: Glue, last: Last) {
        let breaks = std::mem::replace(&mut self.breaks, Breaks::None);
        let word = Word { text, glue };
        match self.filled.paragraphs.last_mut() {
            Some(paragraph) if breaks == Breaks::None => paragraph.words.push(word),
            _ => {
                // In a list and in a block tag, no line is empty.
                let is_inside = self.is_in_tag || self.levels.iter().any(|level| level.is_list);
                let indent = self.indent();
                self.filled.paragraphs.push(Paragraph {
                    is_apart: breaks == Breaks::Blank && !is_inside,
                    indent,
                    hanging: indent,
                    words: vec![word],
                });
            }
        }
        self.last = last;
    }

    /// Has the later lines of the last paragraph start where a new one would.
    fn hang(&mut self) {
        let indent = self.indent();
        if let Some(paragraph) = self.filled.paragraphs.last_mut() {
            paragraph.hanging = indent;
        }
    }
}
