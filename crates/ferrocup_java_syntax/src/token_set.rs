//! A set of kinds of token.

use crate::SyntaxKind;

/// A set of kinds of token, the contextual keywords included. The kind of a node is never in one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TokenSet {
    // The generator allows at most 256 kinds of token. This is a bit for each.
    low: u128,
    high: u128,
}

impl TokenSet {
    /// The set of these kinds of token.
    pub const fn new(kinds: &[SyntaxKind]) -> Self {
        let mut set = Self { low: 0, high: 0 };
        let mut rest = kinds;
        while let Some((&kind, after)) = rest.split_first() {
            set = set.with(kind);
            rest = after;
        }
        set
    }

    /// This set and one more kind of token.
    #[must_use]
    pub const fn with(self, kind: SyntaxKind) -> Self {
        let (low, high) = Self::bit(kind);
        Self {
            low: self.low | low,
            high: self.high | high,
        }
    }

    /// Every kind that is in this set or in the other.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self {
            low: self.low | other.low,
            high: self.high | other.high,
        }
    }

    /// Whether a kind is in this set.
    pub const fn contains(self, kind: SyntaxKind) -> bool {
        let (low, high) = Self::bit(kind);
        self.low & low != 0 || self.high & high != 0
    }

    /// The bit of a kind, or no bit for the kind of a node.
    const fn bit(kind: SyntaxKind) -> (u128, u128) {
        let index = kind as u32;
        if index >= SyntaxKind::FIRST_NODE as u32 {
            (0, 0)
        } else if index < u128::BITS {
            (1 << index, 0)
        } else {
            (0, 1 << (index % u128::BITS))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_set_holds_the_kinds_of_token_it_is_made_of_and_no_other() {
        for &one in SyntaxKind::ALL {
            let set = TokenSet::new(&[one, SyntaxKind::Identifier]);
            let more = TokenSet::new(&[SyntaxKind::Identifier]).union(TokenSet::new(&[one]));
            assert_eq!(set, more);
            assert_eq!(set, TokenSet::new(&[SyntaxKind::Identifier]).with(one));
            for &kind in SyntaxKind::ALL {
                let expected = kind.is_token() && (kind == one || kind == SyntaxKind::Identifier);
                assert_eq!(set.contains(kind), expected, "{kind:?} in {set:?}");
            }
        }
    }
}
