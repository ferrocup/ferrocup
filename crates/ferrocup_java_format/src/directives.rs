//! The order of a module's directives. `docs/design/format-style.md` has it, under "Rewrites the guide
//! asks for".

use std::ops::Range;

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::{SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree, TokenId};

use crate::doc_lines::DocLines;
use crate::imports::comments_on_line;
use crate::regions::{Regions, is_marker};
use crate::removals::Removals;
use crate::tokens::{Role, is_comment, is_doc_block, role};

/// The directives of a module, when they are put in another order.
#[derive(Debug)]
pub(crate) struct DirectiveSection<'t> {
    /// The tokens from the first directive, or a comment that goes with it, to the last.
    pub(crate) tokens: Range<u32>,
    /// The directives, in the order that they get.
    pub(crate) directives: Vec<PlacedDirective<'t>>,
}

/// A directive with the comments that go with it.
#[derive(Debug)]
pub(crate) struct PlacedDirective<'t> {
    pub(crate) node: SyntaxNode<'t>,
    /// Its tokens and those of the comments that go with it.
    pub(crate) tokens: Range<u32>,
}

impl PlacedDirective<'_> {
    /// Whether a comment that goes with the directive is before it.
    pub(crate) fn has_comment_before(&self) -> bool {
        self.tokens.start < self.node.first_token().id().get()
    }
}

impl<'t> DirectiveSection<'t> {
    /// Plans the order of the directives in the body of a module. It is `None` when they stay as
    /// they are.
    pub(crate) fn plan(
        body: SyntaxNode<'t>,
        settings: &FormatterSettings,
        regions: &Regions,
        doc_lines: &DocLines,
    ) -> Option<Self> {
        let mut nodes = body.children().peekable();
        let first = *nodes.peek()?;
        if !settings.sort_module_directives {
            return None;
        }
        let tree = body.tree();
        // One that starts with a further `*` is laid out as any block comment is.
        let is_documentation = |token: SyntaxToken<'_>| {
            is_doc_block(token.kind(), token.text()) || doc_lines.documents(token)
        };
        let mut start = section_start(body, first, is_documentation);
        let mut directives: Vec<_> = nodes
            .map(|node| {
                let after = node.last_token().id().get().saturating_add(1);
                let end = comments_on_line(tree, &Removals::default(), after, is_documentation);
                // A comment before a directive goes with it, also across an empty line.
                let first = (start..after).find(|&index| role(tree, index) == Role::Text);
                let tokens = first.unwrap_or(start)..end;
                start = end;
                PlacedDirective { node, tokens }
            })
            .collect();
        if directives.is_sorted_by_key(|directive| place(directive.node.kind())) {
            return None;
        }
        let tokens = directives.first()?.tokens.start..directives.last()?.tokens.end;
        if regions.touch(&tokens) || !can_change(body, tokens.clone(), settings) {
            return None;
        }
        directives.sort_by_key(|directive| place(directive.node.kind()));
        Some(Self { tokens, directives })
    }
}

/// The place of a kind of directive in the guide's order (section 3.5.1).
const fn place(kind: SyntaxKind) -> u8 {
    match kind {
        SyntaxKind::RequiresDirective => 0,
        SyntaxKind::ExportsDirective => 1,
        SyntaxKind::OpensDirective => 2,
        SyntaxKind::UsesDirective => 3,
        _ => 4,
    }
}

/// Whether the directives may be put in another order. They are left as written when a comment that
/// turns formatting off or on is among them, and when whitespace that is written as a Unicode escape
/// is in the body, because each is kept and goes with no directive.
fn can_change(body: SyntaxNode<'_>, section: Range<u32>, settings: &FormatterSettings) -> bool {
    let tree = body.tree();
    let token = |index| tree.token(TokenId::new(index));
    let mut tokens = section.filter_map(token);
    let mut all = body.first_token().id().get()..body.last_token().id().get();
    !tokens.any(|token| is_marker(token, settings))
        && !all.any(|index| role(tree, index) == Role::Escaped)
}

/// The index from which on the comments before the first directive go with it.
///
/// A comment on the line of the `{` does not, and neither does one that has an empty line after it. A
/// documentation comment always does, because the layout takes the empty line after it out.
fn section_start(
    body: SyntaxNode<'_>,
    directive: SyntaxNode<'_>,
    is_documentation: impl Fn(SyntaxToken<'_>) -> bool + Copy,
) -> u32 {
    let tree: &SyntaxTree = body.tree();
    let after_brace = body.first_token().id().get().saturating_add(1);
    let floor = comments_on_line(tree, &Removals::default(), after_brace, is_documentation);
    let mut start = directive.first_token().id().get();
    let mut breaks = 0;
    for index in (floor..start).rev() {
        let Some(token) = tree.token(TokenId::new(index)) else {
            continue;
        };
        match token.kind() {
            SyntaxKind::LineTerminator => breaks += 1,
            kind if is_comment(kind) => {
                if breaks > 1 && !is_documentation(token) {
                    break;
                }
                start = index;
                breaks = 0;
            }
            _ => {}
        }
    }
    start
}
