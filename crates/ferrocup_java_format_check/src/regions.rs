//! The parts of a file in which formatting is turned off, where nothing is allowed.

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::{SyntaxKind, SyntaxToken, SyntaxTree};
use ferrocup_text::TextRange;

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
