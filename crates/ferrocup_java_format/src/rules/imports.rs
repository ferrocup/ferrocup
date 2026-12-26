//! The imports of a file, when their order and the lines between them are the style's.
//! `docs/design/format-style.md` has both, under "The file" and "Sorting imports".

use ferrocup_java_syntax::SyntaxElement;

use super::declarations::Lines;
use crate::formatter::Formatter;
use crate::imports::{ImportSection, PlacedImport};
use crate::rewrites::RewriteKind;

/// Lays out all the imports of a file that stay, of which `first` is the first in the file.
pub(super) fn section<'t>(
    f: &mut Formatter<'t>,
    lines: &mut Lines<'t>,
    first: SyntaxElement<'t>,
    section: &ImportSection<'t>,
) {
    lines.start(f, first);
    let has_comment = section
        .imports
        .first()
        .is_some_and(PlacedImport::has_comment_before);
    f.comments_up_to(section.tokens.start, has_comment);
    let add = |f: &mut Formatter<'t>| {
        let mut previous = None;
        for import in &section.imports {
            match previous {
                Some(group) if group == import.group => f.hard_line(),
                Some(_) => f.blank_line(),
                None => {}
            }
            f.part(import.tokens.clone(), false, |f| f.node(import.node));
            previous = Some(import.group);
        }
    };
    if section.is_reordered {
        f.reordered(RewriteKind::Imports, section.tokens.clone(), add);
    } else {
        add(f);
    }
}
