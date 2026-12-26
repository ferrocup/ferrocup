//! What the rewrite of a run of modifiers does with its keywords and the comments among them.

use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken, TokenId};

use super::Formatter;
use crate::modifiers::{Modifier, in_order, of_keywords};
use crate::rewrites::{RewriteKind, is_modifier};

impl<'t> Formatter<'t> {
    /// Adds keyword modifiers that are next to each other but for comments, with a space between each
    /// two. They get the style's order, and the comments among them keep their places.
    pub(crate) fn keywords(&mut self, keywords: &[SyntaxToken<'t>]) {
        let modifiers = of_keywords(keywords);
        let ordered = in_order(&modifiers).filter(|_| self.can_reorder(keywords));
        if let Some(ordered) = ordered {
            return self.reordered_modifiers(&modifiers, &ordered);
        }
        for (index, &keyword) in keywords.iter().enumerate() {
            if index > 0 && !self.is_later_part(keyword) {
                self.space();
            }
            self.token(keyword);
        }
    }

    /// Whether the modifiers may get another order: no region touches the list that they are in, and
    /// javac's parser takes any order of them.
    fn can_reorder(&self, keywords: &[SyntaxToken<'t>]) -> bool {
        let [Some(first), Some(last)] = [keywords.first(), keywords.last()] else {
            return false;
        };
        let parent = first.parent();
        let is_list = parent.kind() == SyntaxKind::Modifiers;
        let (first, last) = if is_list {
            (parent.first_token(), parent.last_token())
        } else {
            (*first, *last)
        };
        let tokens = first.id().get()..last.id().get().saturating_add(1);
        self.settings.reorder_modifiers
            && !self.regions.touch(&tokens)
            && (!is_list || is_any_order_read(parent))
    }

    /// Adds modifiers in another order: each of `ordered` in the place of the one of `written`.
    fn reordered_modifiers(&mut self, written: &[Modifier], ordered: &[Modifier]) {
        let [Some(first), Some(last)] = [written.first(), written.last()] else {
            return;
        };
        let (start, end) = (first.tokens.start, last.tokens.end);
        self.pass_to(start);
        self.document()
            .start_rewrite(RewriteKind::Modifiers, start..end);
        for (place, modifier) in written.iter().zip(ordered) {
            if place.tokens.start > start {
                self.space();
            }
            self.pass_to(place.tokens.start);
            self.document();
            for token in modifier.tokens.clone() {
                self.document.token(token);
            }
            let after = place.tokens.end;
            if after == end {
                // A comment after the last is none of the run.
                self.document.end();
            }
            self.after_text(after);
            self.trailing_comments(TokenId::new(after.saturating_sub(1)));
        }
    }
}

/// Whether the parser of javac reads the modifiers of a declaration in each order.
///
/// It does so where the declaration can have all of them. It takes `sealed` for a name but before what
/// a class can have (JLS 3.9). In a block it takes nothing but `abstract`, `final` and `strictfp` for the
/// first word of a class (JLS 14.3), and a variable has only `final`, of which there is one.
fn is_any_order_read(modifiers: SyntaxNode<'_>) -> bool {
    use SyntaxKind as Kind;
    const LOCAL: [Kind; 3] = [Kind::AbstractKw, Kind::FinalKw, Kind::StrictfpKw];
    // Those that a member can have and a class cannot (JLS 8.1.1).
    const NOT_OF_CLASS: [Kind; 5] = [
        Kind::DefaultKw,
        Kind::TransientKw,
        Kind::VolatileKw,
        Kind::SynchronizedKw,
        Kind::NativeKw,
    ];
    let Some(declaration) = modifiers.parent() else {
        return false;
    };
    let keywords: Vec<Kind> = modifiers
        .children_with_tokens()
        .filter_map(SyntaxElement::token)
        .map(SyntaxToken::kind)
        .filter(|&kind| is_modifier(kind))
        .collect();
    let has_one = |of: &[Kind]| keywords.iter().any(|keyword| of.contains(keyword));
    let is_class = matches!(declaration.kind(), Kind::ClassDecl | Kind::InterfaceDecl);
    let is_member = declaration.parent().is_some_and(|parent| {
        matches!(
            parent.kind(),
            Kind::CompilationUnit | Kind::ClassBody | Kind::EnumBody
        )
    });
    let is_sealed_right =
        !has_one(&[Kind::SealedKw, Kind::NonSealedKw]) || (is_class && !has_one(&NOT_OF_CLASS));
    let is_type = is_class
        || matches!(
            declaration.kind(),
            Kind::EnumDecl | Kind::RecordDecl | Kind::AnnotationInterfaceDecl
        );
    let is_local_right = is_type && keywords.iter().all(|keyword| LOCAL.contains(keyword));
    is_sealed_right && (is_member || is_local_right)
}
