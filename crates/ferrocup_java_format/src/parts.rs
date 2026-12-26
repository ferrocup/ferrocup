//! The count of the tokens of a rewrite that puts whole declarations in another order.

use std::ops::Range;

use ferrocup_java_syntax::SyntaxKind;

use crate::error::InternalError;
use crate::rewrites::code;
use crate::tokens::{Role, Tokens, role};

/// Which tokens of some declarations were added. Each of the declarations ends in a `;`, and has no
/// other in it.
///
/// Each token has to be added once. After a token comes the next of the file, or the first of a
/// declaration or of a comment before one, once a declaration is at its end.
#[derive(Debug)]
pub(crate) struct Parts {
    tokens: Range<u32>,
    /// For each of the tokens, whether it was added.
    added: Vec<bool>,
    /// The token after the last that was added.
    next: u32,
}

impl Parts {
    pub(crate) fn new(tokens: Range<u32>) -> Self {
        Self {
            added: vec![false; tokens.len()],
            next: tokens.start,
            tokens,
        }
    }

    /// Adds the tokens of a range that is not empty and is one of these.
    pub(crate) fn add(
        &mut self,
        tokens: &(impl Tokens + ?Sized),
        range: Range<u32>,
    ) -> Result<(), InternalError> {
        for token in range {
            #[cfg(test)]
            crate::work::add(1);
            if role(tokens, token) == Role::Layout {
                continue;
            }
            let is_next = self.next <= token
                && (self.next..token).all(|before| role(tokens, before) == Role::Layout);
            let is_whole = is_next || [self.next, token].iter().all(|&at| self.is_cut(tokens, at));
            let index = token.checked_sub(self.tokens.start);
            let added = index.and_then(|index| self.added.get_mut(index as usize));
            let Some(added) = added.filter(|added| is_whole && !**added) else {
                return Err(InternalError::TokenOutOfPlace { token });
            };
            *added = true;
            self.next = token.saturating_add(1);
        }
        Ok(())
    }

    /// Checks that every token was added.
    pub(crate) fn finish(&self, tokens: &(impl Tokens + ?Sized)) -> Result<(), InternalError> {
        let mut missing = self.tokens.clone().zip(&self.added);
        match missing.find(|&(token, added)| !added && role(tokens, token) != Role::Layout) {
            Some((token, _)) => Err(InternalError::TokenMissing { token }),
            None => Ok(()),
        }
    }

    /// Whether no declaration is on both sides of the start of the token at `index`.
    fn is_cut(&self, tokens: &(impl Tokens + ?Sized), index: u32) -> bool {
        let before = (self.tokens.start..index).rev();
        let last = before.into_iter().find_map(|token| {
            #[cfg(test)]
            crate::work::add(1);
            code(tokens, token)
        });
        last.is_none_or(|kind| kind == SyntaxKind::Semi)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::Lexed;

    /// What the count says of some ranges of the tokens of a text, added in this order.
    fn counted(text: &str, ranges: &[Range<u32>]) -> Result<(), InternalError> {
        let tokens = Lexed::new(text);
        let end = ranges.iter().map(|range| range.end).max().unwrap_or(0);
        let mut parts = Parts::new(0..end);
        for range in ranges {
            parts.add(&tokens, range.clone())?;
        }
        parts.finish(&tokens)
    }

    #[test]
    fn whole_declarations_go_in_any_order_with_the_comments_beside_them() {
        // Each `import a;` is four tokens, and so is ` /*c*/ /*d*/`.
        for ranges in [
            &[0..6, 6..12][..],
            &[8..12, 4..8, 0..4],
            &[4..6, 8..12, 6..8, 0..4],
            &[8..12, 0..2, 2..8],
        ] {
            assert_eq!(counted("import a; /*c*/ /*d*/import b;", ranges), Ok(()));
        }
    }

    #[test]
    fn a_token_that_is_missing_doubled_or_out_of_its_declaration_is_wrong() {
        let out_of_place = |token| Err(InternalError::TokenOutOfPlace { token });
        for (ranges, result) in [
            (
                &[4..8, 0..3][..],
                Err(InternalError::TokenMissing { token: 3 }),
            ),
            (&[4..8, 0..4, 4..8], out_of_place(4)),
            (&[4..5, 0..4, 5..8], out_of_place(0)),
            (&[2..4, 0..1, 4..8], out_of_place(2)),
            (&[0..1, 4..8, 1..4], out_of_place(4)),
        ] {
            assert_eq!(counted("import a;import b;", ranges), result, "{ranges:?}");
        }
    }
}
