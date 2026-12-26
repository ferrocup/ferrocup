//! A tree as one list, for two of them to be compared.

use ferrocup_java_lexer::units;
use ferrocup_java_syntax::{SyntaxKind, SyntaxToken, SyntaxTree};
use ferrocup_text::TextRange;

/// A node, or a token that is no layout. A comment is a token.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Entry<'t> {
    kind: SyntaxKind,
    /// The text of a token. It is empty for a node.
    text: &'t str,
    /// How many of the entries after this one are inside the node.
    pub(crate) beneath: usize,
    pub(crate) range: TextRange,
}

impl Entry<'_> {
    /// Whether two entries are the same, whatever is inside them.
    pub(crate) fn is_like(&self, other: &Self) -> bool {
        self.kind == other.kind && self.text == other.text
    }
}

/// The nodes and the tokens of a tree in the order of the file, each node before what it holds.
pub(crate) fn entries(tree: &SyntaxTree) -> Vec<Entry<'_>> {
    let mut entries: Vec<Entry<'_>> = Vec::new();
    let mut nodes = tree.nodes().peekable();
    // The nodes that the token is in, each with the index of its entry and its last token.
    let mut open = Vec::new();
    for token in tree.tokens() {
        while let Some(node) = nodes.next_if(|node| node.first_token() == token) {
            open.push((entries.len(), node.last_token()));
            entries.push(Entry {
                kind: node.kind(),
                text: "",
                beneath: 0,
                range: node.range(),
            });
        }
        if !is_layout(token) {
            entries.push(Entry {
                kind: token.kind(),
                text: text(token),
                beneath: 0,
                range: token.range(),
            });
        }
        while let Some((node, _)) = open.pop_if(|(_, last)| *last == token) {
            let beneath = entries.len() - node - 1;
            if let Some(entry) = entries.get_mut(node) {
                entry.beneath = beneath;
            }
        }
    }
    entries
}

/// Whether a token is whitespace that a layout may change.
///
/// Whitespace that is written as a Unicode escape is none, but for two kinds of it. A line
/// terminator that is half a byte of the file is written out, as `docs/design/lexer.md` says. And
/// the control character SUB, or Ctrl-Z, is ignored at the end of a file, however it is written
/// (JLS 3.5).
fn is_layout(token: SyntaxToken<'_>) -> bool {
    match token.kind() {
        SyntaxKind::Whitespace => !token.text().contains('\\') || is_end_mark(token),
        SyntaxKind::LineTerminator => token.text().contains(['\r', '\n']),
        _ => false,
    }
}

/// Whether a token is the SUB that ends the file.
fn is_end_mark(token: SyntaxToken<'_>) -> bool {
    let is_last = token
        .next()
        .is_some_and(|next| next.kind() == SyntaxKind::Eof);
    is_last
        && units(token.tree().text(), token.range())
            .is_some_and(|mut units| units.all(|unit| unit.is('\u{1A}')))
}

/// The text of a token that is compared.
fn text(token: SyntaxToken<'_>) -> &str {
    match token.kind() {
        // The spaces beside an escaped one are in the same token, and are layout.
        SyntaxKind::Whitespace => token.text().trim_matches([' ', '\t', '\u{C}']),
        _ => token.text(),
    }
}
