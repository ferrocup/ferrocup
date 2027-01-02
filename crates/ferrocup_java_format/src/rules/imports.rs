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
    let has_head = section.tokens.start < section.body;
    let has_comment = section
        .imports
        .first()
        .is_some_and(PlacedImport::has_comment_before);
    f.comments_up_to(section.tokens.start, has_comment || has_head);
    let add = |f: &mut Formatter<'t>| {
        if has_head {
            f.part(section.tokens.start..section.body, false, |_| {});
        }
        let mut previous = None;
        let mut is_led = false;
        let mut imports = section.imports.iter().peekable();
        while let Some(import) = imports.next() {
            match previous {
                // The empty line between the groups is before the comments that lead this one.
                _ if is_led => f.hard_line(),
                Some(group) if group == import.group => f.hard_line(),
                Some(_) => f.blank_line(),
                None => {}
            }
            let is_last_of_group = imports.peek().is_none_or(|next| next.group != import.group);
            // At the end of a group, an empty line is before the comments that an import left out
            // has given to this one. After the last import they belong to what follows the imports,
            // and before another group to its first import, so that is where another run has them.
            let end = if is_last_of_group {
                import.line_end
            } else {
                import.tokens.end
            };
            f.part(import.tokens.start..end, false, |f| f.node(import.node));
            is_led = end < import.tokens.end;
            if is_led {
                f.blank_line();
                f.part(end..import.tokens.end, false, |_| {});
            }
            previous = Some(import.group);
        }
    };
    if section.is_reordered {
        f.reordered(RewriteKind::Imports, section.tokens.clone(), add);
    } else {
        add(f);
    }
}
