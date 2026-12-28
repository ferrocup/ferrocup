//! A tree as one list, for two of them to be compared.

use std::borrow::Cow;

use ferrocup_config::FormatterSettings;
use ferrocup_java_lexer::units;
use ferrocup_java_syntax::{DocCommentTokens, SyntaxKind, SyntaxToken, SyntaxTree};
use ferrocup_text::TextRange;

use crate::doc_comments::content;
use crate::markdown;
use crate::regions::Regions;

/// A node, or a token that is no layout. A comment is a token.
#[derive(Clone, Debug)]
pub(crate) struct Entry<'t> {
    pub(crate) kind: SyntaxKind,
    /// The text of a token, in the form that is compared. It is empty for a node.
    pub(crate) text: Cow<'t, str>,
    /// What a documentation comment says, while its text may be laid out.
    pub(crate) content: Option<String>,
    /// The text of a documentation comment as it is, once `text` stands for all that are alike.
    pub(crate) written: Option<Cow<'t, str>>,
    /// What a rewrite can make of the token.
    pub(crate) rewritten: Option<String>,
    /// How many of the entries after this one are inside the node.
    pub(crate) beneath: usize,
    pub(crate) range: TextRange,
    /// Whether formatting is turned off for the token, or for one in the node.
    pub(crate) is_off: bool,
}

impl Entry<'_> {
    /// Whether a documentation comment of the result is this one. The text of its group says less: a
    /// comment with its tags in the order of the file is in a group with the same tags in the order
    /// of the style, when both are in the file.
    fn says_the_same(&self, after: &Self) -> bool {
        self.written.is_none()
            || after.written.is_none()
            || self.written == after.written
            || self.content.is_some() && self.content == after.content
    }

    /// Whether an entry of the result is the same as this one of the file, or what a rewrite makes of
    /// it, whatever is inside them.
    pub(crate) fn is_like(&self, after: &Self) -> bool {
        self.kind == after.kind
            && (self.text == after.text || self.rewritten.as_deref() == Some(&after.text))
            && self.says_the_same(after)
    }
}

/// The nodes and the tokens of a tree in the order of the file, each node before what it holds.
///
/// What a documentation comment of the file says is what the style may make of it, with its block tags
/// sorted while that option is on. The result is taken as it is.
pub(crate) fn entries<'t>(
    tree: &'t SyntaxTree,
    settings: &FormatterSettings,
    is_result: bool,
) -> Vec<Entry<'t>> {
    let sorts_tags = settings.sort_doc_tags && !is_result;
    let mut entries: Vec<Entry<'t>> = Vec::new();
    let mut nodes = tree.nodes().peekable();
    // The nodes that the token is in, each with the index of its entry and its last token.
    let mut open = Vec::new();
    let mut regions = Regions::new(settings);
    // One more than the index of the last token for which formatting is off.
    let mut last_off = None;
    let mut runs = if settings.format_doc_comments {
        markdown::runs(tree)
    } else {
        Vec::new()
    };
    runs.reverse();
    // The run that the last entry is, while its lines go on.
    let mut run: Option<DocCommentTokens> = None;
    for token in tree.tokens() {
        let is_off = regions.pass(token);
        while let Some(node) = nodes.next_if(|node| node.first_token() == token) {
            open.push((entries.len(), node.last_token()));
            entries.push(Entry {
                kind: node.kind(),
                text: Cow::Borrowed(""),
                content: None,
                written: None,
                rewritten: None,
                beneath: 0,
                range: node.range(),
                is_off: false,
            });
        }
        let goes_on = run.is_some_and(|run| token.id() <= run.last());
        if !goes_on {
            run = runs.pop_if(|run| run.first() == token.id());
        }
        if goes_on {
            // The run is one comment, whose text is that of its lines.
            if let Some(entry) = entries.last_mut()
                && !is_layout(token)
            {
                // The text is added to in place, because a run can have very many lines.
                let lines = entry.text.to_mut();
                lines.push('\n');
                lines.push_str(&text(token, settings));
                entry.range =
                    TextRange::new(entry.range.start(), token.range().end()).unwrap_or(entry.range);
                entry.is_off |= is_off;
                if is_off {
                    entry.content = None;
                    last_off = Some(entries.len());
                }
            }
        } else if !is_layout(token) {
            entries.push(Entry {
                kind: token.kind(),
                text: if token.kind() == SyntaxKind::TextBlock
                    && !is_off
                    && crate::text_blocks::can_be_moved(token)
                {
                    Cow::Owned(crate::text_blocks::stripped(token))
                } else {
                    text(token, settings)
                },
                content: (settings.format_doc_comments && !is_off)
                    .then(|| match run {
                        Some(run) => markdown::content(tree, run, sorts_tags),
                        None => content(token, sorts_tags, is_result),
                    })
                    .flatten(),
                written: None,
                rewritten: (!is_off).then(|| uppercase_long(token, settings)).flatten(),
                beneath: 0,
                range: token.range(),
                is_off,
            });
            last_off = if is_off {
                Some(entries.len())
            } else {
                last_off
            };
        }
        while let Some((node, _)) = open.pop_if(|(_, last)| *last == token) {
            let beneath = entries.len() - node - 1;
            if let Some(entry) = entries.get_mut(node) {
                entry.beneath = beneath;
                entry.is_off = last_off > Some(node);
            }
        }
    }
    entries
}

/// Whether a token is whitespace that a layout may change.
///
/// Whitespace that is written as a Unicode escape is none, but for two kinds of it. A line
/// terminator that is half a byte of the file is written out, as `docs/design/lexer.md` says. And
/// the control character SUB, or Ctrl-Z, is ignored at the end of a file, however it is written
/// (JLS 3.5).
pub(crate) fn is_layout(token: SyntaxToken<'_>) -> bool {
    match token.kind() {
        SyntaxKind::Whitespace => !token.text().contains('\\') || is_end_mark(token),
        SyntaxKind::LineTerminator => token.text().contains(['\r', '\n']),
        _ => false,
    }
}

/// Whether a token is the SUB that ends the file.
fn is_end_mark(token: SyntaxToken<'_>) -> bool {
    let is_last = token
        .next()
        .is_some_and(|next| next.kind() == SyntaxKind::Eof);
    is_last
        && units(token.tree().text(), token.range())
            .is_some_and(|mut units| units.all(|unit| unit.is('\u{1A}')))
}

/// The text of a token that is compared.
fn text<'t>(token: SyntaxToken<'t>, settings: &FormatterSettings) -> Cow<'t, str> {
    match token.kind() {
        // The spaces beside an escaped one are in the same token, and are layout.
        SyntaxKind::Whitespace => Cow::Borrowed(token.text().trim_matches(SPACES)),
        SyntaxKind::TextBlock => lines(token),
        SyntaxKind::BlockComment | SyntaxKind::DocComment => moved(lines(token)),
        SyntaxKind::LineComment => spaced(without_end(token), settings),
        SyntaxKind::DocLineComment => {
            // Two spaces are a line break of the documentation, where text is before them.
            let text = without_end(token);
            let is_break = token.text().ends_with("  ") && text != "///";
            Cow::Borrowed(if is_break || hides_space(text) {
                token.text()
            } else {
                text
            })
        }
        _ => Cow::Borrowed(token.text()),
    }
}

/// Whether the JDK does not see what is right after some text of a Markdown comment: the two characters after
/// a backslash, and the one after a `{@@`. Without white space there, that would be the end of the line.
pub(crate) fn hides_space(text: &str) -> bool {
    let mut last = text.chars().rev();
    let last = [last.next(), last.next()];
    last.contains(&Some('\\')) || text.ends_with("{@@")
}

/// A `long` literal with the suffix `L`, while the option that writes it is on.
fn uppercase_long(token: SyntaxToken<'_>, settings: &FormatterSettings) -> Option<String> {
    if token.kind() != SyntaxKind::LongLiteral || !settings.uppercase_long_suffix {
        return None;
    }
    let literal = token.text();
    // Without an escape, the suffix is the last character. Else it is the last escape.
    let digits = if literal.ends_with(['l', 'L']) {
        literal.get(..literal.len() - 1)
    } else {
        literal.rfind('\\').and_then(|escape| literal.get(..escape))
    };
    digits.map(|digits| format!("{digits}L"))
}

/// The characters of whitespace, but for those of a line terminator (JLS 3.6).
const SPACES: [char; 3] = [' ', '\t', '\u{C}'];

/// The text of a line comment, without the whitespace that ends it.
///
/// Whitespace before an escaped line terminator that ends the comment is kept: a backslash before it
/// would otherwise make the one of the escape no escape (JLS 3.3).
fn without_end(token: SyntaxToken<'_>) -> &str {
    let is_ended_by_an_escape = token.next().is_some_and(|next| {
        next.kind() == SyntaxKind::LineTerminator && !next.text().contains(['\r', '\n'])
    });
    if is_ended_by_an_escape {
        token.text()
    } else {
        token.text().trim_end_matches(SPACES)
    }
}

/// The text of a `//` comment, with a space after its `//` where the style puts one: before text that
/// follows directly and is no further `/`, no marker, and nothing that an editor reads.
fn spaced<'t>(comment: &'t str, settings: &FormatterSettings) -> Cow<'t, str> {
    let text = comment.get(2..).unwrap_or_default();
    let markers = [&settings.off_marker, &settings.on_marker];
    let mut after_nls = text
        .strip_prefix("$NON-NLS-")
        .into_iter()
        .flat_map(str::chars);
    let stays = text.is_empty()
        || text.starts_with(SPACES)
        || text.starts_with('/')
        || text.starts_with("noinspection")
        || after_nls.next().is_some_and(|first| first.is_ascii_digit())
        || markers.into_iter().any(|marker| marker == text.trim());
    if stays {
        Cow::Borrowed(comment)
    } else {
        Cow::Owned(format!("// {text}"))
    }
}

/// The lines of a comment, without how far they were moved: the later ones have no space before a
/// star when each starts with one, and otherwise the least indented starts its line.
///
/// Empty lines do not count in a documentation comment, which a third star makes none for the style.
fn moved(comment: Cow<'_, str>) -> Cow<'_, str> {
    let Some((first, later)) = comment.split_once('\n') else {
        return comment;
    };
    let is_documentation = first.starts_with("/**") && !first.starts_with("/***");
    let later = || {
        later
            .split('\n')
            .map(|line| (line, line.trim_start_matches(SPACES)))
    };
    let has_stars =
        later().all(|(_, text)| text.starts_with('*') || (is_documentation && text.is_empty()));
    // A line that starts with an escaped line feed has no space here, wherever it was moved to.
    let counted = |text: &str| !text.is_empty() && !starts_with_escaped_line_feed(text);
    let least = later()
        .filter(|(_, text)| counted(text))
        .map(|(line, text)| line.len() - text.len())
        .min()
        .unwrap_or_default();
    let mut lines = String::with_capacity(comment.len());
    lines.push_str(first);
    for (line, text) in later() {
        lines.push('\n');
        // Each of the spaces is one byte.
        lines.push_str(if has_stars || !counted(text) {
            text
        } else {
            line.get(least..).unwrap_or(text)
        });
    }
    Cow::Owned(lines)
}

/// Whether a line starts with a line feed that is written as an escape (JLS 3.3).
fn starts_with_escaped_line_feed(line: &str) -> bool {
    let digits = line
        .strip_prefix("\\u")
        .map(|rest| rest.trim_start_matches('u'));
    digits.is_some_and(|digits| digits.starts_with("000a") || digits.starts_with("000A"))
}

/// The text of a token that can span lines, with each line ending made a line feed, and without two
/// kinds of spaces: those before a line ending, and those that start a line whose first other
/// character is an escaped line feed. Either can be what parts the carriage return of one line
/// terminator from the line feed of the next.
///
/// None of it changes what a text block means (JLS 3.10.6). A line terminator that is written only as
/// Unicode escapes is text of its line here, and so is a space that is written as one.
fn lines(token: SyntaxToken<'_>) -> Cow<'_, str> {
    let source = token.tree().text();
    if !token.text().contains(['\r', '\n']) {
        return Cow::Borrowed(token.text());
    }
    let mut lines = String::with_capacity(token.text().len());
    let mut units = units(source, token.range())
        .into_iter()
        .flatten()
        .peekable();
    while let Some(unit) = units.next() {
        let mut range = unit.range;
        if unit.is('\r')
            && let Some(second) = units.next_if(|second| second.is('\n'))
        {
            range = TextRange::new(range.start(), second.range.end()).unwrap_or(range);
        }
        let written = source.as_str().get(range.to_usize()).unwrap_or_default();
        if written.contains(['\r', '\n']) {
            lines.truncate(lines.trim_end_matches(SPACES).len());
            lines.push('\n');
        } else {
            if unit.is('\n') {
                let line = lines.trim_end_matches(SPACES);
                if line.ends_with('\n') {
                    lines.truncate(line.len());
                }
            }
            lines.push_str(written);
        }
    }
    Cow::Owned(lines)
}
