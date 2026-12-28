//! The regions of a file in which formatting is turned off. They are copied, and no rewrite touches one.
//!
//! `docs/design/format-style.md` says what a region is, under "The comments that turn formatting
//! off".

use std::iter::successors;
use std::ops::Range;

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::{SyntaxKind, SyntaxToken, SyntaxTree};

use crate::removals::Removals;

/// The regions of a file, each as the indexes of its tokens. They are in order and apart.
#[derive(Debug, Default)]
pub(crate) struct Regions(Vec<Range<u32>>);

impl Regions {
    /// Finds the regions of a file.
    pub(crate) fn of(tree: &SyntaxTree, settings: &FormatterSettings) -> Self {
        let mut regions = Vec::new();
        let mut start = None;
        for token in tree.tokens() {
            let index = token.id().get();
            match start {
                None if has_content(token, &settings.off_marker) => start = Some(index),
                Some(first) if has_content(token, &settings.on_marker) => {
                    regions.push(first..index.saturating_add(1));
                    start = None;
                }
                _ => {}
            }
        }
        regions.extend(start.map(|first| first..tree.token_count()));
        Self(regions)
    }

    /// The region that starts with the token at `index`.
    pub(crate) fn starting_at(&self, index: u32) -> Option<Range<u32>> {
        let place = self.0.binary_search_by_key(&index, |region| region.start);
        place.ok().and_then(|place| self.0.get(place)).cloned()
    }

    /// Whether the token at `index` is in a region, but is not the first of it.
    pub(crate) fn is_inside(&self, index: u32) -> bool {
        self.touch(&(index..index.saturating_add(1))) && self.starting_at(index).is_none()
    }

    /// Whether something between the end of the package declaration and the first import is in a region, that
    /// end included. The layout has an empty line there, which can only be after the region, and it says
    /// which comments go with the import. A `;` that stays there counts as the declaration does, and one of
    /// `removals` is as good as gone.
    pub(crate) fn are_before_imports(&self, tree: &SyntaxTree, removals: &Removals) -> bool {
        let mut nodes = tree.root().children();
        let import = nodes.find(|node| node.kind() == SyntaxKind::ImportDecl);
        import.is_some_and(|import| {
            let first = import.first_token();
            let before = successors(first.previous(), |token| token.previous())
                .find(|token| !token.is_skipped() && !removals.has(tree, token.id().get()));
            before.is_some_and(|before| self.touch(&(before.id().get()..first.id().get())))
        })
    }

    /// Whether one of the tokens of a range is in a region.
    pub(crate) fn touch(&self, tokens: &Range<u32>) -> bool {
        let next = self.0.partition_point(|region| region.end <= tokens.start);
        self.0
            .get(next)
            .is_some_and(|region| region.start < tokens.end)
    }
}

/// Whether a token is a comment that turns formatting off or on.
pub(crate) fn is_marker(token: SyntaxToken<'_>, settings: &FormatterSettings) -> bool {
    has_content(token, &settings.off_marker) || has_content(token, &settings.on_marker)
}

/// Whether a token is a comment on one line that holds `marker` and nothing else. A documentation
/// comment is none.
fn has_content(token: SyntaxToken<'_>, marker: &str) -> bool {
    let text = token.text();
    let content = match token.kind() {
        SyntaxKind::LineComment => text.strip_prefix("//"),
        SyntaxKind::BlockComment => text
            .strip_prefix("/*")
            .and_then(|text| text.strip_suffix("*/"))
            .filter(|text| !text.contains(['\r', '\n'])),
        _ => None,
    };
    content.is_some_and(|content| content.trim() == marker)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ferrocup_java_parser::parse;
    use ferrocup_java_version::JavaVersion;
    use ferrocup_text::SourceText;

    use super::*;

    /// The texts of the first and the last token of each region.
    fn regions(text: &str) -> Vec<(String, String)> {
        let text = Arc::new(SourceText::from_string(text.to_owned()).unwrap());
        let tree = parse(&text, JavaVersion::NEWEST).unwrap().tree;
        let tokens: Vec<_> = tree.tokens().map(|token| token.text().to_owned()).collect();
        let Regions(regions) = Regions::of(&tree, &FormatterSettings::default());
        regions
            .into_iter()
            .map(|region| {
                let [first, last] = [region.start, region.end - 1];
                (
                    tokens[first as usize].clone(),
                    tokens[last as usize].clone(),
                )
            })
            .collect()
    }

    #[test]
    fn a_region_goes_from_an_off_marker_to_the_next_on_marker_or_the_end() {
        let pair = |first: &str, last: &str| (first.to_owned(), last.to_owned());
        assert_eq!(
            regions(
                "//@formatter:on\n/* @formatter:off */ class A { // @formatter:off\n\
                 // @formatter:on\n}\n//  @formatter:off\nclass B { }"
            ),
            [
                pair("/* @formatter:off */", "// @formatter:on"),
                pair("//  @formatter:off", ""),
            ]
        );
    }

    #[test]
    fn a_comment_that_holds_anything_else_starts_no_region() {
        for text in [
            "// @formatter:off a",
            "/** @formatter:off */",
            "/// @formatter:off",
            "/*\n@formatter:off */",
            "/* * @formatter:off */",
            "class A { String a = \"@formatter:off\"; }",
        ] {
            assert_eq!(regions(text), [], "{text}");
        }
    }

    #[test]
    fn a_range_touches_a_region_when_they_share_a_token() {
        let regions = Regions(vec![2..4, 6..9]);
        let touched = |tokens: Range<u32>| regions.touch(&tokens);
        assert!([0..3, 3..4, 0..20, 4..7, 8..12].into_iter().all(touched));
        assert!(![0..2, 4..6, 9..12, 0..0].into_iter().any(touched));
    }
}
