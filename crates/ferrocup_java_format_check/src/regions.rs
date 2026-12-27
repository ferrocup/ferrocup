//! The parts of a file in which formatting is turned off, where nothing is allowed.

use ferrocup_config::{FormatterSettings, LineEnding};
use ferrocup_java_lexer::units;
use ferrocup_java_syntax::{SyntaxKind, SyntaxToken, SyntaxTree};
use ferrocup_text::TextRange;

/// Gives the first region of the file that is not written the same in the result, with the one there.
///
/// Only the line endings may differ, and one space between a carriage return and a line feed that would
/// be one line terminator without it. The whitespace at the end of a file belongs to a region that goes
/// up to there.
pub(crate) fn changed(
    before: &SyntaxTree,
    after: &SyntaxTree,
    settings: &FormatterSettings,
) -> Option<(TextRange, TextRange)> {
    let ending = settings.line_ending;
    let [before_ranges, after_ranges] = [before, after].map(|tree| ranges(tree, settings));
    before_ranges
        .into_iter()
        .zip(after_ranges)
        .find(|&(one, other)| written(before, one, ending) != written(after, other, ending))
}

/// The regions of a file.
fn ranges(tree: &SyntaxTree, settings: &FormatterSettings) -> Vec<TextRange> {
    let mut regions = Regions::new(settings);
    let mut ranges = Vec::new();
    let mut region: Option<TextRange> = None;
    for token in tree.tokens() {
        if regions.pass(token) {
            let start = region.map_or(token.range().start(), TextRange::start);
            region = TextRange::new(start, token.range().end());
        }
        if !regions.is_off {
            ranges.extend(region.take());
        }
    }
    ranges.extend(region);
    ranges
}

/// The text of a region with each line ending made a line feed, and without a space that parts a line feed
/// that is written as `ending` from an escaped carriage return before it, or an escaped line feed from a
/// carriage return that is (JLS 3.4).
///
/// A line terminator that is written only as Unicode escapes is text of its line.
fn written(tree: &SyntaxTree, region: TextRange, ending: LineEnding) -> String {
    let source = tree.text();
    let mut text = String::new();
    let mut units = units(source, region).into_iter().flatten().peekable();
    // The length of the text up to a line ending, and up to an escaped carriage return.
    let (mut after_ending, mut after_return) = (None, None);
    while let Some(unit) = units.next() {
        let mut range = unit.range;
        if unit.is('\r')
            && let Some(second) = units.next_if(|second| second.is('\n'))
        {
            range = TextRange::new(range.start(), second.range.end()).unwrap_or(range);
        }
        let written = source.as_str().get(range.to_usize()).unwrap_or_default();
        let is_ending = written.contains(['\r', '\n']);
        let could_meet = if is_ending && ending == LineEnding::Lf {
            after_return
        } else if !is_ending && unit.is('\n') && ending == LineEnding::Cr {
            after_ending
        } else {
            None
        };
        if let Some(end) = could_meet
            && text.get(end..) == Some(" ")
        {
            text.truncate(end);
        }
        text.push_str(if is_ending { "\n" } else { written });
        if is_ending {
            after_ending = Some(text.len());
        } else if unit.is('\r') && range == unit.range {
            after_return = Some(text.len());
        }
    }
    text
}

/// Whether some of `range` is between a comment that turns formatting off and the next that turns it
/// on, or holds such a comment. `docs/design/format-style.md` says which comments do.
pub(crate) fn touches_region(
    tree: &SyntaxTree,
    range: TextRange,
    settings: &FormatterSettings,
) -> bool {
    let mut regions = Regions::new(settings);
    for token in tree.tokens() {
        if token.range().start() >= range.end() {
            break;
        }
        let is_off = regions.pass(token) || regions.turns(token) != [false; 2];
        if is_off && token.range().end() > range.start() {
            return true;
        }
    }
    false
}

/// A walk of a file's tokens that knows whether formatting is turned off.
#[derive(Debug)]
pub(crate) struct Regions<'s> {
    settings: &'s FormatterSettings,
    is_off: bool,
}

impl<'s> Regions<'s> {
    pub(crate) const fn new(settings: &'s FormatterSettings) -> Self {
        Self {
            settings,
            is_off: false,
        }
    }

    /// Passes the next token, and says whether formatting is off there. It is at a comment that turns
    /// it off, and at the one that turns it on again.
    pub(crate) fn pass(&mut self, token: SyntaxToken<'_>) -> bool {
        let [turns_off, turns_on] = self.turns(token);
        let is_off = self.is_off || turns_off;
        self.is_off = if self.is_off { !turns_on } else { turns_off };
        is_off
    }

    /// Whether a token is a comment that turns formatting off, and whether it is one that turns it on.
    fn turns(&self, token: SyntaxToken<'_>) -> [bool; 2] {
        let content = match token.kind() {
            SyntaxKind::LineComment => token.text().get(2..),
            SyntaxKind::BlockComment => {
                let text = token.text();
                text.get(2..text.len().saturating_sub(2))
            }
            _ => None,
        };
        let content = content
            .filter(|content| !content.contains(['\n', '\r']))
            .map(str::trim);
        let markers = [&self.settings.off_marker, &self.settings.on_marker];
        markers.map(|marker| content == Some(marker.as_str()))
    }
}
