//! The count of the tokens that a document holds.
//!
//! Every token of the file has to be added once, in its order, but for what a rewrite is there to do
//! with the tokens it replaces.

use std::ops::Range;

use ferrocup_java_syntax::SyntaxKind;

use crate::error::InternalError;
use crate::parts::Parts;
use crate::rewrites::{MadeText, RewriteKind, is_modifier};
use crate::tokens::{Role, Tokens, is_comment, is_later_part, role};

/// The tokens that the file or a rewrite covers, and which of them were added.
#[derive(Debug)]
struct Frame {
    /// The rewrite, or `None` for the file itself.
    kind: Option<RewriteKind>,
    tokens: Range<u32>,
    added: Added,
    /// How many pieces of text were made.
    made: u32,
}

/// Which tokens of a frame were added.
#[derive(Debug)]
enum Added {
    /// All that are before this one, or were left out as the rewrite asks.
    InOrder { next: u32 },
    /// The tokens of a run of modifiers.
    Modifiers {
        /// For each token of the frame that is still to be added, its place: how many modifiers and
        /// comments are before it in the file.
        places: Vec<Option<u32>>,
        /// How many modifiers and comments were added.
        count: u32,
        /// The last token that was added.
        last: Option<u32>,
    },
    /// The tokens of whole declarations, in any order of those.
    Parts(Parts),
}

/// The count.
#[derive(Debug)]
pub(crate) struct Count<'t, T: ?Sized> {
    tokens: &'t T,
    file: Frame,
    /// The rewrites that are open, the innermost last.
    rewrites: Vec<Frame>,
    /// The first mistake.
    mistake: Option<InternalError>,
}

impl<'t, T: Tokens + ?Sized> Count<'t, T> {
    pub(crate) fn new(tokens: &'t T) -> Self {
        Self {
            tokens,
            file: Frame {
                kind: None,
                tokens: 0..tokens.count(),
                added: Added::InOrder { next: 0 },
                made: 0,
            },
            rewrites: Vec::new(),
            mistake: None,
        }
    }

    /// Notes a mistake. The first one is kept.
    pub(crate) fn mistake(&mut self, mistake: InternalError) {
        self.mistake.get_or_insert(mistake);
    }

    /// Notes the mistake of a result, if it is one.
    fn note(&mut self, result: Result<(), InternalError>) {
        if let Err(mistake) = result {
            self.mistake(mistake);
        }
    }

    /// Adds one token.
    pub(crate) fn add_token(&mut self, token: u32) {
        if role(self.tokens, token) == Role::Layout {
            return self.mistake(InternalError::TokenOutOfPlace { token });
        }
        let frame = self.rewrites.last_mut().unwrap_or(&mut self.file);
        let result = frame.add(self.tokens, token..token.saturating_add(1));
        self.note(result);
    }

    /// Adds the tokens of a range, which starts and ends with text. Returns whether it does.
    pub(crate) fn add_range(&mut self, range: Range<u32>) -> bool {
        let last = range.end.checked_sub(1).filter(|_| !range.is_empty());
        let is_text = |token| role(self.tokens, token) == Role::Text;
        if !is_text(range.start) || !last.is_some_and(is_text) {
            let token = range.start;
            self.mistake(InternalError::TokenOutOfPlace { token });
            return false;
        }
        let frame = self.rewrites.last_mut().unwrap_or(&mut self.file);
        let result = frame.add(self.tokens, range);
        self.note(result);
        true
    }

    /// Adds text that is not in the file. Returns the last token of the rewrite that makes it.
    pub(crate) fn add_made(&mut self, text: &MadeText) -> Option<u32> {
        let frame = self.rewrites.last_mut();
        let place = frame.and_then(|frame| Some((frame.kind?, frame)));
        let Some((kind, frame)) = place.filter(|(kind, frame)| {
            let is_laid_out = matches!(
                kind,
                RewriteKind::DocComment | RewriteKind::Strings | RewriteKind::TextBlock
            );
            frame.made < kind.makes() && !is_laid_out
        }) else {
            self.mistake(InternalError::MadeTextOutOfPlace);
            return None;
        };
        let last = frame.tokens.end.checked_sub(1);
        let brace = if frame.made == 0 { "{" } else { "}" };
        frame.made += 1;
        if kind == RewriteKind::Braces && text.as_str() != brace {
            self.mistake(InternalError::MadeTextOutOfPlace);
        }
        last
    }

    /// Adds text that the printer lays out, as a rewrite of this kind makes it. Returns the last token of
    /// its rewrite, if it may be there.
    pub(crate) fn add_filled(&mut self, kind: RewriteKind) -> Option<u32> {
        let frame = self.rewrites.last_mut();
        let frame = frame.filter(|frame| frame.kind == Some(kind));
        let Some(frame) = frame.filter(|frame| frame.made == 0) else {
            self.mistake(InternalError::MadeTextOutOfPlace);
            return None;
        };
        frame.made = 1;
        frame.tokens.end.checked_sub(1)
    }

    /// Starts a rewrite of the tokens of a range. To what is around it, they are all added.
    pub(crate) fn start_rewrite(&mut self, kind: RewriteKind, range: Range<u32>) {
        // Modifiers hold no rewrite but that of a comment, so each token is marked by one run at most.
        let around = self.rewrites.last().and_then(|frame| frame.kind);
        let is_right_there = around != Some(RewriteKind::Modifiers) || kind.is_of_comment();
        let mut tokens = range.start..range.start;
        if self.add_range(range.clone()) {
            if is_right_there && kind.is_of(self.tokens, &range) {
                tokens = range;
            } else {
                self.mistake(InternalError::RewriteOutOfPlace);
            }
        }
        self.rewrites.push(Frame {
            kind: Some(kind),
            added: match kind {
                RewriteKind::Modifiers => Added::Modifiers {
                    places: places(self.tokens, tokens.clone()),
                    count: 0,
                    last: None,
                },
                RewriteKind::Imports | RewriteKind::Directives => {
                    Added::Parts(Parts::new(tokens.clone()))
                }
                _ => Added::InOrder { next: tokens.start },
            },
            tokens,
            made: 0,
        });
    }

    /// Ends the innermost rewrite.
    pub(crate) fn end_rewrite(&mut self) {
        match self.rewrites.pop() {
            Some(frame) => {
                let result = frame.finish(self.tokens);
                self.note(result);
            }
            None => self.mistake(InternalError::Unbalanced),
        }
    }

    /// Ends the count, and gives the first mistake if there was one.
    pub(crate) fn finish(mut self) -> Result<(), InternalError> {
        let result = self.file.finish(self.tokens);
        self.note(result);
        self.mistake.map_or(Ok(()), Err)
    }
}

impl Frame {
    /// Adds the tokens of a range that is not empty.
    fn add(
        &mut self,
        tokens: &(impl Tokens + ?Sized),
        range: Range<u32>,
    ) -> Result<(), InternalError> {
        let out_of_place = |token| Err(InternalError::TokenOutOfPlace { token });
        if range.start < self.tokens.start || range.end > self.tokens.end {
            return out_of_place(range.start);
        }
        // Between the two braces, but for a comment or an escape.
        if self.kind == Some(RewriteKind::Braces)
            && self.made != 1
            && !(range.len() == 1 && is_nothing(tokens, range.start))
        {
            return out_of_place(range.start);
        }
        match &mut self.added {
            Added::InOrder { next } => {
                if range.start < *next {
                    return out_of_place(range.start);
                }
                let skipped = *next..range.start;
                *next = range.end;
                self.left_out(tokens, skipped)?;
                // A rewrite that is there to remove a token cannot hold it.
                let removes = |kind| self.kind.is_some_and(|rewrite| rewrite.removes(kind));
                if self.kind.is_some_and(|kind| kind != RewriteKind::Braces)
                    && let Some(token) = range
                        .into_iter()
                        .find(|&token| tokens.kind(token).is_some_and(removes))
                {
                    return out_of_place(token);
                }
                Ok(())
            }
            Added::Modifiers {
                places,
                count,
                last,
            } => {
                for token in range {
                    #[cfg(test)]
                    crate::work::add(1);
                    let Some(kind) = tokens
                        .kind(token)
                        .filter(|_| role(tokens, token) != Role::Layout)
                    else {
                        continue;
                    };
                    let index = (token - self.tokens.start) as usize;
                    let place = places.get_mut(index).and_then(Option::take);
                    // The parts of a `non-sealed` stay together.
                    let is_part = is_later_part(tokens, token);
                    let expected = last.map(|last| last.saturating_add(1));
                    let is_torn = if is_part {
                        expected != Some(token)
                    } else {
                        expected.is_some_and(|expected| is_later_part(tokens, expected))
                    };
                    // A comment, or whitespace that is an escape, keeps its place.
                    let is_moved = !is_modifier(kind) && place != Some(*count);
                    if place.is_none() || is_torn || is_moved {
                        return out_of_place(token);
                    }
                    *count += u32::from(!is_part);
                    *last = Some(token);
                }
                Ok(())
            }
            Added::Parts(parts) => parts.add(tokens, range),
        }
    }

    /// Checks the tokens that were never added, and that all the text was made.
    fn finish(&self, tokens: &(impl Tokens + ?Sized)) -> Result<(), InternalError> {
        match &self.added {
            Added::InOrder { next } => self.left_out(tokens, *next..self.tokens.end)?,
            Added::Modifiers { places, .. } => {
                let mut missing = self.tokens.clone().zip(places);
                if let Some((token, _)) = missing.find(|(_, place)| place.is_some()) {
                    return Err(InternalError::TokenMissing { token });
                }
            }
            Added::Parts(parts) => parts.finish(tokens)?,
        }
        if self.kind.is_some_and(|kind| self.made != kind.makes()) {
            return Err(InternalError::MadeTextMissing);
        }
        Ok(())
    }

    /// Checks that each token of a range is one to leave out.
    fn left_out(
        &self,
        tokens: &(impl Tokens + ?Sized),
        range: Range<u32>,
    ) -> Result<(), InternalError> {
        for token in range {
            #[cfg(test)]
            crate::work::add(1);
            let is_left_out = role(tokens, token) == Role::Layout
                || self.is_empty_statement(tokens, token)
                || tokens
                    .kind(token)
                    .is_some_and(|kind| self.kind.is_some_and(|rewrite| rewrite.removes(kind)));
            if !is_left_out {
                return Err(InternalError::TokenMissing { token });
            }
        }
        Ok(())
    }

    /// Whether a token is the semicolon of a statement that is nothing else, and is put in braces.
    /// The two braces are then an empty block in its place. Others can be after it, before a comment that
    /// goes into the braces, and each of them is a rewrite of its own.
    fn is_empty_statement(&self, tokens: &(impl Tokens + ?Sized), token: u32) -> bool {
        self.kind == Some(RewriteKind::Braces)
            && tokens.kind(token) == Some(SyntaxKind::Semi)
            && (self.tokens.start..token).all(|token| is_nothing(tokens, token))
            && (token.saturating_add(1)..self.tokens.end).all(|token| {
                is_nothing(tokens, token) || tokens.kind(token) == Some(SyntaxKind::Semi)
            })
    }
}

/// The place of each token of a run of modifiers: how many modifiers and comments are before it.
/// Whitespace that is an escape has one, and layout has none. The parts of a `non-sealed` share one.
fn places(tokens: &(impl Tokens + ?Sized), range: Range<u32>) -> Vec<Option<u32>> {
    let mut next = 0;
    let start = range.start;
    range
        .map(|token| {
            if role(tokens, token) == Role::Layout {
                return None;
            }
            if token > start && is_later_part(tokens, token) {
                return Some(next - 1);
            }
            next += 1;
            Some(next - 1)
        })
        .collect()
}

/// Whether a token is nothing of a statement: a comment or whitespace.
fn is_nothing(tokens: &(impl Tokens + ?Sized), token: u32) -> bool {
    role(tokens, token) != Role::Text || tokens.kind(token).is_some_and(is_comment)
}
