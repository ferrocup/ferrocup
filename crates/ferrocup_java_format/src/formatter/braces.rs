//! How a statement is put in braces that are not in the file.

use std::ops::Range;

use ferrocup_java_syntax::SyntaxNode;

use super::{Breaks, EmptyLine, Formatter, Line};
use crate::document::IndentKind;
use crate::rewrites::{RewriteKind, braces};

impl<'t> Formatter<'t> {
    /// What is put in braces with a statement, or `None` when none are put around it.
    pub(crate) fn new_braces(&self, statement: SyntaxNode<'t>) -> Option<Range<u32>> {
        self.braces.around(statement)
    }

    /// Adds a statement in braces, on lines of its own between them.
    ///
    /// The layout is that of a block in the file with the same in it, so that a second run changes
    /// nothing. `is_kept_together` says whether the braces are on one line when nothing is in them.
    pub(crate) fn in_braces(
        &mut self,
        statement: SyntaxNode<'t>,
        tokens: Range<u32>,
        is_kept_together: bool,
    ) {
        let [open, close] = braces();
        self.pass_to(tokens.start);
        self.document()
            .start_rewrite(RewriteKind::Braces, tokens.clone());
        self.document.made(open);
        self.line = Line::Code;
        self.is_spaced = false;
        self.has_long_comment = false;
        self.follows_opening = false;
        let around = std::mem::replace(&mut self.braces_end, tokens.end);

        let first = statement.first_token();
        let is_empty = self.is_left_out(first.id().get());
        let has_text = !is_empty || self.has_comments_up_to(tokens.end);
        let is_documentation = self
            .peek_comment()
            .is_some_and(|comment| self.is_documentation(comment.token));
        // An escape after the comment can start a line, which is not in the block then. A `///` comment
        // is in it.
        let is_outside = !is_empty && !is_documentation;
        if is_outside {
            self.line_comment_after_opening(first.id().get());
        }
        self.start_indent(IndentKind::Block);
        if !is_empty {
            if is_outside {
                self.first_line_after_comment(first.id().get(), EmptyLine::Never);
            } else {
                self.first_line_before(first, EmptyLine::Never);
            }
            self.node(statement);
        } else if has_text {
            self.first_line_up_to(tokens.end, EmptyLine::Never);
        }
        self.pass_to(tokens.end);
        self.end();
        if has_text || !is_kept_together {
            self.owed = self.owed.min(Breaks::Line);
            self.hard_line();
        }

        self.document().made(close);
        self.document.end();
        self.braces_end = around;
        self.after_text(tokens.end);
        self.trailing_comments(statement.last_token().id());
    }
}
