//! The HTML, the addresses and the labels in Markdown. This looks at characters alone, and says where a
//! thing ends.

use std::cell::Cell;
use std::ops::Range;

/// Characters that count how often one is looked at, so that a test sees work that grows too fast.
#[derive(Debug)]
pub(super) struct Characters<'a> {
    values: Vec<char>,
    steps: &'a Cell<u64>,
}

impl<'a> Characters<'a> {
    pub(super) fn new(values: Vec<char>, steps: &'a Cell<u64>) -> Self {
        let characters = Self { values, steps };
        characters.step(characters.len());
        characters
    }

    fn step(&self, count: usize) {
        self.steps.set(self.steps.get() + count as u64);
    }

    pub(super) fn len(&self) -> usize {
        self.values.len()
    }

    /// All of them, which were counted when they were put here.
    pub(super) fn all(&self) -> &[char] {
        &self.values
    }

    pub(super) fn get(&self, at: usize) -> Option<char> {
        self.step(1);
        self.values.get(at).copied()
    }

    pub(super) fn slice(&self, range: Range<usize>) -> Option<&[char]> {
        self.step(range.len());
        self.values.get(range)
    }

    fn is(&self, at: usize, wanted: char) -> bool {
        self.get(at) == Some(wanted)
    }

    fn is_punctuation(&self, at: usize) -> bool {
        self.get(at)
            .is_some_and(|value| value.is_ascii_punctuation())
    }
}

/// The names that start a block of HTML up to a blank line (section 4.6, condition 6).
const BLOCK_NAMES: &[&str] = &[
    "address",
    "article",
    "aside",
    "base",
    "basefont",
    "blockquote",
    "body",
    "caption",
    "center",
    "col",
    "colgroup",
    "dd",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "dt",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "frame",
    "frameset",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "iframe",
    "legend",
    "li",
    "link",
    "main",
    "menu",
    "menuitem",
    "nav",
    "noframes",
    "ol",
    "optgroup",
    "option",
    "p",
    "param",
    "search",
    "section",
    "summary",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "title",
    "tr",
    "track",
    "ul",
];

/// The names whose elements hold text that is no Markdown (section 4.6, condition 1).
const RAW_NAMES: &[&str] = &["pre", "script", "style", "textarea"];

/// How a block of HTML ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HtmlEnd {
    /// With the line that has the end tag of an element that holds raw text.
    RawElement,
    /// With the line that has this.
    Text(&'static str),
    /// Before a blank line.
    BlankLine,
}

impl HtmlEnd {
    /// Whether a line has what ends the block.
    pub(super) fn is_on(self, line: &Characters<'_>) -> bool {
        match self {
            Self::BlankLine => false,
            Self::Text(end) => (0..line.len()).any(|at| starts_with(line, at, end)),
            Self::RawElement => (0..line.len()).any(|at| {
                starts_with(line, at, "</")
                    && name_end(line, at + 2, RAW_NAMES).is_some_and(|end| line.is(end, '>'))
            }),
        }
    }
}

pub(super) fn starts_with(text: &Characters<'_>, at: usize, wanted: &str) -> bool {
    (at..)
        .zip(wanted.chars())
        .all(|(at, wanted)| text.is(at, wanted))
}

/// How many characters from `at` on are wanted.
pub(super) fn count(text: &Characters<'_>, at: usize, wanted: impl Fn(char) -> bool) -> usize {
    let is_other = |at: &usize| !text.get(*at).is_some_and(&wanted);
    (at..text.len())
        .find(is_other)
        .map_or(text.len().saturating_sub(at), |end| end - at)
}

/// How many of the first characters are wanted.
fn count_first(text: &[char], wanted: impl Fn(char) -> bool) -> usize {
    text.iter().take_while(|value| wanted(**value)).count()
}

/// White space, the end of a line included.
pub(super) fn is_space(value: char) -> bool {
    matches!(value, ' ' | '\t' | '\n' | '\u{B}' | '\u{C}')
}

/// Where the name at `at` ends, if it is one of `names`.
fn name_end(text: &Characters<'_>, at: usize, names: &[&str]) -> Option<usize> {
    let length = count(text, at, |value| value.is_ascii_alphanumeric());
    // No name is longer.
    let name = text.slice(at..at + length.min(16))?;
    let name: String = name.iter().map(char::to_ascii_lowercase).collect();
    names.contains(&name.as_str()).then_some(at + length)
}

/// How the block of HTML ends that a line starts (section 4.6). `is_new` says that the line does not go
/// on with a paragraph, which not every kind of block can end.
pub(super) fn block(line: &Characters<'_>, is_new: bool) -> Option<HtmlEnd> {
    if !line.is(0, '<') {
        return None;
    }
    let ends_a_name = |at: usize| {
        line.get(at)
            .is_none_or(|next| is_space(next) || next == '>')
    };
    if name_end(line, 1, RAW_NAMES).is_some_and(ends_a_name) {
        return Some(HtmlEnd::RawElement);
    }
    let marks = [("<!--", "-->"), ("<?", "?>"), ("<![CDATA[", "]]>")];
    if let Some((_, end)) = marks.iter().find(|(start, _)| starts_with(line, 0, start)) {
        return Some(HtmlEnd::Text(end));
    }
    if starts_with(line, 0, "<!") && line.get(2).is_some_and(|c| c.is_ascii_alphabetic()) {
        return Some(HtmlEnd::Text(">"));
    }
    let name = if line.is(1, '/') { 2 } else { 1 };
    let is_block = |end: usize| ends_a_name(end) || starts_with(line, end, "/>");
    if name_end(line, name, BLOCK_NAMES).is_some_and(is_block) {
        return Some(HtmlEnd::BlankLine);
    }
    let end = if is_new { tag(line, 0)? } else { return None };
    let is_alone = count(line, end, is_space) == line.len() - end;
    is_alone.then_some(HtmlEnd::BlankLine)
}

/// Where the start tag or the end tag at `at` ends (section 6.6).
pub(super) fn tag(text: &Characters<'_>, at: usize) -> Option<usize> {
    let space = |at: usize| count(text, at, is_space);
    let is = |at: usize, wanted: char| text.is(at, wanted);
    let is_end = is(at + 1, '/');
    let start = at + 1 + usize::from(is_end);
    if !text.get(start)?.is_ascii_alphabetic() {
        return None;
    }
    let mut end = start + count(text, start, |c| c.is_ascii_alphanumeric() || c == '-');
    if is_end {
        end += space(end);
        return is(end, '>').then_some(end + 1);
    }
    loop {
        let name = end + space(end);
        if is(name, '>') {
            return Some(name + 1);
        }
        if is(name, '/') {
            return is(name + 1, '>').then_some(name + 2);
        }
        let starts = |c: char| c.is_ascii_alphabetic() || matches!(c, '_' | ':');
        if name == end || !starts(text.get(name)?) {
            return None;
        }
        let goes_on = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '.' | '-');
        end = name + count(text, name, goes_on);
        let equals = end + space(end);
        if is(equals, '=') {
            end = attribute_value(text, equals + 1 + space(equals + 1))?;
        }
    }
}

/// Where the value of an attribute ends.
fn attribute_value(text: &Characters<'_>, at: usize) -> Option<usize> {
    if let Some(quote @ ('"' | '\'')) = text.get(at) {
        let end = at + 1 + count(text, at + 1, |c| c != quote);
        return (end < text.len()).then_some(end + 1);
    }
    let is_bare = |c| !is_space(c) && !matches!(c, '"' | '\'' | '=' | '<' | '>' | '`');
    let length = count(text, at, is_bare);
    (length > 0).then_some(at + length)
}

/// Where the address between `<` and `>` ends that starts at `at` (section 6.5).
pub(super) fn autolink(text: &Characters<'_>, at: usize) -> Option<usize> {
    let is_address = |c: char| !matches!(c, '<' | '>' | ' ') && !c.is_ascii_control();
    let end = at + 1 + count(text, at + 1, is_address);
    if !text.is(end, '>') {
        return None;
    }
    let address = text.slice(at + 1..end)?;
    let is_scheme = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-');
    let scheme = count_first(address, is_scheme);
    let is_uri = address.first()?.is_ascii_alphabetic()
        && (2..=32).contains(&scheme)
        && address.get(scheme) == Some(&':');
    (is_uri || is_email(address)).then_some(end + 1)
}

fn is_email(address: &[char]) -> bool {
    let is_local = |c: char| c.is_ascii_alphanumeric() || ".!#$%&'*+/=?^_`{|}~-".contains(c);
    let local = count_first(address, is_local);
    let host = address.get(local + 1..).unwrap_or_default();
    local > 0
        && address.get(local) == Some(&'@')
        && host.split(|c| *c == '.').all(|label| {
            (1..=63).contains(&label.len())
                && label.iter().all(|c| c.is_ascii_alphanumeric() || *c == '-')
                && label.first() != Some(&'-')
                && label.last() != Some(&'-')
        })
}

fn is_escape(text: &Characters<'_>, at: usize) -> bool {
    text.is(at, '\\') && text.is_punctuation(at + 1)
}

/// Where the label in brackets at `at` ends (section 6.3).
pub(super) fn label(text: &Characters<'_>, at: usize) -> Option<usize> {
    if !text.is(at, '[') {
        return None;
    }
    let mut end = at + 1;
    // The brackets are not counted.
    while end - at <= 1_000 {
        match text.get(end)? {
            ']' => return Some(end + 1),
            '[' => return None,
            _ if is_escape(text, end) => end += 2,
            _ => end += 1,
        }
    }
    None
}

/// A label as two of them are compared, or nothing when only white space is in it.
pub(super) fn normalized(label: &[char]) -> Option<String> {
    let label: String = label.iter().collect();
    let words: Vec<_> = label.split_whitespace().collect();
    // This is close to folding the case (Unicode Standard, section 3.13).
    let folded = words.join(" ").to_lowercase().to_uppercase();
    (!folded.is_empty()).then_some(folded)
}

/// How deep parentheses may nest in the address of a link. The JDK has the same limit.
const PARENTHESES: usize = 32;

/// Where the address of a link ends (section 6.3).
pub(super) fn destination(text: &Characters<'_>, at: usize) -> Option<usize> {
    if text.is(at, '<') {
        let mut end = at + 1;
        loop {
            match text.get(end)? {
                '\n' | '<' => return None,
                '>' => return Some(end + 1),
                _ if is_escape(text, end) => end += 2,
                _ => end += 1,
            }
        }
    }
    let mut end = at;
    let mut open = 0;
    while let Some(value) = text.get(end) {
        match value {
            '(' if open == PARENTHESES => return None,
            '(' => open += 1,
            ')' if open == 0 => break,
            ')' => open -= 1,
            _ if value == ' ' || value.is_ascii_control() => break,
            _ if is_escape(text, end) => end += 1,
            _ => {}
        }
        end += 1;
    }
    (open == 0).then_some(end)
}

/// Where a title ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Title {
    /// There is none.
    None,
    /// Not in this text. It would end with this.
    Open(char),
    End(usize),
}

/// The title of a link at `at` (section 6.3).
pub(super) fn title(text: &Characters<'_>, at: usize) -> Title {
    let close = match text.get(at) {
        Some(quote @ ('"' | '\'')) => quote,
        Some('(') => ')',
        _ => return Title::None,
    };
    let mut end = at + 1;
    while let Some(value) = text.get(end) {
        if value == close {
            return Title::End(end + 1);
        }
        if value == '(' && close == ')' {
            return Title::None;
        }
        end += if is_escape(text, end) { 2 } else { 1 };
    }
    Title::Open(close)
}

/// Where the character reference at `at` ends (section 2.5). Any name will do: that HTML has none of that
/// name changes what is shown, and no node.
pub(super) fn entity(text: &Characters<'_>, at: usize) -> Option<usize> {
    let end = if text.is(at + 1, '#') {
        let is_hexadecimal = matches!(text.get(at + 2), Some('x' | 'X'));
        let start = at + 2 + usize::from(is_hexadecimal);
        let (digits, most) = if is_hexadecimal {
            (count(text, start, |c| c.is_ascii_hexdigit()), 6)
        } else {
            (count(text, start, |c| c.is_ascii_digit()), 7)
        };
        if !(1..=most).contains(&digits) {
            return None;
        }
        start + digits
    } else {
        if !text.get(at + 1)?.is_ascii_alphabetic() {
            return None;
        }
        at + 1 + count(text, at + 1, |c| c.is_ascii_alphanumeric())
    };
    text.is(end, ';').then_some(end + 1)
}
