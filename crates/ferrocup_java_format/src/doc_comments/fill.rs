//! Filling a comment at a column.
//!
//! A line breaks only where the next word does not fit. That takes one pass, and a comment that was
//! filled so has the same words in the same paragraphs, so it is filled the same again.

use ferrocup_text::{SourceText, text_width};

use super::{FilledComment, Word, WordText, slice};
use crate::tokens::trim_end;

/// The lines of a comment while it is filled.
#[derive(Debug, Default)]
struct Lines {
    /// Each line after its star, with the space there.
    done: Vec<String>,
    line: String,
}

impl Lines {
    fn end_line(&mut self) {
        let line = std::mem::take(&mut self.line);
        self.done.push(trim_end(&line).to_owned());
    }
}

impl FilledComment {
    /// The lines of the comment when it starts at `column`, each without the columns before the
    /// `/**` or the star. No line but one that has a single word, or copied text, is longer than
    /// `line_width`.
    pub(crate) fn lines(&self, source: &SourceText, column: u64, line_width: u64) -> Vec<String> {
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

    /// The text of the comment when it starts at `column`, with that many spaces before each later
    /// line.
    pub(super) fn text(&self, source: &SourceText, column: u64, line_width: u64) -> String {
        let indent = " ".repeat(usize::try_from(column).unwrap_or_default());
        let lines = self.lines(source, column, line_width);
        lines.join(&format!("\n{indent}"))
    }

    /// What stands after the star of each line, in `width` columns.
    fn filled(&self, source: &SourceText, width: usize) -> Vec<String> {
        let mut lines = Lines::default();
        for (index, paragraph) in self.paragraphs.iter().enumerate() {
            if index > 0 && paragraph.is_apart {
                lines.end_line();
            }
            let start = |indent: usize| " ".repeat(indent + 1);
            lines.line = start(paragraph.indent);
            let mut column = paragraph.indent + 1;
            let mut rest = paragraph.words.as_slice();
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
                    lines.end_line();
                    lines.line = start(paragraph.hanging);
                    column = paragraph.hanging + 1;
                    is_empty = true;
                }
                for (index, word) in unit.iter().enumerate() {
                    if word.glue.width() > 0 && !(is_empty && index == 0) {
                        lines.line.push(' ');
                        column += 1;
                    }
                    column = self.word(source, word, &mut lines, column);
                }
                is_empty = false;
            }
            lines.end_line();
        }
        lines.done
    }

    /// Writes a word. Gives the column after it.
    fn word(
        &self,
        source: &SourceText,
        word: &Word,
        lines: &mut Lines,
        mut column: usize,
    ) -> usize {
        let parts = match &word.text {
            WordText::Marker(marker) => {
                lines.line.push_str(marker);
                return column + text_width(marker);
            }
            WordText::Source(parts) => parts,
        };
        for (index, part) in parts.iter().enumerate() {
            let text = slice(source, part.clone());
            if index > 0 {
                lines.end_line();
                column = usize::from(self.has_margin);
                lines.line.push_str(if self.has_margin { " " } else { "" });
            }
            lines.line.push_str(text);
            column += text_width(text);
        }
        column
    }
}

/// The width of words that stay on one line, up to the first line break in one that is copied.
fn unit_width(source: &SourceText, unit: &[Word]) -> usize {
    let mut width = 0;
    for (index, word) in unit.iter().enumerate() {
        width += if index > 0 { word.glue.width() } else { 0 };
        match &word.text {
            WordText::Marker(marker) => width += text_width(marker),
            WordText::Source(parts) => {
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
