//! The places where Ferrocup departs from the JDK on purpose. Any other difference fails the tests.
//!
//! A new entry needs the maintainer's yes. Each has a rule, which recognizes the difference from what
//! the two sides say and what is written there, never from the name of a file.

use std::collections::BTreeSet;

use crate::answers::Record;

/// A known difference from the JDK.
///
/// In the first five Ferrocup reads something else than the JDK. Each other one is a place that the JDK
/// gives and that is not where the node is written, or bytes that it leaves out of every node.
/// Ferrocup's tree has every byte where it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Difference {
    /// The JDK stops at an inline tag that is written as a block tag, such as `@code` at the start of a
    /// line, and its tree has nothing of the comment after the name. Ferrocup reads on.
    LostAfterAnInlineTag,
    /// The JDK stops at a `}` right after the type of a `@serialField`, and loses what follows in
    /// the same way.
    LostAfterASerialField,
    /// Some builds of the JDK before 17 take a reference with an annotation in its parameters.
    AnnotatedParameter,
    /// The JDK takes a name after a primitive type or an array type, as in `A#b(int.c)`. Neither has
    /// member types (JLS 4.3), and the comparison with javac has the same difference.
    MemberOfNoClass,
    /// Before 15 the JDK reads `//` and `/*` in a reference as the start of a comment.
    CommentInAReference,
    /// From 14 to 17 an attribute with a quoted value ends before its last quote.
    QuotedAttributeEnd,
    /// A `<!doctype>` starts after that word, and so does a comment that starts with one.
    DoctypeStart,
    /// The first sentence of a comment may end with text before a `<p>`, a `<pre>` or a heading,
    /// and that text may be white space alone. From 16 its range is empty, and before that it has
    /// one character.
    EmptySpace,
    /// The white space that the first sentence of a comment ends with is in no node.
    SpaceAfterTheFirstSentence,
    /// Text after the escape in `{@@` starts after the white space there, and after a `}` that is
    /// before that. In the value of an attribute it is left out, but for what is from a `{` on, and
    /// an attribute that ends with it ends after its first character.
    TextAfterAnEscapedTag,
    /// Before 16 white space at the start or the end of text in the label of an inline tag is in no
    /// node.
    SpaceInALabel,
    /// Before 16 an asterisk that text starts with, or a node with such text, is in no node.
    AsteriskAtTheStart,
    /// Before 16 an asterisk right after a node that is no text is in that node, and so is one of
    /// the `**/` after text.
    AsteriskAfterANode,
    /// Before 16 text in the label of an inline tag starts after the `}` and the white space at its
    /// start, and at 8 after each `{` there too. There is no text when nothing else is in it.
    BraceAtTheStart,
    /// Text that ends with a `{` before a block tag or the end of the comment has the next
    /// character in it, which may be the end of the line with the margin after it, and from 21 with
    /// all that is on the line of the `*/`. So have the tag and the comment that end with such
    /// text.
    BraceAtTheEnd,
    /// Before 21 the white space right before the `*/` is in no node, also when it is in a tag that
    /// is not closed. When a carriage return and a line feed are before it, the line feed is in
    /// none either.
    SpaceBeforeTheEnd,
    /// Before 16 a node that starts or ends at a Unicode escape does so inside it. From 21 a node that ends
    /// with one, right before the end of a line or the `*/`, does so after the first character that is written
    /// of it, or after two when it is a surrogate pair, and the next node starts there. So does the first sentence
    /// of a comment, without the white space after it. From 16 to 20 that is so before the `*/` alone.
    InsideAUnicodeEscape,
    /// Before 16 a node that ends before a carriage return and a line feed has the first in it, and
    /// text that starts with them starts after the first.
    CarriageReturn,
    /// From 25 a `{@code}` or `{@literal}` that comes first in a `<pre>`, and has the end of a line right
    /// after its name or after one space there, ends before its `}`, which is in no node. Its text starts
    /// after the end of that line, and white space before the tag is in no node either.
    CodeInPre,
    /// From 25, when a `<code>` comes first in a `<pre>` and has the end of a line right after it, that end and
    /// the margin after it are in no node. Neither is white space between the two elements. A `</pre>` has to
    /// follow.
    LineAfterCodeInPre,
    /// In a Markdown comment the text after the name of a tag, or at the start of the comment, may start
    /// with the end of the line and what is taken off the next one. After empty lines at the start of a
    /// comment, it and the comment start too early. Text may end with the white space before a block tag,
    /// or before that in front of an inline tag. Text may be white space alone.
    SpaceAroundMarkdown,
    /// The JDK's Markdown parser ends a quote, a list and an item before a line that goes on with a
    /// paragraph in it and has not the marks of the container.
    ContainerOfALazyLine,
    /// The JDK's Markdown parser gives a place in a cell of a table a character too early for each
    /// `\|` before it.
    PlaceAfterAPipe,
}

impl Difference {
    pub(crate) const ALL: &[Self] = &[
        Self::LostAfterAnInlineTag,
        Self::LostAfterASerialField,
        Self::AnnotatedParameter,
        Self::MemberOfNoClass,
        Self::CommentInAReference,
        Self::QuotedAttributeEnd,
        Self::DoctypeStart,
        Self::EmptySpace,
        Self::SpaceAfterTheFirstSentence,
        Self::TextAfterAnEscapedTag,
        Self::SpaceInALabel,
        Self::AsteriskAtTheStart,
        Self::AsteriskAfterANode,
        Self::BraceAtTheStart,
        Self::BraceAtTheEnd,
        Self::SpaceBeforeTheEnd,
        Self::InsideAUnicodeEscape,
        Self::CarriageReturn,
        Self::CodeInPre,
        Self::LineAfterCodeInPre,
        Self::SpaceAroundMarkdown,
        Self::ContainerOfALazyLine,
        Self::PlaceAfterAPipe,
    ];
}

/// The tags that are only read in braces.
const INLINE_ONLY: &[&str] = &[
    "code",
    "docRoot",
    "index",
    "inheritDoc",
    "link",
    "linkplain",
    "literal",
    "snippet",
    "summary",
    "systemProperty",
    "value",
];

/// Compares the records of one comment. Gives the differences that applied, each as often as it did,
/// or says where the two part. `margins` has where each margin of the comment ends.
pub(crate) fn compare(
    ours: Vec<Record<'_>>,
    theirs: Vec<Record<'_>>,
    version: u8,
    text: &str,
    margins: &BTreeSet<usize>,
) -> Result<Vec<Difference>, String> {
    let mut applied = Vec::new();
    let mut ours = join(ours, text);
    let theirs = join(theirs, text);
    if let Some((difference, end)) = lost(&ours, &theirs, version, text) {
        applied.push(difference);
        // What is left has to agree, to the end of the comment.
        ours.retain(|our| our.start < Some(end));
        for our in ours.iter_mut().filter(|our| our.end > Some(end)) {
            our.end = Some(end);
        }
    }

    let context = Context {
        version,
        text,
        margins,
    };
    let mut at = 0;
    while at < ours.len().max(theirs.len()) {
        let (our, their) = (ours.get(at).copied(), theirs.get(at).copied());
        let around = Around::of(&ours, at, &applied);
        let is_same = matches!((our, their), (Some(our), Some(their))
            if (our.depth, our.kind) == (their.depth, their.kind));
        if !is_same {
            if let Some(our) = our
                && let Some(difference) = context.left_out(our, &around)
            {
                applied.push(difference);
                ours.remove(at);
                continue;
            }
            // What the JDK has in this node, if it has one here.
            let inside = theirs.get(at + 1..).unwrap_or_default();
            let depth = their.map_or(0, |their| their.depth);
            let count = inside
                .iter()
                .take_while(|record| record.depth > depth)
                .count();
            let inside = &inside[..count];
            // What is no text in the label is the same outside the tag that Ferrocup does not have.
            let end = their.and_then(|their| their.end);
            let same = ours.get(at..).unwrap_or_default();
            let same = &same[..same.iter().take_while(|our| our.start < end).count()];
            let is_same = after_the_first(same).eq(after_the_first(inside));
            if is_same
                && let (Some(our), Some(their)) = (our, their)
                && let Some((difference, end)) = context.taken(our, their, inside)
            {
                applied.push(difference);
                // The JDK's node takes the place of Ferrocup's, and what is after it has to agree.
                ours.splice(at..=at, theirs[at..=at + count].iter().copied());
                at += count + 1;
                while ours.get(at).is_some_and(|next| next.end <= Some(end)) {
                    ours.remove(at);
                }
                if let Some(next) = ours.get_mut(at)
                    && next.start < Some(end)
                {
                    next.start = Some(end);
                }
                continue;
            }
            return Err(format!(
                "Ferrocup has {}, and the JDK {}",
                show(our, text),
                show(their, text)
            ));
        }
        if let (Some(our), Some(their)) = (our, their) {
            let has_no_end = their.start.is_some() && context.has_no_end(&theirs, at);
            for (difference, our_place, their_place) in [
                (context.start(our, their, &around), our.start, their.start),
                (context.end(our, their, &around), our.end, their.end),
            ] {
                if our_place == their_place || (their_place.is_none() && has_no_end) {
                    continue;
                }
                applied.push(difference.ok_or_else(|| {
                    format!(
                        "Ferrocup has {}, and the JDK {}",
                        show(Some(our), text),
                        show(Some(their), text)
                    )
                })?);
            }
        }
        at += 1;
    }
    Ok(applied)
}

/// What is around a node of Ferrocup's.
struct Around<'a> {
    parent: Option<Record<'a>>,
    next: Option<Record<'a>>,
    /// Whether the end of the first sentence was found before.
    is_after_the_first_sentence: bool,
}

impl<'a> Around<'a> {
    fn of(ours: &[Record<'a>], at: usize, applied: &[Difference]) -> Self {
        let depth = ours.get(at).map_or(0, |our| our.depth);
        let before = ours.get(..at).unwrap_or_default();
        let ends = [
            Difference::EmptySpace,
            Difference::SpaceAfterTheFirstSentence,
        ];
        Self {
            parent: before.iter().rfind(|record| record.depth < depth).copied(),
            next: ours.get(at + 1).copied(),
            is_after_the_first_sentence: ends.iter().any(|it| applied.contains(it)),
        }
    }
}

struct Context<'a> {
    version: u8,
    text: &'a str,
    margins: &'a BTreeSet<usize>,
}

impl Context<'_> {
    fn slice(&self, start: usize, end: usize) -> &str {
        self.text.get(start..end).unwrap_or_default()
    }

    /// Whether the JDK of this version gives a node no end, as the design document says.
    fn has_no_end(&self, theirs: &[Record<'_>], at: usize) -> bool {
        let their = theirs[at];
        let inside = theirs[at + 1..].iter();
        let inside = inside.take_while(|record| record.depth > their.depth);
        let last_child = inside
            .enumerate()
            .filter(|(_, record)| record.depth == their.depth + 1)
            .last();
        match their.kind {
            "DOC_TYPE" => true,
            "HIDDEN" if self.version < 18 => true,
            "ATTRIBUTE" if last_child.is_none() => {
                let after = self
                    .text
                    .get(their.start.unwrap_or(0)..)
                    .unwrap_or_default();
                let after = after
                    .trim_start_matches(|c: char| c.is_alphanumeric() || matches!(c, '_' | '-'));
                let has_empty_value = after
                    .trim_start_matches(char::is_whitespace)
                    .starts_with('=');
                self.version < 18 || has_empty_value
            }
            "ATTRIBUTE" | "END_ELEMENT" | "ENTITY" | "COMMENT" => self.version < 14,
            _ => last_child.is_some_and(|(index, child)| {
                child.end.is_none() && self.has_no_end(theirs, at + 1 + index)
            }),
        }
    }

    /// Whether a node is in the label of an inline tag.
    fn is_in_a_label(&self, around: &Around<'_>) -> bool {
        let tag = around.parent.filter(|parent| parent.depth > 0);
        let start = tag.and_then(|parent| parent.start);
        start.is_some_and(|start| self.text[start..].starts_with(['{', '\\']))
    }

    /// Whether a tag is the first thing in a `<pre>`, and has the end of a line right after its name.
    fn is_code_in_pre(&self, tag: Record<'_>) -> bool {
        let start = tag.start.unwrap_or_default();
        let written = self.text.get(start..).unwrap_or_default();
        let after = written.trim_start_matches(|c: char| c.is_alphabetic() || c == '{' || c == '@');
        let after = after.strip_prefix(' ').unwrap_or(after);
        self.version >= 25
            && matches!(tag.kind, "CODE" | "LITERAL")
            && self.last_element(start, "pre").is_some()
            && after.starts_with(['\r', '\n'])
    }

    /// Where the start tag of an element begins that has only blanks between it and `end`.
    fn last_element(&self, end: usize, name: &str) -> Option<usize> {
        let before = self.slice(0, end).trim_end_matches([' ', '\t']);
        let start = before.rfind('<')?;
        let (written, rest) = before[start + 1..].split_at_checked(name.len())?;
        let is_it = written.eq_ignore_ascii_case(name)
            && rest.starts_with(|c: char| c == '>' || c.is_whitespace())
            && rest.find('>') == Some(rest.len() - 1);
        is_it.then_some(start)
    }

    /// Whether a margin of the comment starts at a place.
    fn is_before_a_margin(&self, place: usize) -> bool {
        let next = self.margins.range(place + 1..).next();
        next.is_some_and(|&end| {
            self.slice(place, end)
                .trim_matches([' ', '\t', '*'])
                .is_empty()
        })
    }

    /// Whether a `<code>` that ends at `end` is the first thing in a `<pre>`, and ends its line.
    fn is_line_after_code_in_pre(&self, end: usize) -> bool {
        self.version >= 25
            && self.text[..end].ends_with('>')
            && self.text[end..].starts_with(['\r', '\n'])
            && self
                .last_element(end, "code")
                .is_some_and(|start| self.last_element(start, "pre").is_some())
    }

    /// What is before the end of a node of the JDK's. Before 16 the carriage return of the end of a
    /// line may be in the node.
    fn before(&self, end: usize) -> &str {
        let (before, after) = self.text.split_at_checked(end).unwrap_or_default();
        let is_cut = self.version < 16 && after.starts_with('\n');
        let whole = before.strip_suffix('\r').filter(|_| is_cut);
        whole.unwrap_or(before)
    }

    /// Whether the first sentence of the comment can end at `other`, near the end of this text.
    fn ends_the_first_sentence(
        &self,
        our: Record<'_>,
        other: usize,
        around: &Around<'_>,
    ) -> Option<bool> {
        let text = self.before(other).get(our.start?..)?;
        let next = around.next.filter(|next| next.kind.ends_with("_ELEMENT"));
        let next = match next {
            Some(next) => self.slice(our.end?, next.end?),
            None => "",
        };
        let name = next.trim_start_matches(['<', '/']);
        let name = name.split(|c: char| !c.is_alphanumeric()).next()?;
        let name = name.to_ascii_lowercase();
        let is_heading = matches!(name.as_bytes(), [b'h', b'1'..=b'6']);
        let ends =
            text.ends_with(['.', '!', '?']) || is_heading || matches!(name.as_str(), "p" | "pre");
        Some(our.depth == 1 && ends && !around.is_after_the_first_sentence)
    }

    /// Why the JDK has no node for this one.
    fn left_out(&self, our: Record<'_>, around: &Around<'_>) -> Option<Difference> {
        if our.kind != "TEXT" {
            return None;
        }
        let written = self.slice(our.start?, our.end?);
        if written.chars().all(|c| matches!(c, ' ' | '\t'))
            && around.next.is_some_and(|tag| self.is_code_in_pre(tag))
        {
            return Some(Difference::CodeInPre);
        }
        if written.chars().all(|c| matches!(c, ' ' | '\t'))
            && let Some(next) = around.next.filter(|next| next.kind == "START_ELEMENT")
            && self.is_line_after_code_in_pre(next.end?)
        {
            return Some(Difference::LineAfterCodeInPre);
        }
        let is_all_space = is_space(written);
        if self.version >= 21 && self.slice(0, our.start?).ends_with("{@@") {
            let is_value = around
                .parent
                .is_some_and(|parent| parent.kind == "ATTRIBUTE");
            return (is_all_space || is_value).then_some(Difference::TextAfterAnEscapedTag);
        }
        if !is_all_space {
            let is_listed =
                self.is_in_a_label(around) && self.is_brace(self.slice(our.start?, our.end?));
            return is_listed.then_some(Difference::BraceAtTheStart);
        }
        (self.is_in_a_label(around) && self.version < 16).then_some(Difference::SpaceInALabel)
    }

    /// Whether there are only braces that the JDK leaves out, and white space.
    fn is_brace(&self, text: &str) -> bool {
        let braces = |c| c == '}' || (self.version == 8 && c == '{');
        self.version < 16 && text.contains(braces) && text.split(braces).all(is_space)
    }

    /// Why the JDK has a tag where Ferrocup has an erroneous node, and where that ends.
    fn taken(
        &self,
        our: Record<'_>,
        their: Record<'_>,
        inside: &[Record<'_>],
    ) -> Option<(Difference, usize)> {
        let (reference, label) = inside.split_first()?;
        if reference.kind != "REFERENCE" || label.iter().any(|record| record.kind == "REFERENCE") {
            return None;
        }
        let written = self.before(reference.end?).get(reference.start?..)?;
        let after = self
            .text
            .get(reference.end?..)?
            .starts_with(|c: char| c.is_whitespace() || c == '}');
        if !after || (written.contains('(') && !written.ends_with(')')) {
            return None;
        }
        let tag = self.slice(their.start?, their.end?);
        let (_, name) = tag.split_once('@')?;
        let end = name.find(|c: char| !c.is_alphanumeric());
        let kind = match &name[..end.unwrap_or(name.len())] {
            "exception" => "EXCEPTION",
            "link" => "LINK",
            "linkplain" => "LINK_PLAIN",
            "see" => "SEE",
            "throws" => "THROWS",
            "value" => "VALUE",
            _ => return None,
        };
        let is_tag = their.kind == kind && reference.depth == their.depth + 1;
        // Nothing of Ferrocup's is compared with what is in the JDK's node, so its places are looked at
        // by themselves: the reference is first, and what follows is in order and in the tag.
        let named = self.text.len() - self.text[their.start?..].split_once('@')?.1.len();
        let named = named + name[..end.unwrap_or(name.len())].len();
        let is_first = is_space(self.slice(named, reference.start?)) && named < reference.start?;
        let in_order = inside.windows(2).all(|pair| {
            pair[0].end <= pair[1].start
                && (pair[1].end.is_none()
                    || (pair[1].start <= pair[1].end && pair[1].end <= their.end))
        });
        if !(is_first && in_order) {
            return None;
        }
        if our.kind != "ERRONEOUS" || our.start != their.start || !is_tag {
            return None;
        }
        let is_annotated = written
            .split_once('(')
            .is_some_and(|(_, rest)| rest.contains('@'));
        if self.version < 17 && is_annotated {
            Some((Difference::AnnotatedParameter, their.end?))
        } else if self.version < 15 && (written.contains("//") || written.contains("/*")) {
            Some((Difference::CommentInAReference, their.end?))
        } else if has_member_of_no_class(written) {
            Some((Difference::MemberOfNoClass, their.end?))
        } else {
            None
        }
    }

    /// Why the start of a node is not the same.
    fn start(&self, our: Record<'_>, their: Record<'_>, around: &Around<'_>) -> Option<Difference> {
        let (start, other) = (our.start?, their.start?);
        self.text.get(..other)?;
        if self.is_in_escape(start, other)
            || is_in_the_last_escape(self.text, self.version, start, other)
        {
            return Some(Difference::InsideAUnicodeEscape);
        }
        let between = self.slice(start, other);
        if between.is_empty() {
            return self
                .is_before_the_end(other, start)
                .then_some(Difference::SpaceBeforeTheEnd);
        }
        if self.version < 16 && between == "*" {
            return Some(Difference::AsteriskAtTheStart);
        }
        if self.version < 16
            && between == "\r"
            && our.kind == "TEXT"
            && self.text[other..].starts_with('\n')
        {
            return Some(Difference::CarriageReturn);
        }
        let is_doctype = our.kind == "DOC_TYPE" || our.kind == "DOC_COMMENT";
        if is_doctype {
            let word = between.get(..9).unwrap_or_default();
            let after = between.get(9..).unwrap_or_default();
            // The JDK passes over the character after the word, whatever it is.
            let passed = after.chars().next().map_or(0, char::len_utf8);
            let rest = &after[passed..];
            let rest = is_space(after)
                || is_space(rest)
                || (self.version < 16 && rest.strip_prefix('*').is_some_and(is_space));
            return (word.eq_ignore_ascii_case("<!doctype") && rest)
                .then_some(Difference::DoctypeStart);
        }
        if our.kind != "TEXT" {
            return None;
        }
        // The rest of the line's end is what the form takes off the next line.
        let is_line_end = between.trim_matches([' ', '\t', '\r', '*']) == "\n"
            && (self.margins.contains(&other)
                || (between.ends_with('\n') && !self.is_before_a_margin(other)));
        if is_line_end && around.parent.is_some_and(|tag| self.is_code_in_pre(tag)) {
            return Some(Difference::CodeInPre);
        }
        if is_line_end && self.is_line_after_code_in_pre(start) {
            return Some(Difference::LineAfterCodeInPre);
        }
        let before = self.slice(0, start);
        if self.version >= 21 {
            let is_value = around
                .parent
                .is_some_and(|parent| parent.kind == "ATTRIBUTE");
            if is_value && before.ends_with("{@@") {
                let is_listed = self.text[other..].starts_with('{') && !between.contains('{');
                return is_listed.then_some(Difference::TextAfterAnEscapedTag);
            }
            let rest = between.strip_prefix('}').unwrap_or(between);
            return (before.ends_with("{@@") && is_space(rest))
                .then_some(Difference::TextAfterAnEscapedTag);
        }
        if self.version >= 16 {
            return None;
        }
        if self.is_in_a_label(around) && is_space(between) {
            return Some(Difference::SpaceInALabel);
        }
        (self.is_in_a_label(around) && self.is_brace(between))
            .then_some(Difference::BraceAtTheStart)
    }

    /// Why the end of a node is not the same.
    fn end(&self, our: Record<'_>, their: Record<'_>, around: &Around<'_>) -> Option<Difference> {
        let (end, other) = (our.end?, their.end?);
        self.text.get(..other)?;
        // The JDK leaves out white space after the first sentence.
        let begin = our.start?;
        let escaped = end_of_the_last_escape(self.slice(begin, end))
            .map(|escaped| begin + escaped)
            .filter(|&escaped| {
                our.kind == "TEXT"
                    && is_space(self.slice(escaped, end))
                    && self.ends_the_first_sentence(our, escaped, around) == Some(true)
            });
        if self.is_in_escape(end, other)
            || is_in_the_last_escape(self.text, self.version, escaped.unwrap_or(end), other)
        {
            return Some(Difference::InsideAUnicodeEscape);
        }
        if other > end {
            let between = self.slice(end, other);
            if self.version < 16
                && between == "*"
                && (our.kind != "TEXT"
                    || self.text[other..].trim_start_matches('*').starts_with('/'))
            {
                return Some(Difference::AsteriskAfterANode);
            }
            if self.text[..end].ends_with('{') && self.is_after_a_brace(our, between) {
                return Some(Difference::BraceAtTheEnd);
            }
            let is_listed = self.version < 16
                && between.ends_with('\r')
                && is_space(between)
                && self.text[other..].starts_with('\n');
            return is_listed.then_some(Difference::CarriageReturn);
        }
        if self.is_before_the_end(other, end) {
            return Some(Difference::SpaceBeforeTheEnd);
        }
        let between = self.slice(other, end);
        if between == "}" && self.is_code_in_pre(our) {
            return Some(Difference::CodeInPre);
        }
        if our.kind == "ATTRIBUTE" && self.version >= 21 {
            let escape = self.slice(our.start?, end).rfind("{@@")?;
            let first = self.text[our.start? + escape + 3..].chars().next()?;
            let is_listed = other == our.start? + escape + 3 + first.len_utf8();
            return is_listed.then_some(Difference::TextAfterAnEscapedTag);
        }
        if our.kind == "ATTRIBUTE" {
            let is_listed = matches!(self.version, 14..=17) && matches!(between, "\"" | "'");
            return is_listed.then_some(Difference::QuotedAttributeEnd);
        }
        if our.kind != "TEXT" || !is_space(between) {
            return None;
        }
        if self.is_in_a_label(around) {
            return (self.version < 16).then_some(Difference::SpaceInALabel);
        }
        if !self.ends_the_first_sentence(our, other, around)? {
            return None;
        }
        let text = self.slice(our.start?, end);
        if is_space(text) {
            let theirs = self.slice(our.start?, other);
            let is_listed = if self.version < 16 {
                let whole = self.before(other).get(our.start?..)?;
                self.is_one_character(theirs) || self.is_one_character(whole)
            } else {
                theirs.is_empty()
            };
            is_listed.then_some(Difference::EmptySpace)
        } else {
            let is_whole = !self.before(other).ends_with(char::is_whitespace);
            is_whole.then_some(Difference::SpaceAfterTheFirstSentence)
        }
    }

    /// Whether this is what the JDK has as one character of white space: a blank, or the end of a line
    /// with the margin after it. From 25 the white space that all lines start with is margin too.
    fn is_one_character(&self, text: &str) -> bool {
        let ends = ["\r\n", "\n", "\r"];
        let after = ends.iter().find_map(|end| text.strip_prefix(end));
        after.map_or(matches!(text, " " | "\t" | "\u{C}"), |margin| {
            let is_margin = margin.is_empty() || margin.ends_with('*') || self.version >= 25;
            is_space(text) && !margin.contains(['\n', '\r']) && is_margin
        })
    }

    /// Whether what is after the `{` that a node ends with is the one character that the JDK adds.
    fn is_after_a_brace(&self, our: Record<'_>, between: &str) -> bool {
        let is_block =
            our.kind != "ERRONEOUS" && self.text[our.start.unwrap_or(0)..].starts_with('@');
        // The white space before the `*/` goes with the end of the line there.
        let end = our.end.unwrap_or(0) + between.len();
        let is_last = self.text[end..].trim_start_matches('*').starts_with('/');
        // From 21 so does white space alone on a line.
        let is_blank = self.version >= 21
            && !between.contains('*')
            && self.text[end..].starts_with(['\n', '\r']);
        let between = if (is_last || is_blank) && between.starts_with(['\n', '\r']) {
            // From 21 asterisks there are margin too.
            let from_21: &[char] = if self.version >= 21 { &['*'] } else { &[] };
            between.trim_end_matches(|c| matches!(c, ' ' | '\t' | '\u{C}') || from_21.contains(&c))
        } else {
            between
        };
        (is_block || matches!(our.kind, "TEXT" | "DOC_COMMENT")) && self.is_one_character(between)
    }

    /// Whether there is only white space of one line between two places, and then the `*/`.
    fn is_before_the_end(&self, start: usize, end: usize) -> bool {
        let between = self.slice(start, end);
        // The end is also seen between a carriage return and its line feed.
        let between = match between.strip_prefix('\n') {
            Some(rest) if self.text[..start].ends_with('\r') => rest,
            _ => between,
        };
        self.version < 21
            && start < end
            && between.trim_matches([' ', '\t', '\u{C}']).is_empty()
            && self.text[end..].trim_start_matches('*').starts_with('/')
    }

    /// Whether a Unicode escape is at `place`, and `other` inside it.
    fn is_in_escape(&self, place: usize, other: usize) -> bool {
        let digits = self.text[place..].strip_prefix('\\').map(|rest| {
            let digits = rest.trim_start_matches('u');
            (self.text.len() - digits.len(), rest.len() > digits.len())
        });
        self.version < 16
            && digits.is_some_and(|(digits, has_u)| has_u && place < other && other < digits + 4)
    }
}

/// Whether a Unicode escape ends at `end`, the last before the end of a line or the `*/`, and `other` is as
/// many characters after its start as it stands for code units.
pub(crate) fn is_in_the_last_escape(text: &str, version: u8, end: usize, other: usize) -> bool {
    let after = &text[end..];
    let is_the_end = after.starts_with('*') && after.trim_start_matches('*').starts_with('/');
    let is_last = match version {
        ..16 => false,
        16..21 => after.starts_with("*/"),
        21.. => is_the_end || after.starts_with(['\r', '\n']),
    };
    let Some((start, unit)) = last_escape(&text[..end]).filter(|_| is_last) else {
        return false;
    };
    let first = last_escape(&text[..start])
        .filter(|(_, first)| (0xDC00..0xE000).contains(&unit) && (0xD800..0xDC00).contains(first));
    other == first.map_or(start + 1, |(start, _)| start + 2)
}

/// Where the last Unicode escape of a text ends.
fn end_of_the_last_escape(text: &str) -> Option<usize> {
    let escape = text[text.rfind('\\')? + 1..].strip_prefix('u')?;
    let digits = escape.trim_start_matches('u');
    let is_escape = digits
        .get(..4)?
        .bytes()
        .all(|byte| byte.is_ascii_hexdigit());
    is_escape.then_some(text.len() - digits.len() + 4)
}

/// Where the Unicode escape begins that a text ends with, and what it stands for.
fn last_escape(text: &str) -> Option<(usize, u32)> {
    let start = text.rfind('\\')?;
    let digits = text[start + 1..].strip_prefix('u')?.trim_start_matches('u');
    let unit = u32::from_str_radix(digits, 16).ok()?;
    // A backslash after another starts no escape (JLS 3.3).
    let before = text[..start].len() - text[..start].trim_end_matches('\\').len();
    (digits.len() == 4 && before.is_multiple_of(2)).then_some((start, unit))
}

/// Whether a `.` and a name follow a primitive type or an array type. The `...` of a parameter do not
/// count.
fn has_member_of_no_class(reference: &str) -> bool {
    const PRIMITIVE_TYPES: &[&str] = &[
        "boolean", "byte", "char", "double", "float", "int", "long", "short",
    ];
    let is_part = |character: char| character.is_alphanumeric() || matches!(character, '_' | '$');
    reference.match_indices('.').any(|(dot, _)| {
        let before = reference[..dot].trim_end();
        let word = before.trim_end_matches(is_part).len();
        let word = &before[word..];
        let is_member = reference[dot + 1..].trim_start().starts_with(is_part);
        is_member && (before.ends_with(']') || PRIMITIVE_TYPES.contains(&word))
    })
}

/// Whether there is nothing but white space, line terminators and margins.
fn is_space(text: &str) -> bool {
    text.split(['\n', '\r']).enumerate().all(|(line, text)| {
        let text = text.trim_start_matches([' ', '\t', '\u{C}']);
        let text = if line == 0 {
            text
        } else {
            text.trim_start_matches('*')
        };
        text.trim_start_matches([' ', '\t', '\u{C}']).is_empty()
    })
}

/// What the records after the first are and where they start, but for text.
fn after_the_first<'a>(records: &[Record<'a>]) -> impl Iterator<Item = (&'a str, Option<usize>)> {
    let records = records.iter().skip(1);
    let records = records.filter(|record| record.kind != "TEXT");
    records.map(|record| (record.kind, record.start))
}

/// Joins the texts that follow one another with only white space between them. The JDK cuts text at
/// the end of the first sentence.
fn join<'a>(records: Vec<Record<'a>>, text: &str) -> Vec<Record<'a>> {
    let mut joined: Vec<Record<'a>> = Vec::new();
    for record in records {
        if let Some(last) = joined.last_mut()
            && (last.kind, record.kind) == ("TEXT", "TEXT")
            && last.depth == record.depth
            && let (Some(end), Some(start)) = (last.end, record.start)
            && text.get(end..start).is_some_and(is_space)
        {
            last.end = record.end;
        } else {
            joined.push(record);
        }
    }
    joined
}

/// Why the JDK's tree ends before Ferrocup's, and where.
pub(crate) fn lost(
    ours: &[Record<'_>],
    theirs: &[Record<'_>],
    version: u8,
    text: &str,
) -> Option<(Difference, usize)> {
    let at = theirs.iter().rposition(|record| record.depth == 1)?;
    let their = theirs[at];
    let (start, end) = (their.start?, their.end?);
    let is_same =
        |our: &Record<'_>| (our.depth, our.kind, our.start) == (1, their.kind, their.start);
    if !ours.iter().any(is_same) || ours[0].end <= theirs[0].end || theirs[0].end != their.end {
        return None;
    }
    let name = text.get(start..end)?.strip_prefix('@')?;
    // An asterisk or a carriage return after it belongs to it as `AsteriskAfterANode` and
    // `CarriageReturn` say.
    let name = name
        .strip_suffix(['*', '\r'])
        .filter(|_| version < 16)
        .unwrap_or(name);
    if their.kind == "ERRONEOUS" && INLINE_ONLY.contains(&name) {
        Some((Difference::LostAfterAnInlineTag, end))
    } else if their.kind == "SERIAL_FIELD" && text[end..].starts_with('}') {
        Some((Difference::LostAfterASerialField, end))
    } else {
        None
    }
}

pub(crate) fn show(record: Option<Record<'_>>, text: &str) -> String {
    let Some(record) = record else {
        return "nothing".to_owned();
    };
    let place = |place: Option<usize>| place.map_or("-".to_owned(), |place| place.to_string());
    let written = record.start.zip(record.end);
    let written = written.and_then(|(start, end)| text.get(start..end));
    format!(
        "{} {} {} {} {:?}",
        record.depth,
        place(record.start),
        place(record.end),
        record.kind,
        written.unwrap_or_default()
    )
}
