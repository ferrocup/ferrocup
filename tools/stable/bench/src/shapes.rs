//! The shapes: short units of Java, written for Ferrocup, that a rule repeats to a size.
//!
//! A unit is a file in `units/`, or is made here. Each `_N_` in it becomes the number of the repeat,
//! so that names differ. A change to a shape is a change of its own, as the design document says,
//! because the earlier numbers for it no longer compare.

use std::fmt::Write as _;
use std::sync::Arc;

use ferrocup_java_lexer::{TokenKind, lex};
use ferrocup_java_parser::{NESTING_LIMIT, parse};
use ferrocup_java_syntax::WalkEvent;
use ferrocup_java_version::JavaVersion;
use ferrocup_text::SourceText;

/// What a unit has where the number of the repeat goes.
const NUMBER: &str = "_N_";

/// How many operators, and how many calls, the unit of [`Shape::Chain`] has in a row.
const CHAIN: usize = 10_000;

/// Which tokens [`Shape::Broken`] loses: one of each this many, not counting whitespace and comments.
const BROKEN_STEP: usize = 101;

/// Java text that holds one kind of cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Ordinary code.
    Members,
    /// The syntax of the newer versions of Java.
    Modern,
    /// Comments of each kind, and little else.
    Comments,
    /// Documentation comments in Markdown.
    Markdown,
    /// Strings, text blocks, characters and numbers.
    Literals,
    /// [`Shape::Members`] with each letter of its names as a Unicode escape.
    Escapes,
    /// Names and strings in letters outside ASCII.
    NonAscii,
    /// Places where the parser looks ahead.
    Lookahead,
    /// Blocks, parentheses and lambdas, each nested to one level under the limit.
    Nested,
    /// One expression of many operators, and one of many calls.
    Chain,
    /// [`Shape::Members`] with a token removed at a fixed step.
    Broken,
}

/// How large a shape is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// One unit.
    Unit,
    /// As many units as reach 256 KiB.
    Small,
    /// As many units as reach 1 MiB.
    Large,
}

impl Size {
    fn bytes(self) -> usize {
        match self {
            Self::Unit => 1,
            Self::Small => 256 * 1024,
            Self::Large => 1024 * 1024,
        }
    }
}

impl Shape {
    /// Every shape.
    pub const ALL: [Self; 11] = [
        Self::Members,
        Self::Modern,
        Self::Comments,
        Self::Markdown,
        Self::Literals,
        Self::Escapes,
        Self::NonAscii,
        Self::Lookahead,
        Self::Nested,
        Self::Chain,
        Self::Broken,
    ];

    /// The name of the input that this shape gives at a size.
    pub fn input_name(self, size: Size) -> String {
        let shape = match self {
            Self::Members => "members",
            Self::Modern => "modern",
            Self::Comments => "comments",
            Self::Markdown => "markdown",
            Self::Literals => "literals",
            Self::Escapes => "escapes",
            Self::NonAscii => "non-ascii",
            Self::Lookahead => "lookahead",
            Self::Nested => "nested",
            Self::Chain => "chain",
            Self::Broken => "broken",
        };
        let size = match size {
            Size::Unit => "unit",
            Size::Small => "256k",
            Size::Large => "1m",
        };
        format!("{shape}-{size}")
    }

    /// The text of the shape at a size.
    ///
    /// # Errors
    ///
    /// When the unit of [`Shape::Nested`] cannot be made as deep as the limit allows.
    pub fn build(self, size: Size) -> Result<String, String> {
        let unit = self.unit()?;
        let mut text = String::new();
        for number in 0_u32.. {
            let repeat = unit.replace(NUMBER, &number.to_string());
            text.push_str(&match self {
                Self::Escapes => with_escaped_names(repeat)?,
                _ => repeat,
            });
            if text.len() >= size.bytes() {
                break;
            }
        }
        if self == Self::Broken {
            return without_some_tokens(text);
        }
        Ok(text)
    }

    fn unit(self) -> Result<String, String> {
        let unit = match self {
            Self::Members | Self::Escapes | Self::Broken => include_str!("units/members.java"),
            Self::Modern => include_str!("units/modern.java"),
            Self::Comments => include_str!("units/comments.java"),
            Self::Markdown => include_str!("units/markdown.java"),
            Self::Literals => include_str!("units/literals.java"),
            Self::NonAscii => include_str!("units/non_ascii.java"),
            Self::Lookahead => include_str!("units/lookahead.java"),
            Self::Nested => return nested(),
            Self::Chain => return Ok(chain()),
        };
        Ok(unit.to_owned())
    }
}

/// The text of a shape as the lexer and the parser take it.
///
/// # Errors
///
/// When the text is one that no file may have.
pub fn source(text: String) -> Result<Arc<SourceText>, String> {
    let text = SourceText::from_string(text);
    text.map(Arc::new)
        .map_err(|error| format!("a shape is no text of a file: {error}"))
}

/// Each ASCII letter of each name as a Unicode escape (JLS 3.3).
fn with_escaped_names(text: String) -> Result<String, String> {
    // Written as a character, so that no tool on the way takes it for an escape.
    let backslash = char::from(0x5c);
    let text = source(text)?;
    let mut escaped = String::new();
    for token in lex(&text, JavaVersion::NEWEST).tokens {
        let written = text.as_str().get(token.range.to_usize());
        for letter in written.unwrap_or_default().chars() {
            if token.kind == TokenKind::Identifier && letter.is_ascii_alphabetic() {
                escaped.push(backslash);
                _ = write!(escaped, "u{:04x}", u32::from(letter));
            } else {
                escaped.push(letter);
            }
        }
    }
    Ok(escaped)
}

fn without_some_tokens(text: String) -> Result<String, String> {
    let text = source(text)?;
    let mut broken = String::new();
    let mut count = 0;
    for token in lex(&text, JavaVersion::NEWEST).tokens {
        if !is_blank_or_comment(token.kind) {
            count += 1;
            if count % BROKEN_STEP == 0 {
                continue;
            }
        }
        broken.push_str(
            text.as_str()
                .get(token.range.to_usize())
                .unwrap_or_default(),
        );
    }
    Ok(broken)
}

fn is_blank_or_comment(kind: TokenKind) -> bool {
    matches!(
        kind,
        TokenKind::Whitespace
            | TokenKind::LineTerminator
            | TokenKind::LineComment
            | TokenKind::DocLineComment
            | TokenKind::BlockComment
            | TokenKind::DocComment
    )
}

fn chain() -> String {
    let operators = " + b".repeat(CHAIN);
    let calls = ".c()".repeat(CHAIN);
    format!("class Chain_N_ {{\n    int sum = a{operators};\n    Object last = b{calls};\n}}\n\n")
}

/// What nests: what is before it, what opens a level, what is inside, what closes a level, and what
/// is after it.
const NESTS: [[&str; 5]; 3] = [
    ["class Blocks_N_ { ", "{", "", "}", " }\n"],
    ["class Parentheses_N_ { int a = ", "(", "b", ")", "; }\n"],
    ["class Lambdas_N_ { Object a = ", "b -> ", "c", "", "; }\n"],
];

fn nested() -> Result<String, String> {
    let mut unit = String::new();
    for [before, open, inside, close, after] in NESTS {
        let nest = |levels: usize| {
            let (open, close) = (open.repeat(levels), close.repeat(levels));
            format!("{before}{open}{inside}{close}{after}")
        };
        // Each level adds as much to the depth as the one before it. The last level under the limit is
        // for an error node.
        let (once, again) = (depth(nest(5))?, depth(nest(6))?);
        let left = (NESTING_LIMIT - 1).checked_sub(once);
        let more = left.and_then(|left| left.checked_div(again.checked_sub(once)?));
        let more = more.ok_or("a nest does not get deeper with each level")?;
        unit.push_str(&nest(5 + more));
    }
    unit.push('\n');
    Ok(unit)
}

/// How many levels the tree of a text has.
fn depth(text: String) -> Result<usize, String> {
    let parsed = parse(&source(text)?, JavaVersion::NEWEST).map_err(|error| error.to_string())?;
    let (mut depth, mut deepest) = (0_usize, 0);
    for event in parsed.tree.root().walk() {
        match event {
            WalkEvent::Enter(_) => depth += 1,
            WalkEvent::Leave(_) => depth -= 1,
        }
        deepest = deepest.max(depth);
    }
    Ok(deepest)
}

#[cfg(test)]
mod tests {
    use expect_test::expect;
    use ferrocup_java_parser::{STACK_SIZE, SyntaxErrorKind};

    use super::*;
    use crate::record::Fingerprint;

    /// Runs a test on a thread with the stack that the parser needs.
    fn on_a_large_stack(test: fn()) {
        let thread = std::thread::Builder::new().stack_size(STACK_SIZE);
        thread.spawn(test).unwrap().join().unwrap();
    }

    #[test]
    fn a_shape_is_the_same_text_each_time_it_is_built() {
        let mut lines = Vec::new();
        for shape in Shape::ALL {
            for size in [Size::Small, Size::Large] {
                let text = shape.build(size).unwrap();
                if size == Size::Small {
                    assert_eq!(shape.build(size).unwrap(), text);
                }
                let print = Fingerprint::of([text.as_str()]);
                let name = shape.input_name(size);
                lines.push(format!("{name} {} {:016x}", print.bytes, print.hash));
            }
        }
        // A new text here means that the earlier numbers for the shape no longer compare.
        expect![[r"
            members-256k 263098 1ab4bc608157e646
            members-1m 1049494 a63e57f37abee568
            modern-256k 262436 e2347d4c4bccf682
            modern-1m 1049522 b6d08f1297635a54
            comments-256k 263284 e0d8a381b299e7e8
            comments-1m 1048744 ec6401693444a70a
            markdown-256k 263562 33653b0bf39e6ee0
            markdown-1m 1049704 9a86b097fdfc15f7
            literals-256k 262551 3b63c7a9c2447576
            literals-1m 1049435 d7d166098ae9b589
            escapes-256k 262792 4bbe6cde839366f5
            escapes-1m 1052336 a36ed2126d674cf3
            non-ascii-256k 262186 a41bf049d87d14d7
            non-ascii-1m 1049466 13a247fc93487de4
            lookahead-256k 263050 0f841f1e3a842036
            lookahead-1m 1049606 588d25d0b7abded0
            nested-256k 270900 2d8cfb9009ea14f4
            nested-1m 1056648 69de171a9f9f4edf
            chain-256k 320224 ccb0a6bdee84697f
            chain-1m 1120788 405f130763275765
            broken-256k 261427 1318129d77895d8b
            broken-1m 1042943 5f0a779bd355e987"]]
        .assert_eq(&lines.join("\n"));
    }

    #[test]
    fn a_unit_has_no_syntax_error_unless_it_is_broken() {
        on_a_large_stack(|| {
            for shape in Shape::ALL {
                let text = source(shape.build(Size::Unit).unwrap()).unwrap();
                let errors = parse(&text, JavaVersion::NEWEST).unwrap().errors;
                if shape == Shape::Broken {
                    assert_ne!(errors.len(), 0);
                    let mut kinds = errors.iter().map(|error| error.kind);
                    assert!(kinds.all(|kind| kind != SyntaxErrorKind::TooDeep));
                } else {
                    assert_eq!(errors, [], "{shape:?}");
                }
            }
        });
    }

    #[test]
    fn a_nest_is_one_level_under_the_limit() {
        on_a_large_stack(|| {
            assert_eq!(depth(nested().unwrap()), Ok(NESTING_LIMIT - 1));
        });
    }

    #[test]
    fn each_letter_of_a_name_is_an_escape_and_nothing_else_is() {
        let members = Shape::Members.build(Size::Unit).unwrap();
        let text = source(members.clone()).unwrap();
        let tokens = lex(&text, JavaVersion::NEWEST).tokens;
        let names = tokens.iter().filter(|t| t.kind == TokenKind::Identifier);
        let names = names.filter_map(|name| members.get(name.range.to_usize()));
        let names: String = names.collect();
        let letters = names.chars().filter(char::is_ascii_alphabetic).count();
        assert!(letters > 100);

        let escaped = Shape::Escapes.build(Size::Unit).unwrap();
        let backslash = char::from(0x5c);
        assert_eq!(escaped.matches(backslash).count(), letters);
        assert_eq!(escaped.matches(&format!("{backslash}u00")).count(), letters);
        // Five more bytes for each letter.
        assert_eq!(escaped.len(), members.len() + 5 * letters);
    }

    #[test]
    fn each_repeat_has_a_number_of_its_own() {
        let text = Shape::Members.build(Size::Small).unwrap();
        assert!(!text.contains(NUMBER));
        for class in ["class Prices0<", "class Prices1<", "class Prices20<"] {
            assert_eq!(text.matches(class).count(), 1, "{class}");
        }
    }
}
