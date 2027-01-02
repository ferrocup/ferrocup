//! The check that formatting kept the program and its comments.
//!
//! [`kept`] compares the tree of a file with the tree of what the formatter made of it: every node,
//! every token and every comment. It shares no code with the formatter and never asks it what it
//! did, so one mistake cannot be in both.
//!
//! The design document is `docs/design/formatter.md`.

mod braces;
mod comments;
mod directives;
mod doc_comments;
mod entries;
mod imports;
mod items;
mod markdown;
mod modifiers;
mod regions;
mod removals;
mod strings;
mod text_blocks;

use std::fmt;
use std::iter::successors;

use ferrocup_config::FormatterSettings;
use ferrocup_java_syntax::{SyntaxKind, SyntaxTree};
use ferrocup_text::TextRange;

use entries::entries;

/// What the result of formatting has that the file did not, or the reverse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difference {
    /// The two trees were read as two Java versions, so they cannot be compared.
    Version,
    /// The file or the result has a syntax error that its tree shows.
    SyntaxError,
    /// The result ends in one error that is deeper than anything in the file, as it does when new braces
    /// or strings that were cut nest it deeper than the parser reads, so the two cannot be compared.
    /// Another error can be as deep. The caller has to see from the parser's errors that it is this one.
    TooDeep,
    /// A node, a token or a comment is not the same. This is the first.
    Changed {
        /// Where it is in the file.
        before: TextRange,
        /// Where it is in the result.
        after: TextRange,
    },
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Version => f.write_str("the two were read as two versions of Java"),
            Self::SyntaxError => f.write_str("the file or the result has a syntax error"),
            Self::TooDeep => f.write_str("the result is nested too deeply to be read"),
            Self::Changed { before, after } => {
                write!(
                    f,
                    "what is at {before} is not what is at {after} of the result"
                )
            }
        }
    }
}

impl std::error::Error for Difference {}

/// Checks that `after`, the tree of a formatted file, is the program that `before` is, with the same
/// comments.
///
/// The layout may differ: the whitespace between tokens. What of it is written as a Unicode escape
/// has to be the same, but for half of a line terminator whose other half is a byte, and for the
/// Ctrl-Z that ends a file. In a comment and in a text block, the line endings may differ, and the
/// spaces before one or between one and an escaped line feed. The later lines of a comment may have
/// moved together, and a `//` may have got a space after it, where `docs/design/format-style.md` has
/// one. The white space of a comment that holds a name and `=` may be that of `/* name= */`. The lines of a text block may have moved together, and its closing delimiter may be on a line of
/// its own, while its string is the same.
///
/// While their options are on, the imports may be in another order, each with its comments, and one
/// that adds nothing may be gone. The directives of a module may be in the guide's order, each with
/// its comments. Keyword modifiers with no annotation between them may be in the style's order, with
/// the comments among them where they were. The suffix of a `long` literal may have become `L`.
/// String literals next to each other in a chain of `+` may be cut at other places, or be one.
/// Semicolons that declare and do nothing may be gone, and the empty parentheses of an annotation.
/// Neither may give the first declaration other documentation, also as a newer JDK reads the file.
/// The words of a documentation comment may be on other lines, with the markers of its paragraphs,
/// lists and line breaks as the style has them, when it says the same. Then its block tags may be in the
/// guide's order.
/// The statement that an `if`, an `else` or a loop is for may be in braces, with the comments before it
/// and those after it on its line. Everything else has to be the same too, in the same order.
///
/// In a region in which formatting is turned off, only the line endings may differ.
///
/// A tree does not show every error of its file. The caller has the list that the parser gives with
/// each tree. It never formats a file with an error, and takes a result with one for a difference
/// without asking here.
///
/// # Errors
///
/// Gives the first difference.
pub fn kept(
    before: &SyntaxTree,
    after: &SyntaxTree,
    settings: &FormatterSettings,
) -> Result<(), Difference> {
    if before.version() != after.version() {
        return Err(Difference::Version);
    }
    // The tree of a file with an error can have the nodes and the tokens of another program.
    if before.has_errors() || after.has_errors() {
        let is_too_deep = !before.has_errors()
            && (settings.add_braces || settings.reflow_strings)
            && is_too_deep(before, after);
        return Err(if is_too_deep {
            Difference::TooDeep
        } else {
            Difference::SyntaxError
        });
    }
    let (before_tree, after_tree) = (before, after);
    // The result is taken as it is, so its tags have to be in the order, and its paragraphs marked.
    let mut before = entries(before, settings, false);
    let mut after = entries(after, settings, true);
    strings::join(before_tree, &mut before, settings);
    strings::join(after_tree, &mut after, settings);
    comments::join(after_tree, &before, &mut after, settings);
    // The others compare the text of comments.
    doc_comments::allow(&mut before, &mut after);
    let documented = imports::first_documentation_changed(before_tree.version(), &before, &after);
    removals::allow(before_tree.version(), &mut before, &after, settings);
    braces::allow(before_tree, &mut before, &after, settings);
    imports::allow((before_tree, &mut before), (after_tree, &after), settings);
    directives::allow(before_tree, &mut before, &after, settings);
    modifiers::allow(&mut before, &after, settings);
    let pairs = || before.iter().zip(&after);
    // Both lists end in the end of the file, which is nowhere else, so when one is longer, a pair
    // before that differs. A node around a difference has another number of entries too, and says
    // less of where it is.
    let changed = pairs()
        .find(|(before, after)| !before.is_like(after))
        .or_else(|| pairs().find(|(before, after)| before.beneath != after.beneath));
    let changed = changed
        .map(|(before, after)| (before.range, after.range))
        .or(documented)
        .or_else(|| regions::changed(before_tree, after_tree, settings));
    match changed {
        Some((before, after)) => Err(Difference::Changed { before, after }),
        None => Ok(()),
    }
}

/// Whether the parser stopped in the result because of how deep it is nested.
///
/// It then puts the rest of the file into one error node, on a level that it lets nothing else reach. So
/// that node is deeper than any of the file, which the parser did read. An error of another kind can look
/// the same.
fn is_too_deep(before: &SyntaxTree, after: &SyntaxTree) -> bool {
    let mut errors = after
        .nodes()
        .filter(|node| node.kind() == SyntaxKind::Error);
    let (Some(error), None) = (errors.next(), errors.next()) else {
        return false;
    };
    let depth = successors(error.parent(), |node| node.parent()).count();
    let mut open = Vec::new();
    let mut deepest = 0;
    for node in before.nodes() {
        while open
            .pop_if(|last| *last < node.first_token().id())
            .is_some()
        {}
        deepest = deepest.max(open.len());
        open.push(node.last_token().id());
    }
    let mut read = after.tokens().filter(|token| !token.is_skipped());
    let rest = successors(error.last_token().next(), |token| token.next());
    let mut rest = rest.filter(|token| !token.is_skipped());
    depth > deepest && rest.next() == read.next_back()
}
