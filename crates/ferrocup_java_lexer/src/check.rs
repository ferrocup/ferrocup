//! The check of what the lexer promises, for tests and fuzz targets.

use std::fmt;

use ferrocup_text::{Offset, SourceText, TextRange};

use crate::units::range;
use crate::{Lexed, TokenKind, units};

/// A promise of the lexer that a result breaks. It is always a mistake in Ferrocup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrokenPromise {
    /// This token does not start where the one before it ends, or the first not at the start.
    GapOrOverlap(TextRange),
    /// This token is empty and is not the end of the file.
    EmptyToken(TextRange),
    /// The end of the file is not one empty token at the length of the text, after all others.
    WrongEnd,
    /// This token ends inside a character or inside a Unicode escape.
    CutUnit(TextRange),
    /// This error starts before the one before it.
    ErrorOutOfOrder(TextRange),
    /// This error goes past the end of the text, or starts or ends inside a character.
    ErrorOutsideTheText(TextRange),
    /// No error starts in this error token.
    ErrorTokenWithoutError(TextRange),
}

impl fmt::Display for BrokenPromise {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GapOrOverlap(range) => {
                write!(
                    f,
                    "the token at {range} does not start where the last one ends"
                )
            }
            Self::EmptyToken(range) => write!(f, "the token at {range} is empty"),
            Self::WrongEnd => f.write_str("the tokens do not end with one end of the file"),
            Self::CutUnit(range) => {
                write!(
                    f,
                    "the token at {range} ends inside a character or an escape"
                )
            }
            Self::ErrorOutOfOrder(range) => write!(f, "the error at {range} is out of order"),
            Self::ErrorOutsideTheText(range) => {
                write!(f, "the error at {range} is not a range of the text")
            }
            Self::ErrorTokenWithoutError(range) => {
                write!(f, "the error token at {range} has no error")
            }
        }
    }
}

impl std::error::Error for BrokenPromise {}

/// Checks that `lexed` keeps what [`lex`](crate::lex) promises of any result for `text`.
///
/// # Errors
///
/// Gives the first promise that is broken.
pub fn check(text: &SourceText, lexed: &Lexed) -> Result<(), BrokenPromise> {
    let length = text.as_str().len();
    check_cover(length, lexed)?;
    let mut units = units(text, range(0, length))
        .into_iter()
        .flatten()
        .map(|unit| unit.range.end());
    for token in &lexed.tokens {
        let end = token.range.end();
        if !token.range.is_empty() && units.find(|&unit| unit >= end) != Some(end) {
            return Err(BrokenPromise::CutUnit(token.range));
        }
    }
    let mut last = Offset::default();
    for error in &lexed.errors {
        if error.range.start() < last {
            return Err(BrokenPromise::ErrorOutOfOrder(error.range));
        }
        last = error.range.start();
        if text.as_str().get(error.range.to_usize()).is_none() {
            return Err(BrokenPromise::ErrorOutsideTheText(error.range));
        }
    }
    let mut errors = lexed.errors.iter().map(|error| error.range.start());
    for token in &lexed.tokens {
        if token.kind == TokenKind::ErrorToken
            && errors
                .find(|&error| error >= token.range.start())
                .is_none_or(|error| error >= token.range.end())
        {
            return Err(BrokenPromise::ErrorTokenWithoutError(token.range));
        }
    }
    Ok(())
}

/// Checks that the tokens cover a text of `length` bytes, and that the end of the file is last.
fn check_cover(length: usize, lexed: &Lexed) -> Result<(), BrokenPromise> {
    let Some((eof, tokens)) = lexed.tokens.split_last() else {
        return Err(BrokenPromise::WrongEnd);
    };
    let mut end = Offset::default();
    for token in tokens {
        if token.kind == TokenKind::Eof {
            return Err(BrokenPromise::WrongEnd);
        }
        if token.range.start() != end {
            return Err(BrokenPromise::GapOrOverlap(token.range));
        }
        if token.range.is_empty() {
            return Err(BrokenPromise::EmptyToken(token.range));
        }
        end = token.range.end();
    }
    if eof.kind != TokenKind::Eof || eof.range != range(length, length) || end.to_usize() != length
    {
        return Err(BrokenPromise::WrongEnd);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LexError, LexErrorKind, Token};

    /// What the check says of tokens and errors at these offsets, for a text of an `é` and an escape.
    fn checked(
        tokens: &[(TokenKind, usize, usize)],
        errors: &[(usize, usize)],
    ) -> Result<(), BrokenPromise> {
        let text = SourceText::from_string(["é\\", "u0041"].concat()).unwrap();
        let lexed = Lexed {
            tokens: tokens
                .iter()
                .map(|&(kind, start, end)| Token {
                    kind,
                    range: range(start, end),
                })
                .collect(),
            errors: errors
                .iter()
                .map(|&(start, end)| LexError {
                    kind: LexErrorKind::UnexpectedCharacters,
                    range: range(start, end),
                })
                .collect(),
        };
        check(&text, &lexed)
    }

    #[test]
    fn each_broken_promise_is_found() {
        use BrokenPromise as Broken;
        use TokenKind::{Eof, ErrorToken, Identifier as Name};
        let end = (Eof, 8, 8);
        let good = [(Name, 0, 2), (ErrorToken, 2, 8), end];
        assert_eq!(checked(&good, &[(0, 8), (2, 8)]), Ok(()));

        for (tokens, broken) in [
            (&[][..], Broken::WrongEnd),
            (&[(Name, 0, 8)], Broken::WrongEnd),
            (&[(Name, 0, 2), end], Broken::WrongEnd),
            (&[(Name, 0, 8), (Eof, 2, 8)], Broken::WrongEnd),
            (&[(Name, 0, 8), end, end], Broken::WrongEnd),
            (&[(Name, 2, 8), end], Broken::GapOrOverlap(range(2, 8))),
            (
                &[(Name, 0, 2), (Name, 0, 8), end],
                Broken::GapOrOverlap(range(0, 8)),
            ),
            (
                &[(Name, 0, 0), (Name, 0, 8), end],
                Broken::EmptyToken(range(0, 0)),
            ),
            (
                &[(Name, 0, 1), (Name, 1, 8), end],
                Broken::CutUnit(range(0, 1)),
            ),
            (
                &[(Name, 0, 4), (Name, 4, 8), end],
                Broken::CutUnit(range(0, 4)),
            ),
        ] {
            assert_eq!(checked(tokens, &[]), Err(broken), "{tokens:?}");
        }
        for (errors, broken) in [
            (&[][..], Broken::ErrorTokenWithoutError(range(2, 8))),
            (&[(0, 8)], Broken::ErrorTokenWithoutError(range(2, 8))),
            (&[(2, 8), (0, 2)], Broken::ErrorOutOfOrder(range(0, 2))),
            (&[(2, 9)], Broken::ErrorOutsideTheText(range(2, 9))),
            (&[(1, 2)], Broken::ErrorOutsideTheText(range(1, 2))),
        ] {
            assert_eq!(checked(&good, errors), Err(broken), "{errors:?}");
        }
    }
}
