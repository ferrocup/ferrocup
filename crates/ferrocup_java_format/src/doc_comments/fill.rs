//! Filling a comment at a column.
//!
//! A line breaks only where the next word does not fit. That takes one pass, and a comment that was
//! filled so has the same words in the same paragraphs, so it is filled the same again.

use ferrocup_text::{SourceText, text_width};

use super::{TraditionalLayout, Word, WordText, slice};
use crate::tokens::trim_end;

/// The lines of a comment while it is filled.
#[derive(Debug, Default)]
pub(super) struct Lines {
    /// Each line after its star, with the space there, or after its `///`.
    pub(super) done: Vec<String>,
    line: String,
}

/// What the lines of filled words start with.
#[derive(Clone, Copy, Debug)]
pub(super) struct Starts<'a> {
    pub(super) first: &'a str,
    pub(super) later: &'a str,
    /// The later lines of a word that is copied as it stands in the comment.
    pub(super) copied: &'a str,
}

impl Lines {
    pub(super) fn end_line(&mut self) {
        let line = std::mem::take(&mut self.line);
        self.done.push(trim_end(&line).to_owned());
    }

    /// Adds words that are filled together, in `width` columns.
    pub(super) fn fill(
        &mut self,
        source: &SourceText,
        words: &[Word],
        starts: Starts<'_>,
        width: usize,
    ) {
        starts.first.clone_into(&mut self.line);
        let mut column = text_width(starts.first);
        let mut rest = words;
        let mut is_empty = true;
        while let Some(first) = rest.first() {
            // These stay on one line.
            let together = rest
                .iter()
                .skip(1)
                .take_while(|word| !word.glue.can_break());
            let count = 1 + together.count();
            let (unit, after) = rest.split_at_checked(count).unwrap_or((rest, &[]));
            rest = after;
            let space = if is_empty { 0 } else { first.glue.width() };
            if !is_empty && column + space + unit_width(source, unit) > width {
                self.end_line();
                starts.later.clone_into(&mut self.line);
                column = text_width(starts.later);
                is_empty = true;
            }
            for (index, word) in unit.iter().enumerate() {
                if word.glue.width() > 0 && !(is_empty && index == 0) {
                    self.line.push(' ');
                    column += 1;
                }
                column = self.word(source, word, starts, column);
            }
            is_empty = false;
        }
        self.end_line();
    }

    /// Writes a word. Gives the column after it.
    fn word(
        &mut self,
        source: &SourceText,
        word: &Word,
        starts: Starts<'_>,
        mut column: usize,
    ) -> usize {
        let (parts, start) = match &word.text {
            WordText::Marker(marker) => {
                self.line.push_str(marker);
                return column + text_width(marker);
            }
            WordText::Source(parts) => (parts, starts.copied),
            WordText::Moved(parts) => (parts, starts.later),
        };
        for (index, part) in parts.iter().enumerate() {
            let text = slice(source, part.clone());
            if index > 0 {
                self.end_line();
                column = text_width(start);
                self.line.push_str(start);
            }
            self.line.push_str(text);
            column += text_width(text);
        }
        column
    }
}

impl TraditionalLayout {
    /// The lines of the comment when it starts at `column`, each without the columns before the
    /// `/**` or the star. No line but one that has a single word, or copied text, is longer than
    /// `line_width`.
    pub(super) fn lines(&self, source: &SourceText, column: u64, line_width: u64) -> Vec<String> {
        // The star is one column further in than the slash.
        let width = usize::try_from(line_width.saturating_sub(column + 2)).unwrap_or(usize::MAX);
        let filled = self.filled(source, width);
        let mut lines = match filled.as_slice() {
            [] => return vec!["/** */".to_owned()],
            // The marks and the spaces beside the text take one column and three more.
            [only]
                if !self.has_tags
                    && only.starts_with(' ')
                    && !only.trim_start().starts_with('*')
                    && column + 2 + text_width(only) as u64 + 4 <= line_width =>
            {
                return vec![format!("/**{only} */")];
            }
            _ => vec!["/**".to_owned()],
        };
        lines.extend(filled.iter().map(|line| format!(" *{line}")));
        lines.push(" */".to_owned());
        lines
    }

    /// What stands after the star of each line, in `width` columns.
    fn filled(&self, source: &SourceText, width: usize) -> Vec<String> {
        let mut lines = Lines::default();
        for (index, paragraph) in self.paragraphs.iter().enumerate() {
            if index > 0 && paragraph.is_apart {
                lines.end_line();
            }
            let start = |indent: usize| " ".repeat(indent + 1);
            let starts = Starts {
                first: &start(paragraph.indent),
                later: &start(paragraph.hanging),
                copied: if self.has_margin { " " } else { "" },
            };
            lines.fill(source, &paragraph.words, starts, width);
        }
        lines.done
    }
}

/// The width of words that stay on one line, up to the first line break in one that is copied.
fn unit_width(source: &SourceText, unit: &[Word]) -> usize {
    let mut width = 0;
    for (index, word) in unit.iter().enumerate() {
        width += if index > 0 { word.glue.width() } else { 0 };
        match &word.text {
            WordText::Marker(marker) => width += text_width(marker),
            WordText::Source(parts) | WordText::Moved(parts) => {
                let first = parts.first().cloned().unwrap_or_default();
                let first = slice(source, first);
                if parts.len() > 1 {
                    return width + text_width(trim_end(first));
                }
                width += text_width(first);
            }
        }
    }
    width
}
