//! The one door through which the grammar reads tokens. With the feature `count-looks`,
//! it counts every look.

#[cfg(feature = "count-looks")]
use std::cell::Cell;

use ferrocup_java_lexer::{ContextualKeyword, Lexed, TokenKind, name_text};
use ferrocup_java_syntax::{SyntaxKind, TokenSet, token_sets};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};

/// A token that the grammar reads.
#[derive(Clone, Copy, Debug)]
struct Significant {
    kind: SyntaxKind,
    /// For an identifier that spells a contextual keyword, the kind of that keyword.
    keyword: Option<SyntaxKind>,
    range: TextRange,
    /// For an opening bracket that something closes, and for a `<` that could start type arguments, how
    /// many tokens after it the closing one is.
    to_closer: Option<u32>,
    /// For a `(`, the commas in it that no other parentheses are around.
    commas: Commas,
}

/// Which commas are in a pair of parentheses. Those in other parentheses inside it do not count, and
/// those in braces and square brackets do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Commas {
    #[default]
    None,
    /// Each comes after a `<` in the parentheses with no `>` between them, where joined ones are other
    /// tokens: `>>`, `>>>` and `>=` (JLS 3.12).
    AfterLess,
    Others,
}

/// The tokens of a file that are not skipped, and the place that the grammar is at.
pub(crate) struct Tokens {
    all: Vec<Significant>,
    /// The end of the file, which is what every look past the last token sees.
    end: Significant,
    at: usize,
    #[cfg(feature = "count-looks")]
    looks: Cell<u64>,
}

impl Tokens {
    pub(crate) fn new(text: &SourceText, lexed: &Lexed, version: JavaVersion) -> Self {
        let mut tokens = Vec::with_capacity(lexed.tokens.len());
        for token in &lexed.tokens {
            let kind = SyntaxKind::from_token_kind(token.kind);
            if kind.is_skipped() || kind == SyntaxKind::Eof {
                continue;
            }
            let written = text.as_str().get(token.range.to_usize()).unwrap_or("");
            let keyword = if token.kind == TokenKind::Identifier {
                ContextualKeyword::from_word(&name_text(written, version))
                    .map(SyntaxKind::from_contextual_keyword)
                    // At Java 8 it is a name, and no keyword (JLS 3.9).
                    .filter(|&kind| kind != SyntaxKind::Underscore || version > JavaVersion::JAVA_8)
            } else {
                None
            };
            tokens.push(Significant {
                kind,
                keyword,
                range: token.range,
                to_closer: None,
                commas: Commas::None,
            });
        }
        find_closers(&mut tokens);
        find_type_arguments(&mut tokens);
        find_commas(&mut tokens);
        find_non_sealed(&mut tokens, text, version);
        Self {
            all: tokens,
            end: Significant {
                kind: SyntaxKind::Eof,
                keyword: None,
                range: TextRange::empty(
                    Offset::from_usize(text.as_str().len()).unwrap_or_default(),
                ),
                to_closer: None,
                commas: Commas::None,
            },
            at: 0,
            #[cfg(feature = "count-looks")]
            looks: Cell::new(0),
        }
    }

    /// How many times a token was looked at.
    #[cfg(feature = "count-looks")]
    pub(crate) fn looks(&self) -> u64 {
        self.looks.get()
    }

    /// How many tokens were read.
    pub(crate) fn position(&self) -> usize {
        self.at
    }

    fn look(&self, ahead: usize) -> Significant {
        #[cfg(feature = "count-looks")]
        self.looks.set(self.looks.get() + 1);
        self.all.get(self.at + ahead).copied().unwrap_or(self.end)
    }

    /// The kind that the lexer gave a token, 0 being the next one. A contextual keyword is an
    /// identifier here.
    pub(crate) fn kind(&self, ahead: usize) -> SyntaxKind {
        self.look(ahead).kind
    }

    /// The contextual keyword that a token spells, if it spells one.
    pub(crate) fn keyword(&self, ahead: usize) -> Option<SyntaxKind> {
        self.look(ahead).keyword
    }

    /// Which token closes the bracket that a token is, if one does. For a `<`, it is where the type
    /// arguments end that would start there.
    pub(crate) fn closer(&self, ahead: usize) -> Option<usize> {
        let tokens = self.look(ahead).to_closer?;
        Some(ahead + usize::try_from(tokens).ok()?)
    }

    /// Which commas are in the parentheses that a token opens.
    pub(crate) fn commas(&self, ahead: usize) -> Commas {
        self.look(ahead).commas
    }

    /// Whether nothing is between a token and the one after it.
    pub(crate) fn is_joined(&self, ahead: usize) -> bool {
        self.look(ahead).range.end() == self.look(ahead + 1).range.start()
    }

    /// Whether a token has a kind, or spells the contextual keyword of that kind.
    pub(crate) fn is(&self, ahead: usize, kind: SyntaxKind) -> bool {
        let token = self.look(ahead);
        token.kind == kind || token.keyword == Some(kind)
    }

    /// Where the next token is.
    pub(crate) fn range(&self) -> TextRange {
        self.look(0).range
    }

    /// How many tokens the next one is, with all that it opens: 1, or a bracket's whole group when
    /// something closes it.
    pub(crate) fn group(&self) -> usize {
        let token = self.look(0);
        let closer = token.to_closer.filter(|_| token.kind != SyntaxKind::Lt);
        let closer = closer.and_then(|tokens| usize::try_from(tokens).ok());
        closer.map_or(1, |closer| closer + 1)
    }

    /// Goes past the next token.
    pub(crate) fn advance(&mut self) {
        self.at += 1;
    }
}

/// Finds what closes each `(`, `[` and `{`. A closing bracket closes the nearest open one of its
/// kind, and leaves those opened after it with nothing that closes them. One that closes nothing is
/// passed over.
fn find_closers(tokens: &mut [Significant]) {
    let mut open: Vec<(SyntaxKind, usize)> = Vec::new();
    // How many of each closing bracket would close something, so that a bracket which closes nothing
    // is known without a search.
    let mut waiting = [0_usize; 3];
    let mut found = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if let Some(closer) = closer_of(token.kind) {
            open.push((closer, index));
            if let Some(count) = bracket(closer).and_then(|bracket| waiting.get_mut(bracket)) {
                *count += 1;
            }
            continue;
        }
        let Some(kind) = bracket(token.kind) else {
            continue;
        };
        while waiting.get(kind).is_some_and(|&count| count > 0)
            && let Some((closer, opener)) = open.pop()
        {
            if let Some(count) = bracket(closer).and_then(|bracket| waiting.get_mut(bracket)) {
                *count -= 1;
            }
            if closer == token.kind {
                found.push((opener, index));
                break;
            }
        }
    }
    for (opener, closer) in found {
        if let Some(token) = tokens.get_mut(opener) {
            token.to_closer = u32::try_from(closer - opener).ok();
        }
    }
}

/// Finds where the type arguments end that would start at each `<` (JLS 4.5.1). Any token that they
/// cannot hold ends the attempt. What is in the parentheses of an annotation among them is jumped over,
/// and has attempts of its own.
fn find_type_arguments(tokens: &mut [Significant]) {
    /// What can be in type arguments, but for `<`, `>`, brackets and annotations.
    const INSIDE: TokenSet = token_sets::PRIMITIVE_TYPE_KEYWORD
        .with(SyntaxKind::VoidKw)
        .with(SyntaxKind::Identifier)
        .with(SyntaxKind::Dot)
        .with(SyntaxKind::Comma)
        .with(SyntaxKind::Question)
        .with(SyntaxKind::ExtendsKw)
        .with(SyntaxKind::SuperKw)
        .with(SyntaxKind::Amp)
        .with(SyntaxKind::At);
    let mut open: Vec<usize> = Vec::new();
    // For each annotation's parentheses around this place, where they end, and how many attempts were
    // open before them.
    let mut around: Vec<(usize, usize)> = Vec::new();
    let mut found = Vec::new();
    // Whether the tokens before this one are an `@` and a name.
    let mut is_in_annotation = false;
    for (index, token) in tokens.iter().enumerate() {
        let next = tokens.get(index + 1).map(|token| token.kind);
        let floor = match around.last() {
            Some(&(end, before)) if end == index => {
                around.pop();
                open.truncate(before);
                continue;
            }
            Some(&(_, before)) => before,
            None => 0,
        };
        let was_in_annotation = is_in_annotation;
        is_in_annotation = match token.kind {
            SyntaxKind::At => true,
            SyntaxKind::Dot => was_in_annotation,
            // A word after another starts a type.
            SyntaxKind::Identifier => was_in_annotation && next != Some(SyntaxKind::Identifier),
            _ => false,
        };
        match token.kind {
            SyntaxKind::Lt => open.push(index),
            SyntaxKind::Gt => {
                if open.len() > floor
                    && let Some(opener) = open.pop()
                {
                    found.push((opener, index));
                }
            }
            SyntaxKind::LParen if was_in_annotation && token.to_closer.is_some() => {
                let end = token
                    .to_closer
                    .and_then(|tokens| usize::try_from(tokens).ok());
                around.push((index + end.unwrap_or(0), open.len()));
            }
            SyntaxKind::LBracket if next == Some(SyntaxKind::RBracket) => {}
            SyntaxKind::RBracket
                if index
                    .checked_sub(1)
                    .and_then(|before| tokens.get(before))
                    .is_some_and(|before| before.kind == SyntaxKind::LBracket) => {}
            kind if INSIDE.contains(kind) => {}
            _ => open.truncate(floor),
        }
    }
    for (opener, closer) in found {
        if let Some(token) = tokens.get_mut(opener) {
            token.to_closer = u32::try_from(closer - opener).ok();
        }
    }
}

/// Finds which commas are in each pair of parentheses.
fn find_commas(tokens: &mut [Significant]) {
    /// How many joined `>` make one token at most (JLS 3.12).
    const LONGEST: usize = 3;
    // Where each pair that is open starts and ends.
    let mut open: Vec<(usize, usize)> = Vec::new();
    // The last `<` that no `>` comes after.
    let mut less = None;
    // How many `>` are joined to the next token.
    let mut joined = 0;
    for index in 0..tokens.len() {
        let Some(&token) = tokens.get(index) else {
            return;
        };
        match token.kind {
            SyntaxKind::LParen => {
                let closer = token.to_closer.and_then(|to| usize::try_from(to).ok());
                open.extend(closer.map(|closer| (index, index + closer)));
            }
            SyntaxKind::RParen => {
                open.pop_if(|&mut (_, last)| last == index);
            }
            SyntaxKind::Lt => less = Some(index),
            SyntaxKind::Gt => {
                joined += 1;
                let next = tokens.get(index + 1);
                let next = next.filter(|next| next.range.start() == token.range.end());
                match next.map(|next| next.kind) {
                    Some(SyntaxKind::Gt) => continue,
                    Some(SyntaxKind::GtEq) => {}
                    _ if joined % LONGEST == 1 => less = None,
                    _ => {}
                }
                joined = 0;
            }
            SyntaxKind::Comma => {
                if let Some(&(first, _)) = open.last()
                    && let Some(opener) = tokens.get_mut(first)
                {
                    if less.is_none_or(|less| less < first) {
                        opener.commas = Commas::Others;
                    } else if opener.commas == Commas::None {
                        opener.commas = Commas::AfterLess;
                    }
                }
            }
            _ => {}
        }
    }
}

/// Finds each `non-sealed` (JLS 3.9), which is three tokens with nothing between them, and gives its
/// keyword to the first.
fn find_non_sealed(tokens: &mut [Significant], text: &SourceText, version: JavaVersion) {
    for start in 0..tokens.len() {
        let Some([non, minus, sealed]) = tokens.get(start..start + 3) else {
            return;
        };
        let is_it = minus.kind == SyntaxKind::Minus
            && sealed.keyword == Some(SyntaxKind::SealedKw)
            && non.kind == SyntaxKind::Identifier
            && non.range.end() == minus.range.start()
            && minus.range.end() == sealed.range.start()
            && text
                .as_str()
                .get(non.range.to_usize())
                .is_some_and(|written| name_text(written, version) == "non");
        if is_it && let Some(non) = tokens.get_mut(start) {
            non.keyword = Some(SyntaxKind::NonSealedKw);
        }
    }
}

fn closer_of(kind: SyntaxKind) -> Option<SyntaxKind> {
    match kind {
        SyntaxKind::LParen => Some(SyntaxKind::RParen),
        SyntaxKind::LBracket => Some(SyntaxKind::RBracket),
        SyntaxKind::LBrace => Some(SyntaxKind::RBrace),
        _ => None,
    }
}

/// A number for each closing bracket.
fn bracket(closer: SyntaxKind) -> Option<usize> {
    match closer {
        SyntaxKind::RParen => Some(0),
        SyntaxKind::RBracket => Some(1),
        SyntaxKind::RBrace => Some(2),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferrocup_java_lexer::lex;

    fn tokens(text: &str, version: JavaVersion) -> Tokens {
        let text = SourceText::from_string(text.to_owned()).unwrap();
        Tokens::new(&text, &lex(&text, version), version)
    }

    #[test]
    fn a_bracket_is_closed_by_the_nearest_one_that_fits() {
        let groups = |text: &str| {
            let mut tokens = tokens(text, JavaVersion::NEWEST);
            let mut groups = Vec::new();
            while tokens.kind(0) != SyntaxKind::Eof {
                groups.push(tokens.group());
                tokens.advance();
            }
            groups
        };
        assert_eq!(groups("(a)"), [3, 1, 1]);
        assert_eq!(groups("({[]})"), [6, 4, 2, 1, 1, 1]);
        assert_eq!(groups("()()"), [2, 1, 2, 1]);
        // Nothing closes the `[`, and the `(` is closed all the same.
        assert_eq!(groups("([)"), [3, 1, 1]);
        assert_eq!(groups("(]"), [1, 1]);
        assert_eq!(groups("(])"), [3, 1, 1]);
        assert_eq!(groups(")("), [1, 1]);
        assert_eq!(groups("({)}"), [3, 1, 1, 1]);
    }

    #[test]
    fn type_arguments_end_where_nothing_else_can_be_in_them() {
        // Which `>` each `<` has, as its number among the tokens.
        let ends = |text: &str| {
            let mut tokens = tokens(text, JavaVersion::NEWEST);
            let mut ends = Vec::new();
            while tokens.kind(0) != SyntaxKind::Eof {
                if tokens.kind(0) == SyntaxKind::Lt {
                    ends.push(tokens.closer(0).map(|closer| tokens.position() + closer));
                    assert_eq!(tokens.group(), 1);
                }
                tokens.advance();
            }
            ends
        };
        assert_eq!(ends("a<b>"), [Some(3)]);
        assert_eq!(ends("a<b<c>>"), [Some(6), Some(5)]);
        assert_eq!(ends("a<b.c, ? extends d[], int>"), [Some(13)]);
        assert_eq!(ends("a<@b(c < d) e>"), [Some(10), None]);
        assert_eq!(ends("a<@b(c<d>e) f>"), [Some(12), Some(8)]);
        assert_eq!(ends("a<@b.c(1) d>"), [Some(10)]);
        assert_eq!(ends("a<@b c<d>>"), [Some(8), Some(7)]);
        for text in [
            "a<b",
            "a<1>",
            "a<b[1]>",
            "a<b(c)>",
            "a<@b c(d)>",
            "a<b;>",
            "a<b>=c",
        ] {
            assert_eq!(ends(text), [None], "{text}");
        }
        assert_eq!(ends("a<b+c<d>"), [None, Some(7)]);
        assert_eq!(ends("a<@b(c>d) e"), [None]);
    }

    #[test]
    fn a_word_is_a_keyword_and_a_name() {
        let tokens = tokens("module _ a", JavaVersion::JAVA_9);
        for kind in [SyntaxKind::Identifier, SyntaxKind::ModuleKw] {
            assert!(tokens.is(0, kind));
        }
        assert!(!tokens.is(0, SyntaxKind::RecordKw));
        assert!(tokens.is(1, SyntaxKind::Underscore));
        assert!(!tokens.is(2, SyntaxKind::Underscore));
        assert!(tokens.is(3, SyntaxKind::Eof) && tokens.is(9, SyntaxKind::Eof));
    }

    #[test]
    fn non_sealed_is_three_tokens_with_nothing_between_them() {
        let is_it = |text: &str| tokens(text, JavaVersion::NEWEST).is(0, SyntaxKind::NonSealedKw);
        assert!(is_it("non-sealed"));
        let escaped = ["non", "-", "se\\", "u0061led"].concat();
        assert!(is_it(&escaped));
        for text in [
            "non -sealed",
            "non- sealed",
            "non-/**/sealed",
            "non-seal",
            "no-sealed",
            "non",
        ] {
            assert!(!is_it(text), "{text}");
        }
    }

    #[test]
    fn an_underscore_is_only_a_name_at_java_8() {
        let tokens = tokens("_", JavaVersion::JAVA_8);
        assert!(tokens.is(0, SyntaxKind::Identifier));
        assert!(!tokens.is(0, SyntaxKind::Underscore));
    }

    #[test]
    fn the_commas_of_parentheses_are_known() {
        for (text, expected) in [
            ("(a)", Commas::None),
            ("(a, b)", Commas::Others),
            ("(a(b, c))", Commas::None),
            ("(a(b), c)", Commas::Others),
            ("(a[b, c])", Commas::Others),
            ("(a { b, c })", Commas::Others),
            ("(a<b, c>)", Commas::AfterLess),
            ("(a<b, c<d>>)", Commas::AfterLess),
            ("(a<b<c, d>, e>)", Commas::Others),
            ("(a<b, c>, d)", Commas::Others),
            ("(a < b, c)", Commas::AfterLess),
            ("(a <= b, c)", Commas::Others),
            // Joined `>` are other tokens, of three at most.
            ("(a<b<c<d>>, e>)", Commas::AfterLess),
            ("(a<b<c<d> >, e>)", Commas::Others),
            ("(a<b<c<d<e>>>, f>)", Commas::AfterLess),
            ("(a<b<c<d<e<f>>>>, g>)", Commas::Others),
            ("(a<b<c<d<e<f<g>>>>>, h>)", Commas::AfterLess),
            ("(a < b >= c, d)", Commas::AfterLess),
            ("(a < b >>= c, d)", Commas::AfterLess),
            ("(a < b > = c, d)", Commas::Others),
            // A `<` and a `>` in other parentheses count, and one before the parentheses does not.
            ("(a(b < c), d)", Commas::AfterLess),
            ("(a < b, c(d > e), f)", Commas::Others),
            ("(a<@B(c, d) e>)", Commas::None),
            ("(a<@B(c > d) e, f>)", Commas::Others),
            // Nothing closes the first of these.
            ("(a, b", Commas::None),
            ("(a { b, c ) }", Commas::Others),
        ] {
            assert_eq!(
                tokens(text, JavaVersion::NEWEST).commas(0),
                expected,
                "{text}"
            );
        }
    }

    #[test]
    fn a_comma_does_not_see_what_is_before_its_parentheses() {
        let tokens = tokens("a < (b, c)", JavaVersion::NEWEST);
        assert_eq!(tokens.commas(2), Commas::Others);
    }

    #[test]
    fn every_look_is_counted() {
        let mut tokens = tokens("(a) b", JavaVersion::NEWEST);
        assert_eq!(tokens.looks(), 0);
        tokens.kind(0);
        tokens.is(7, SyntaxKind::Semi);
        tokens.range();
        tokens.group();
        assert_eq!(tokens.looks(), 4);
        tokens.advance();
        assert_eq!((tokens.looks(), tokens.position()), (4, 1));
    }
}
