//! The order of keyword modifiers. `docs/design/format-style.md` has it, under "Reordering
//! modifiers".

use std::ops::Range;

use ferrocup_java_syntax::{SyntaxKind, SyntaxToken};

/// The order of the modifiers of a declaration, and of those of a `requires` (section 4.8.7 of the
/// Google Java Style Guide).
const ORDER: [SyntaxKind; 15] = [
    SyntaxKind::PublicKw,
    SyntaxKind::ProtectedKw,
    SyntaxKind::PrivateKw,
    SyntaxKind::AbstractKw,
    SyntaxKind::DefaultKw,
    // Only a `requires` has one, and then nothing but this and a `static`.
    SyntaxKind::TransitiveKw,
    SyntaxKind::StaticKw,
    SyntaxKind::FinalKw,
    SyntaxKind::SealedKw,
    SyntaxKind::NonSealedKw,
    SyntaxKind::TransientKw,
    SyntaxKind::VolatileKw,
    SyntaxKind::SynchronizedKw,
    SyntaxKind::NativeKw,
    SyntaxKind::StrictfpKw,
];

/// A modifier: the indexes of its tokens, which are three for a `non-sealed`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Modifier {
    place: usize,
    pub(crate) tokens: Range<u32>,
}

/// The modifiers that some keywords next to each other are.
pub(crate) fn of_keywords(keywords: &[SyntaxToken<'_>]) -> Vec<Modifier> {
    let mut modifiers: Vec<Modifier> = Vec::new();
    for keyword in keywords {
        let index = keyword.id().get();
        let after = index.saturating_add(1);
        let place = ORDER.iter().position(|&kind| kind == keyword.kind());
        let place = place.unwrap_or(ORDER.len());
        let non_sealed = modifiers.last_mut().filter(|last| {
            // Nothing is between its three tokens, which a second one would have.
            keyword.kind() == SyntaxKind::NonSealedKw
                && last.place == place
                && last.tokens.end == index
        });
        match non_sealed {
            Some(modifier) => modifier.tokens.end = after,
            None => modifiers.push(Modifier {
                place,
                tokens: index..after,
            }),
        }
    }
    modifiers
}

/// Some modifiers in the style's order, or `None` when they are in it.
pub(crate) fn in_order(modifiers: &[Modifier]) -> Option<Vec<Modifier>> {
    let is_in_order = modifiers.is_sorted_by_key(|modifier| modifier.place);
    (!is_in_order).then(|| {
        let mut ordered = modifiers.to_vec();
        ordered.sort_by_key(|modifier| modifier.place);
        ordered
    })
}
