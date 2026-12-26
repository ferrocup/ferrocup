//! The parts of a file in which formatting is turned off, where nothing is allowed.

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::{SyntaxKind, SyntaxTree};
use ferrocup_text::TextRange;

/// Whether some of `range` is between a comment that turns formatting off and the next that turns it
/// on, or holds such a comment. `docs/design/format-style.md` says which comments do.
pub(crate) fn touches_region(
    tree: &SyntaxTree,
    range: TextRange,
    settings: &FormatterSettings,
) -> bool {
    let mut is_off = false;
    for token in tree.tokens() {
        if token.range().start() >= range.end() {
            break;
        }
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
        let is_marker = |marker: &String| content == Some(marker.as_str());
        let is_in_range = token.range().end() > range.start();
        if is_in_range
            && (is_off || is_marker(&settings.off_marker) || is_marker(&settings.on_marker))
        {
            return true;
        }
        is_off = if is_off {
            !is_marker(&settings.on_marker)
        } else {
            is_marker(&settings.off_marker)
        };
    }
    false
}
