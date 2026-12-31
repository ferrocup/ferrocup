//! Compares Ferrocup with javac, on the Java files in `tests/javac`.
//!
//! Beside each file is what the javac of each version gave for it, which `just record-javac` writes.
//! `just javac` checks that it still does. The design document is `docs/design/javac-comparison.md`.
#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::string_slice,
    reason = "a test stops at an answer that it cannot read"
)]
#![expect(
    clippy::disallowed_methods,
    clippy::print_stdout,
    reason = "a test reads its inputs, and says how many it compared"
)]

mod answers;
mod broken;
mod corpus;
mod differences;
mod documentation;
mod expressions;
mod modules;
mod statements;
mod tokens;
mod trees;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use ferrocup_java_lexer::{LexErrorKind, TokenKind, lex};
use ferrocup_java_parser::{
    Construct, Expected, Parsed, PreviewConstruct, Rule, SyntaxError, SyntaxErrorKind, parse,
};
use ferrocup_java_syntax::ast::{FieldDecl, Modifiers, RecordPattern, TypedNode as _};
use ferrocup_java_syntax::{SyntaxElement, SyntaxKind, SyntaxNode, SyntaxToken, SyntaxTree};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::{Offset, SourceText, TextRange};

use answers::{Answer, Status, Token, Tree};
use differences::Difference;
use tokens::{javac_range, translated};

/// The versions at which every input is compared.
const COMPARED_VERSIONS: [u8; 6] = [8, 11, 17, 21, 25, 27];

/// The build of the JDK that answers for each version.
const PINS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/jdks.txt");

/// The inputs for which only one of the lexers reports an error at the first place where one does, which
/// one, and at which versions. Both sides refuse each of these files all the same.
const ONE_SIDED: &[(&str, StoppedBy, &[u8])] = &[
    // Ferrocup's parser reports it.
    ("escaped-ctrl-z-after-a-semicolon", StoppedBy::Javac, &[27]),
    ("escaped-ctrl-z-alone", StoppedBy::Javac, &[27]),
    ("escaped-ctrl-z-at-the-end", StoppedBy::Javac, &[27]),
    ("long-escaped-ctrl-z-alone", StoppedBy::Javac, &[27]),
    ("two-dots", StoppedBy::Javac, &COMPARED_VERSIONS),
    // javac's parser reports it.
    ("not-octal", StoppedBy::Ferrocup, &COMPARED_VERSIONS),
    // The error of javac's scanner is another one, right after it.
    (
        "not-binary-before-a-stray-character",
        StoppedBy::Ferrocup,
        &COMPARED_VERSIONS,
    ),
    // The same, at the versions whose javac accepts the literal. Both sides refuse the file.
    (
        "large-character-before-a-stray-character",
        StoppedBy::Ferrocup,
        &[17, 21],
    ),
    (
        "not-octal-before-a-stray-character",
        StoppedBy::Ferrocup,
        &COMPARED_VERSIONS,
    ),
    // The error of javac's scanner at Java 8 and 11 is another one, after it.
    (
        "not-octal-before-a-later-escape",
        StoppedBy::Ferrocup,
        &COMPARED_VERSIONS,
    ),
    // That of javac's scanner is another one here too, and makes a token of the kind `ERROR`.
    (
        "not-octal-before-an-unclosed-string",
        StoppedBy::Ferrocup,
        &COMPARED_VERSIONS,
    ),
];

/// Whose lexer reports an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum StoppedBy {
    Ferrocup,
    Javac,
    Both,
}

/// What a comparison of one file at one version comes to.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// The two agree, but for the differences that are listed, each as often as it applied.
    Agrees {
        applied: Vec<Difference>,
        /// Whose lexer reports an error, if one does. The tokens after it may not have been compared.
        stopped_by: Option<StoppedBy>,
    },
    /// It could not be compared, and why.
    LeftOut(&'static str),
    /// They part, and where.
    Differs(String),
}

/// Compares what Ferrocup reads with what javac does.
fn compare(bytes: &[u8], answer: &Answer<'_>) -> Outcome {
    match differences(bytes, answer) {
        Ok(outcome) => outcome,
        Err(difference) => Outcome::Differs(difference),
    }
}

fn differences(bytes: &[u8], answer: &Answer<'_>) -> Result<Outcome, String> {
    let Ok(text) = SourceText::from_bytes(bytes.to_vec()) else {
        return Ok(Outcome::LeftOut("Ferrocup refuses it before it is lexed"));
    };
    if matches!(answer.status, Status::NotUtf8 | Status::Unreadable) {
        return Err(format!(
            "Ferrocup reads the file, and javac's side says {:?}",
            answer.status
        ));
    }
    let text = Arc::new(text);
    let parsed = parse(&text, answer.version).map_err(|bug| format!("{bug:?}"))?;
    // Property 1, also where javac has no answer: the tree has every byte.
    let written: String = parsed.tree.tokens().map(SyntaxToken::text).collect();
    if written != text.as_str() {
        return Err("the tree does not have the text of the file".to_owned());
    }
    if let Status::Crashed(_) = answer.status {
        return Ok(Outcome::LeftOut("javac threw"));
    }

    // javac refuses a file for its name, which Ferrocup's parser never sees.
    let mut codes = answer.errors.iter();
    let is_accepted = codes.all(|&code| code == "compiler.err.bad.file.name");
    if (answer.status == Status::Ok) != answer.errors.is_empty() {
        return Err("javac's status and its errors do not go together".to_owned());
    }
    if is_accepted && answer.scanner_error.is_some() {
        return Err("javac accepts it, and its scanner reports an error".to_owned());
    }
    let mut applied = Vec::new();
    match (is_accepted, parsed.errors.first()) {
        (true, None) => compare_accepted(&text, &parsed.tree, answer, &mut applied)?,
        (true, Some(_)) if let Some(differences) = taken_by_javac(&parsed) => {
            applied.extend(differences);
            compare_listed(&text, &parsed.tree, answer, &mut applied)?;
        }
        (true, Some(error)) => {
            let before = text_before_ctrl_z(&text, error, answer.version)
                .and_then(|before| SourceText::from_string(before.to_owned()).ok())
                .map(Arc::new);
            let Some(before) = before else {
                return Err(reports(error));
            };
            // javac reads what is before it as a file, so all of that has to agree.
            let parsed = parse(&before, answer.version).map_err(|bug| format!("{bug:?}"))?;
            if let Some(error) = parsed.errors.first() {
                return Err(reports(error));
            }
            applied.push(Difference::TextAfterCtrlZ);
            compare_accepted(&before, &parsed.tree, answer, &mut applied)?;
        }
        (false, None) => {
            if let Some(difference) = refused_by_javac_alone(&text, &parsed.tree, answer) {
                let stopped_by = compare_rejected(&text, answer, &mut applied)?;
                // Only these two are about what the scanner of javac refuses.
                let is_of_scanner = matches!(
                    difference,
                    Difference::CountOfBackslashes | Difference::EmptyStringWithEscapedQuote
                );
                if stopped_by.is_some() && !is_of_scanner {
                    return Err(format!(
                        "javac's scanner reports an error, which is no part of {}",
                        difference.name()
                    ));
                }
                applied.push(difference);
                return Ok(Outcome::Agrees {
                    applied,
                    stopped_by: None,
                });
            }
            return Err(format!(
                "Ferrocup accepts it, and javac reports {}",
                answer.errors.join(", ")
            ));
        }
        (false, Some(_)) => {
            let stopped_by = compare_rejected(&text, answer, &mut applied)?;
            return Ok(Outcome::Agrees {
                applied,
                stopped_by,
            });
        }
    }
    Ok(Outcome::Agrees {
        applied,
        stopped_by: None,
    })
}

/// The difference that is in a label of a `switch`, which javac refuses and Ferrocup accepts. The first error
/// of javac has to be in the label. Those after it depend on where javac goes on.
fn in_a_label(text: &SourceText, tree: &SyntaxTree, answer: &Answer<'_>) -> Option<Difference> {
    let first_error = answer.first_error?;
    let first_code = answer.errors.first()?;
    let labels = tree.root().descendants().filter(|node| {
        let (start, end) = javac_range(text, node.range(), answer.version);
        node.kind() == SyntaxKind::SwitchLabel && (start..=end).contains(&first_error)
    });
    // A `switch` in a constant has labels of its own.
    let label = labels.last()?;
    let number = answer.version.number();
    let of_an_item = label.children().find_map(|item| match item.kind() {
        SyntaxKind::Guard => None,
        SyntaxKind::TypePattern | SyntaxKind::RecordPattern => {
            let mut types = item.descendants();
            types
                .any(|type_| number <= last_that_refuses(type_) && number >= 21)
                .then_some(Difference::TypeOfAPatternInALabel)
        }
        _ => {
            let tokens: Vec<_> = item.tokens().map(SyntaxToken::text).collect();
            let has = |word: &str| tokens.contains(&word);
            let codes = [
                "compiler.err.expected",
                "compiler.err.expected2",
                "compiler.err.illegal.start.of.type",
                "compiler.err.preview.feature.disabled.plural",
            ];
            // Type arguments of a call, or two comparisons with a `?` between them.
            let from_17 = tokens.windows(2).any(|pair| pair == [".", "<"])
                || (has("<") && has("?") && has(">"));
            let from = if from_17 { 17 } else { 19 };
            // What is inside a call, a lambda, a `switch` or a body is read there as anywhere else.
            let is_inside = item.descendants().any(|node| {
                let (start, end) = javac_range(text, node.range(), answer.version);
                let has_own = matches!(
                    node.kind(),
                    SyntaxKind::Arguments
                        | SyntaxKind::LambdaExpr
                        | SyntaxKind::SwitchExpr
                        | SyntaxKind::ClassBody
                );
                has_own && start < first_error && first_error < end
            });
            let is_it = codes.contains(first_code) && !is_inside;
            (number >= from && (from_17 || has("(")) && is_it)
                .then_some(Difference::ConstantLikeAPattern)
        }
    });
    if of_an_item.is_some() {
        return of_an_item;
    }
    if matches!(number, 21 | 22)
        && let Some(pattern) = label.children().find_map(RecordPattern::cast)
        && let Some(guard) = label
            .children()
            .find(|item| item.kind() == SyntaxKind::Guard)
        // Which of these guards javac refuses is a matter of what it looks for in them. The place is narrow.
        && guard.tokens().filter(|token| !token.kind().is_skipped()).nth(1).map(SyntaxToken::text)
            == Some("(")
        && let Some(places) = places_of_a_call(text, pattern, answer.version)
        && places.contains(&(*first_code, first_error))
    {
        return Some(Difference::GuardAfterARecordPattern);
    }
    None
}

/// The errors, one of which is the first when javac takes a record pattern for a call: at the end of the first
/// type that has a name after it, at the name after a primitive type or after a qualified one with an
/// annotation, or at the start of the first component.
fn places_of_a_call(
    text: &SourceText,
    pattern: RecordPattern<'_>,
    version: JavaVersion,
) -> Option<[(&'static str, u32); 4]> {
    let mut patterns = pattern.syntax().descendants();
    let component = patterns.find(|node| node.kind() == SyntaxKind::TypePattern)?;
    let mut parts = component.children();
    let type_ = parts.find(|node| node.kind() != SyntaxKind::Modifiers)?;
    let (name, _) = javac_range(text, component.last_token().range(), version);
    let (_, end) = javac_range(text, type_.range(), version);
    let (start, _) = javac_range(text, component.range(), version);
    Some([
        ("compiler.err.expected2", end),
        ("compiler.err.dot.class.expected", name),
        ("compiler.err.illegal.start.of.expr", start),
        ("compiler.err.illegal.start.of.expr", name),
    ])
}

/// Whether modifiers hold a word, and not annotations alone.
fn has_word(modifiers: SyntaxNode<'_>) -> bool {
    modifiers
        .children_with_tokens()
        .any(|part| matches!(part, SyntaxElement::Token(token) if !token.kind().is_skipped()))
}

/// Whether the first error of javac is at the type of a field outside every class which declares several, at
/// Java 25 and without a value of the first, or has brackets after its first name.
fn fields_outside_a_class(text: &SourceText, tree: &SyntaxTree, answer: &Answer<'_>) -> bool {
    let mut fields = tree.root().children().filter_map(FieldDecl::cast);
    answer.errors.first() == Some(&"compiler.err.class.method.or.field.expected")
        && fields.any(|field| {
            let mut names = field.variable_declarators();
            let (Some(type_), Some(first)) = (field.declared_type(), names.next()) else {
                return false;
            };
            let (start, _) = javac_range(text, type_.syntax().range(), answer.version);
            let is_refused = first.dimensions().next().is_some()
                || (answer.version == JavaVersion::JAVA_25
                    && first.initializer().is_none()
                    && names.next().is_some());
            is_refused && answer.first_error == Some(start)
        })
}

/// The last version whose javac refuses a type in a pattern without a modifier, or 0.
fn last_that_refuses(type_: SyntaxNode<'_>) -> u8 {
    let pattern = type_.parent();
    let modifiers = pattern.and_then(|pattern| pattern.children().find_map(Modifiers::cast));
    if let Some(modifiers) = modifiers {
        // Inside a record pattern an annotation alone changes nothing.
        let around = pattern.and_then(SyntaxNode::parent).map(SyntaxNode::kind);
        if around == Some(SyntaxKind::SwitchLabel) || has_word(modifiers.syntax()) {
            return 0;
        }
    }
    let mut parts: Vec<_> = type_.children().collect();
    if type_.kind() == SyntaxKind::ClassType {
        // Only what comes before a `.` counts.
        parts.pop();
    }
    let has_arguments = parts.iter().any(|part| part.last_token().text() == ">");
    match type_.kind() {
        SyntaxKind::ArrayType if has_arguments => 26,
        SyntaxKind::ClassType if has_arguments => 23,
        _ => 0,
    }
}

/// The first parameter of a lambda, when it has type arguments right before its name and brackets after
/// it, as in `(A<B> c[]) -> d`: the range of its type.
fn type_before_late_brackets(parameters: SyntaxNode<'_>) -> Option<TextRange> {
    let first = parameters
        .children()
        .next()
        .filter(|first| first.kind() == SyntaxKind::Parameter);
    // An annotation alone changes nothing.
    let is_left_out =
        |part: &SyntaxNode<'_>| part.kind() == SyntaxKind::Modifiers && !has_word(*part);
    let mut parts = first?.children().filter(|part| !is_left_out(part));
    let type_ = parts.next()?;
    let has_arguments = type_.kind() == SyntaxKind::ClassType && type_.last_token().text() == ">";
    (has_arguments && parts.any(|part| part.kind() == SyntaxKind::Dimension)).then(|| type_.range())
}

/// The difference of a file whose first declaration has a `;` before it, when it is a record, or from Java 25
/// a field or a method, and the only error of javac is at the first such `;`. When an import comes after that
/// `;`, the error is about the import, and is right.
fn declared_after_a_semicolon(
    text: &SourceText,
    tree: &SyntaxTree,
    answer: &Answer<'_>,
) -> Option<Difference> {
    let is_import = |kind| matches!(kind, SyntaxKind::PackageDecl | SyntaxKind::ImportDecl);
    let mut children = tree.root().children().peekable();
    let mut last_import = None;
    while let Some(import) = children.next_if(|node| is_import(node.kind())) {
        last_import = Some(import);
    }
    let declaration = children.next()?;
    let (difference, from) = match declaration.kind() {
        SyntaxKind::RecordDecl => (Difference::RecordAfterASemicolon, JavaVersion::JAVA_21),
        SyntaxKind::FieldDecl | SyntaxKind::MethodDecl => {
            (Difference::MemberAfterASemicolon, JavaVersion::JAVA_25)
        }
        _ => return None,
    };
    let mut tokens = tree
        .root()
        .children_with_tokens()
        .filter_map(|child| match child {
            SyntaxElement::Token(token) if token.kind() == SyntaxKind::Semi => Some(token.range()),
            _ => None,
        });
    let first = tokens.find(|semicolon| semicolon.start() < declaration.range().start());
    let mut codes = answer.errors.iter();
    // A file with a member outside a class needs a name that can be that of a class.
    let codes = codes
        .by_ref()
        .filter(|&&code| code != "compiler.err.bad.file.name");
    let is_it = answer.version >= from
        && codes.eq(&["compiler.err.extraneous.semicolon"])
        && first.is_some_and(|semicolon| {
            if last_import.is_some_and(|import| import.range().start() > semicolon.start()) {
                return false;
            }
            let (start, _) = javac_range(text, semicolon, answer.version);
            answer.first_error == Some(start)
        });
    is_it.then_some(difference)
}

/// Whether an error is about brackets after the first parameter of a lambda, where all are names and
/// another one follows, as in `(a[], b) -> c`. Ferrocup reads the first as a type.
fn is_brackets_without_a_name(tree: &SyntaxTree, error: &SyntaxError) -> bool {
    let mut lambdas = tree.root().descendants();
    lambdas.any(|node| {
        let mut parameters = node.children();
        let first = parameters.next();
        let Some(first) = first.filter(|_| node.kind() == SyntaxKind::LambdaParameters) else {
            return false;
        };
        let others: Vec<_> = parameters.collect();
        let is_name = |other: &SyntaxNode<'_>| other.kind() == SyntaxKind::InferredParameter;
        let are_names = !others.is_empty() && others.iter().all(is_name);
        // The type is all that the first has, and it is one name with brackets.
        let mut parts = first.children();
        let type_ = parts
            .next()
            .filter(|type_| type_.kind() == SyntaxKind::ArrayType);
        let Some(type_) = type_.filter(|_| parts.next().is_none()) else {
            return false;
        };
        let mut parts = type_.children();
        let Some(name) = parts.next().filter(|name| name.tokens().count() == 1) else {
            return false;
        };
        let has_name_alone = name.kind() == SyntaxKind::ClassType
            && first.kind() == SyntaxKind::Parameter
            && parts.all(|part| part.kind() == SyntaxKind::Dimension);
        let is_it = match error.kind {
            SyntaxErrorKind::Expected {
                expected: Expected::Name,
                found: None,
            } => error.range.start() == first.range().end(),
            SyntaxErrorKind::Invalid(Rule::InferredWithBrackets | Rule::RestrictedTypeName(_)) => {
                error.range == name.range()
            }
            // What the others are does not go with a type.
            SyntaxErrorKind::Invalid(Rule::MixedLambdaParameters) => {
                let mut starts = others.iter().map(|other| other.range().start());
                starts.any(|start| start == error.range.start())
            }
            _ => false,
        };
        are_names && has_name_alone && is_it
    })
}

/// Whether what starts at a place has a `/** */` comment before it with a line that starts with
/// `@deprecated`.
fn is_deprecated_by_a_comment(tree: &SyntaxTree, start: Offset) -> bool {
    let before: Vec<_> = tree
        .tokens()
        .take_while(|token| token.range().start() < start)
        .collect();
    let mut comments = before
        .iter()
        .rev()
        .take_while(|token| token.kind().is_skipped());
    comments.any(|comment| {
        comment.text().strip_prefix("/**").is_some_and(|content| {
            let mut lines = content.split(['\n', '\r', '\u{C}']);
            lines.any(|line| {
                let tag = line.trim_start_matches([' ', '\t', '*']);
                let after = tag.strip_prefix("@deprecated");
                after.is_some_and(|after| !after.starts_with(char::is_alphanumeric))
            })
        })
    })
}

/// Whether javac refuses a file for the modifier that it makes of `@deprecated` in a comment, where no
/// modifier may be.
fn is_refused_for_a_comment(text: &SourceText, tree: &SyntaxTree, answer: &Answer<'_>) -> bool {
    let is_deprecated =
        |node: SyntaxNode<'_>| is_deprecated_by_a_comment(tree, node.range().start());
    let range = |range| javac_range(text, range, answer.version);
    let has_only = |code| answer.errors.iter().all(|&error| error == code);
    let mut nodes = tree.root().descendants();
    match answer.version.number() {
        ..=15 if has_only("compiler.err.mod.not.allowed.here") => nodes.any(|node| {
            let mut tokens = node.tokens();
            let word = tokens.find(|token| token.kind() == SyntaxKind::PackageKw);
            node.kind() == SyntaxKind::PackageDecl
                && is_deprecated(node)
                && word.map(|word| range(word.range()).0) == answer.first_error
        }),
        16..=26 if has_only("compiler.err.record.cant.declare.field.modifiers") => {
            nodes.any(|node| node.kind() == SyntaxKind::RecordComponent && is_deprecated(node))
        }
        17.. => nodes.any(|node| {
            let is_constant = node.parent().map(SyntaxNode::kind) == Some(SyntaxKind::SwitchLabel)
                && !matches!(
                    node.kind(),
                    SyntaxKind::Guard | SyntaxKind::TypePattern | SyntaxKind::RecordPattern
                );
            // It reads a type there: the error is where that should start, or after a name.
            let words = node.tokens().filter(|token| !token.kind().is_skipped());
            let name = words.take_while(|token| {
                matches!(token.kind(), SyntaxKind::Dot | SyntaxKind::Identifier)
            });
            let (start, _) = range(node.range());
            let end = name.last().map(|name| range(name.range()).1);
            let place = match answer.errors.first() {
                Some(
                    &("compiler.err.preview.feature.disabled.plural"
                    | "compiler.err.illegal.start.of.type"
                    | "compiler.err.restricted.type.not.allowed.here"),
                ) => Some(start),
                Some(&"compiler.err.expected") => end,
                _ => None,
            };
            let is_place = place.is_some() && answer.first_error == place;
            is_constant && is_place && is_deprecated(node)
        }),
        _ => false,
    }
}

/// The difference that makes javac refuse a file which Ferrocup accepts.
fn refused_by_javac_alone(
    text: &SourceText,
    tree: &SyntaxTree,
    answer: &Answer<'_>,
) -> Option<Difference> {
    let has_only = |allowed: &[&str]| answer.errors.iter().all(|code| allowed.contains(code));
    let source = text;
    let text = text.as_str();
    match answer.version.number() {
        8 if has_only(&["compiler.err.fp.number.too.large"]) => {
            let mut words = text.split(|character: char| !character.is_ascii_alphanumeric());
            let is_large = words.any(|word| {
                let exponent = word.split_once(['e', 'E']);
                exponent.is_some_and(|(before, exponent)| {
                    before.bytes().all(|byte| byte.is_ascii_digit())
                        && exponent.parse::<u32>().is_ok_and(|exponent| exponent > 38)
                })
            });
            return is_large.then_some(Difference::ExponentAlone);
        }
        13 | 14
            if has_only(&[
                "compiler.err.unclosed.str.lit",
                "compiler.err.premature.eof",
            ]) =>
        {
            return escapes_of(text, "0022")
                .any(|(_, after)| after.starts_with('"') || is_escape(after, "0022"))
                .then_some(Difference::EmptyStringWithEscapedQuote);
        }
        _ => {}
    }
    if is_refused_for_a_comment(source, tree, answer) {
        return Some(Difference::DeprecatedInAComment);
    }
    if let Some(difference) = in_a_label(source, tree, answer) {
        return Some(difference);
    }
    if fields_outside_a_class(source, tree, answer) {
        return Some(Difference::FieldsOutsideAClass);
    }
    if let Some(difference) = declared_after_a_semicolon(source, tree, answer) {
        return Some(difference);
    }
    let mut types = tree
        .root()
        .descendants()
        .filter(|node| node.kind() == SyntaxKind::LambdaParameters);
    if answer.errors.first() == Some(&"compiler.err.expected")
        && types.any(|parameters| {
            type_before_late_brackets(parameters).is_some_and(|type_| {
                let (_, end) = javac_range(source, type_, answer.version);
                answer.first_error == Some(end)
            })
        })
    {
        return Some(Difference::BracketsAfterALambdaParameter);
    }
    let codes = [
        "compiler.err.illegal.esc.char",
        "compiler.err.illegal.unicode.esc",
    ];
    if !has_only(&codes) {
        return None;
    }
    let has_several = |after: &str| after.starts_with("\\\\");
    let is_it = (answer.version >= JavaVersion::JAVA_16
        && (0xD800..=0xDBFF_u32).any(|unit| {
            escapes_of(text, &format!("{unit:04X}")).any(|(_, after)| has_several(after))
        }))
        || (answer.version <= JavaVersion::JAVA_16
            && escapes_of(text, "005c").any(|(_, after)| has_several(after)))
        || (answer.version <= JavaVersion::JAVA_15
            && text
                .match_indices('*')
                .any(|(at, _)| has_several(&text[at + 1..])));
    is_it.then_some(Difference::CountOfBackslashes)
}

/// Where a text has the Unicode escape of a character, and what is after each.
fn escapes_of<'t>(text: &'t str, digits: &str) -> impl Iterator<Item = (usize, &'t str)> {
    let escape = format!("\\u{digits}");
    text.match_indices('\\')
        .filter_map(move |(at, _)| Some((at, text[at..].strip_prefix(escape.as_str())?)))
}

fn is_escape(text: &str, digits: &str) -> bool {
    text.starts_with(&format!("\\u{digits}"))
}

/// The differences that the errors of Ferrocup's parser are, in a file that javac accepts.
fn taken_by_javac(parsed: &Parsed) -> Option<Vec<Difference>> {
    let first = taken(&parsed.tree, parsed.errors.first()?)?;
    if reads_another_way(&parsed.errors) {
        return Some(vec![first]);
    }
    let errors = parsed.errors.iter();
    errors.map(|error| taken(&parsed.tree, error)).collect()
}

/// Whether Ferrocup reads what the first error is about in another way than javac, so that the errors
/// after it come from that one.
fn reads_another_way(errors: &[SyntaxError]) -> bool {
    errors.first().is_some_and(|error| {
        matches!(
            error.kind,
            SyntaxErrorKind::Invalid(Rule::NotAStatement | Rule::NotAResource)
                | SyntaxErrorKind::NeedsVersion {
                    construct: Construct::SwitchRule | Construct::PatternInSwitch,
                    ..
                }
        )
    })
}

/// The difference that an error is, in a file that javac accepts.
fn taken(tree: &SyntaxTree, error: &SyntaxError) -> Option<Difference> {
    if is_brackets_without_a_name(tree, error) {
        return Some(Difference::BracketsWithoutAName);
    }
    let start = error.range.start();
    let at = |kind| {
        let mut nodes = tree.root().descendants();
        nodes.any(|node| node.kind() == kind && node.range().start() == start)
    };
    let mut rest = tree
        .tokens()
        .filter(|token| !token.kind().is_skipped() && token.range().start() >= start);
    match error.kind {
        SyntaxErrorKind::Expected {
            expected: Expected::Type,
            found: None,
        } => {
            let mut nodes = tree.root().descendants();
            let is_in_lambda = nodes.any(|node| {
                node.kind() == SyntaxKind::LambdaParameters
                    && node.range().start() < start
                    && start < node.range().end()
            });
            let is_it = is_in_lambda && rest.next()?.text() == ",";
            is_it.then_some(Difference::MissingLambdaParameter)
        }
        SyntaxErrorKind::Invalid(Rule::NotAStatement | Rule::NotAResource)
            if at(SyntaxKind::LambdaExpr) =>
        {
            Some(Difference::LambdaAsAType)
        }
        SyntaxErrorKind::Invalid(Rule::NotAStatement) => {
            let mut nodes = tree.root().descendants();
            let is_labeled = nodes.any(|node| {
                let parent = node.parent().map(SyntaxNode::kind);
                node.range().start() == start && parent == Some(SyntaxKind::LabeledStmt)
            });
            let first = rest.next()?.text();
            if first == "this" {
                return (rest.next()?.text() == ":").then_some(Difference::ThisAsALabel);
            }
            let is_it = is_labeled && rest.any(|token| token.text() == "<");
            is_it.then_some(Difference::ComparisonAfterALabel)
        }
        SyntaxErrorKind::Invalid(Rule::ModifierOfInitializer) => {
            let mut nodes = tree.root().descendants();
            let is_default = |node: SyntaxNode<'_>| {
                let mut before = node.tokens().take_while(|token| token.text() != "{");
                before.any(|token| token.text() == "default")
            };
            let is_it = nodes.any(|node| {
                node.kind() == SyntaxKind::Initializer
                    && node.range().start() <= start
                    && start < node.range().end()
                    && is_default(node)
            });
            is_it.then_some(Difference::DefaultInitializer)
        }
        SyntaxErrorKind::Invalid(Rule::LambdaInLabel) => {
            // A guard is no constant, and a lambda that javac reads in one is right.
            let around = tree.root().descendants().filter(|node| {
                let is_part = matches!(node.kind(), SyntaxKind::SwitchLabel | SyntaxKind::Guard);
                is_part && node.range().start() <= start && start < node.range().end()
            });
            let is_constant = around.last()?.kind() == SyntaxKind::SwitchLabel;
            is_constant.then_some(Difference::LambdaInLabel)
        }
        _ => listed(error),
    }
}

/// The same, where the error alone shows it.
fn listed(error: &SyntaxError) -> Option<Difference> {
    match error.kind {
        SyntaxErrorKind::Lex(LexErrorKind::LargeCharacterLiteral) => {
            Some(Difference::LargeCharacterLiteral)
        }
        SyntaxErrorKind::Invalid(Rule::ModifiersAlone) => Some(Difference::ModifiersAlone),
        SyntaxErrorKind::Invalid(Rule::MemberOfNoClass) => Some(Difference::MemberOfNoClass),
        SyntaxErrorKind::Invalid(Rule::ArgumentsOfAnArray) => Some(Difference::ArgumentsOfAnArray),
        SyntaxErrorKind::Invalid(Rule::ReceiverWithoutThis) => {
            Some(Difference::ReceiverWithoutThis)
        }
        SyntaxErrorKind::Invalid(Rule::TypeArgumentsWithoutCall) => {
            Some(Difference::TypeArgumentsWithoutCall)
        }
        SyntaxErrorKind::Invalid(Rule::AnnotatedExpression) => {
            Some(Difference::AnnotatedExpression)
        }
        SyntaxErrorKind::Invalid(Rule::InferredWithBrackets) => {
            Some(Difference::InferredWithAnnotatedBrackets)
        }
        SyntaxErrorKind::Invalid(Rule::ReceiverNotFirst) => Some(Difference::ReceiverOfALambda),
        SyntaxErrorKind::Invalid(Rule::AnnotatedIndex) => Some(Difference::AnnotatedIndex),
        SyntaxErrorKind::Invalid(Rule::TypeArgumentsBeforeEquals) => {
            Some(Difference::CloserWithAnEquals)
        }
        SyntaxErrorKind::Invalid(Rule::OperatorAfterTypeTest) => {
            Some(Difference::OperatorAfterTypeTest)
        }
        SyntaxErrorKind::Preview { construct } => Some(match construct {
            PreviewConstruct::PrimitiveTypeTest => Difference::PrimitiveTypeTest,
            PreviewConstruct::PrimitivePatternInSwitch => Difference::PrimitivePatternInSwitch,
        }),
        SyntaxErrorKind::NeedsVersion { construct, .. } => match construct {
            Construct::InferredAnonymousClass => Some(Difference::InferredAnonymousClass),
            Construct::StatementBeforeConstructorCall => {
                Some(Difference::StatementBeforeConstructorCall)
            }
            Construct::PrivateInterfaceMethod => Some(Difference::PrivateInterfaceMethod),
            Construct::StaticMemberOfInnerClass => Some(Difference::StaticMemberOfInnerClass),
            Construct::LocalEnum => Some(Difference::LocalEnum),
            Construct::LocalInterface => Some(Difference::LocalInterface),
            Construct::RecordPattern => Some(Difference::CallInALabel),
            Construct::PatternInSwitch => Some(Difference::ComparisonInALabel),
            Construct::CaseNull => Some(Difference::CaseNull),
            // It is the `->` of a lambda to javac there.
            Construct::SwitchRule => Some(Difference::LambdaInLabel),
            _ => None,
        },
        _ => None,
    }
}

/// Compares a text that only javac accepts. Where Ferrocup's tree has an error in place of what the
/// difference is about, only the tokens are compared.
fn compare_listed(
    text: &SourceText,
    tree: &SyntaxTree,
    answer: &Answer<'_>,
    applied: &mut Vec<Difference>,
) -> Result<(), String> {
    // javac has the operands in another order there.
    let is_like_javacs = !applied.iter().any(|difference| {
        matches!(
            difference,
            Difference::OperatorAfterTypeTest
                | Difference::CloserWithAnEquals
                | Difference::InferredWithAnnotatedBrackets
                | Difference::CallInALabel
                | Difference::ComparisonInALabel
        )
    });
    if !tree.has_errors() && is_like_javacs {
        return compare_accepted(text, tree, answer, applied);
    }
    let lexed = lex(text, answer.version);
    let given = tokens::in_javac_terms(text, &lexed, answer.version);
    compare_tokens(text, answer.version, &given, &answer.tokens, applied)?;
    if !applied.contains(&Difference::ModifiersAlone) {
        return Ok(());
    }
    // javac's tree of a file with nothing but modifiers has nothing in it.
    let mut ranges = given.iter().filter_map(|token| match token {
        Token::Token { range, .. } if range.0 < range.1 => Some(*range),
        _ => None,
    });
    let first = ranges.next().expect("a modifier");
    let file = Tree {
        depth: 0,
        start: Some(first.0),
        end: Some(ranges.next_back().unwrap_or(first).1),
        kind: "COMPILATION_UNIT",
    };
    first_difference(&[file], &answer.trees)
}

fn reports(error: &SyntaxError) -> String {
    format!(
        "javac accepts it, and Ferrocup reports at {}: {}",
        error.range, error.kind
    )
}

/// Compares the tokens, the trees and the documentation comments of a text that both accept.
fn compare_accepted(
    text: &SourceText,
    tree: &SyntaxTree,
    answer: &Answer<'_>,
    applied: &mut Vec<Difference>,
) -> Result<(), String> {
    let lexed = lex(text, answer.version);
    let given = tokens::in_javac_terms(text, &lexed, answer.version);
    compare_tokens(text, answer.version, &given, &answer.tokens, applied)?;
    let (trees, declared) = trees::in_javac_terms(tree);
    first_difference(&trees, &answer.trees)?;
    documentation::compare(text, tree, &trees, &declared, &answer.documented, applied)
}

/// Compares the tokens of a text that javac refuses, and gives whose lexer reports an error, if one does.
/// The parser's errors change no token. After an error of either lexer each goes on in its own way,
/// so then only the tokens that end before it are compared. One that javac's scanner reports for a
/// token that it gives all the same, such as a string with a wrong escape, ends nothing by itself.
/// The first errors of the two are the same one only when javac's scanner reports it inside Ferrocup's or
/// at its end, where javac has the first wrong digit of a Unicode escape, or at the opening quote of a
/// character literal that Ferrocup's is in, where javac has a wrong escape of one. javac leaves a wrong
/// binary or octal digit and a character literal that is too large to a later step, so what its scanner
/// reports at the end of one is the next error.
fn compare_rejected(
    text: &SourceText,
    answer: &Answer<'_>,
    applied: &mut Vec<Difference>,
) -> Result<Option<StoppedBy>, String> {
    let lexed = lex(text, answer.version);
    let given = tokens::in_javac_terms(text, &lexed, answer.version);
    let ours = lexed
        .errors
        .iter()
        .filter_map(|error| {
            let start = u32::try_from(error.range.start().to_usize()).ok()?;
            let end = u32::try_from(error.range.end().to_usize()).ok()?;
            // At the end of one of these, javac's scanner has the next error.
            let is_left = matches!(
                error.kind,
                LexErrorKind::NotABinaryDigit
                    | LexErrorKind::NotAnOctalDigit
                    | LexErrorKind::LargeCharacterLiteral
            );
            Some((start, end, is_left))
        })
        .min();
    let javacs = answer.tokens.iter().filter_map(|token| match token {
        Token::Token {
            range,
            kind: "ERROR",
        } => Some(range.0),
        _ => None,
    });
    let javacs = javacs.min();
    let starts = ours.map(|(start, ..)| start).into_iter().chain(javacs);
    let (given, theirs) = match starts.min() {
        Some(error) => (before(&given, error), before(&answer.tokens, error)),
        None => (&given[..], &answer.tokens[..]),
    };
    compare_tokens(text, answer.version, given, theirs, applied)?;
    // An `ERROR` token may start long before the error, at the quote of the string that it is in.
    let theirs = answer.scanner_error.or(javacs);
    // Where javac says that the character literal starts that Ferrocup's error is in.
    let quote = ours.and_then(|(error, ..)| {
        let before = lexed.tokens.iter().take_while(|token| {
            u32::try_from(token.range.start().to_usize()).is_ok_and(|start| start <= error)
        });
        let token = before.last()?;
        (token.kind == TokenKind::CharLiteral)
            .then(|| javac_range(text, token.range, answer.version).0)
    });
    Ok(match (ours, theirs) {
        (Some(_), Some(at)) if quote == Some(at) => Some(StoppedBy::Both),
        (Some((start, ..)), Some(at)) if at < start => Some(StoppedBy::Javac),
        (Some((_, end, is_left)), Some(at)) if at < end || (at == end && !is_left) => {
            Some(StoppedBy::Both)
        }
        (Some(_), _) => Some(StoppedBy::Ferrocup),
        (None, Some(_)) => Some(StoppedBy::Javac),
        (None, None) => None,
    })
}

/// The records up to the last token that ends before a place. A comment after that token is left
/// out, because javac may not say where it is.
fn before<'t, 'a>(tokens: &'t [Token<'a>], place: u32) -> &'t [Token<'a>] {
    let ends_before =
        |token: &Token<'_>| matches!(token, Token::Token { range, .. } if range.1 < place);
    let count = tokens
        .iter()
        .rposition(ends_before)
        .map_or(0, |last| last + 1);
    &tokens[..count]
}

/// Compares the tokens and the comments, and adds the listed differences that apply.
fn compare_tokens(
    text: &SourceText,
    version: JavaVersion,
    ours: &[Token<'_>],
    javacs: &[Token<'_>],
    applied: &mut Vec<Difference>,
) -> Result<(), String> {
    let mut theirs = javacs.iter();
    for (index, our) in ours.iter().enumerate() {
        let Some(their) = theirs.next() else {
            let is_last = index + 1 == ours.len();
            if is_last && ends_the_file(text, our) {
                applied.push(Difference::LineCommentAtTheEnd);
                return Ok(());
            }
            return Err(format!("only Ferrocup has {our:?}"));
        };
        if agree(our, their) {
            continue;
        }
        if is_empty_documentation(text, version, our, their) {
            applied.push(Difference::EmptyDocumentationComment);
            continue;
        }
        return Err(format!("Ferrocup has {our:?}, and javac {their:?}"));
    }
    match theirs.next() {
        Some(their) => Err(format!("only javac has {their:?}")),
        None => Ok(()),
    }
}

/// Whether a token is the same on both sides. A comment that javac gives no range is compared by its
/// style, and by the tokens it is between.
fn agree(our: &Token<'_>, their: &Token<'_>) -> bool {
    match (our, their) {
        (
            Token::Comment { style, .. },
            Token::Comment {
                range: None,
                style: theirs,
            },
        ) => style == theirs,
        _ => our == their,
    }
}

/// The rule of [`Difference::EmptyDocumentationComment`].
fn is_empty_documentation(
    text: &SourceText,
    version: JavaVersion,
    our: &Token<'_>,
    their: &Token<'_>,
) -> bool {
    let documentation = if version >= JavaVersion::JAVA_23 {
        "JAVADOC_BLOCK"
    } else {
        "JAVADOC"
    };
    let (
        Token::Comment {
            range: Some(range),
            style: "BLOCK",
        },
        Token::Comment {
            range: theirs,
            style,
        },
    ) = (our, their)
    else {
        return false;
    };
    *style == documentation
        && theirs.is_none_or(|theirs| theirs == *range)
        && translated(text, text_range(*range)) == "/**/"
}

/// The rule of [`Difference::LineCommentAtTheEnd`]: whether a token is a `//` comment that nothing
/// ends but the end of the file. javac gives one that a line terminator ends.
fn ends_the_file(text: &SourceText, our: &Token<'_>) -> bool {
    let Token::Comment {
        range: Some((_, end)),
        style: "LINE",
    } = *our
    else {
        return false;
    };
    usize::try_from(end).is_ok_and(|end| end == text.as_str().len())
}

/// The rule of [`Difference::TextAfterCtrlZ`]: the text before the Ctrl-Z, when the first error is
/// one for a Ctrl-Z that is not the last character, at a version whose javac stops there.
fn text_before_ctrl_z<'t>(
    text: &'t SourceText,
    first: &SyntaxError,
    version: JavaVersion,
) -> Option<&'t str> {
    let stops = (JavaVersion::JAVA_16..=JavaVersion::JAVA_26).contains(&version);
    let is_it = stops
        && first.kind == SyntaxErrorKind::Lex(LexErrorKind::UnexpectedCharacters)
        && translated(text, first.range).starts_with('\u{1A}');
    is_it.then(|| text.as_str().get(..first.range.start().to_usize()))?
}

fn text_range((start, end): answers::Range) -> TextRange {
    let place = |at| {
        let at = usize::try_from(at).expect("a place in a file");
        ferrocup_text::Offset::from_usize(at).expect("a place in a file")
    };
    TextRange::new(place(start), place(end)).expect("a range starts before it ends")
}

fn first_difference<T: Debug + PartialEq>(ours: &[T], theirs: &[T]) -> Result<(), String> {
    let count = ours.len().max(theirs.len());
    for index in 0..count {
        let (our, their) = (ours.get(index), theirs.get(index));
        if our != their {
            return Err(format!("Ferrocup has {our:?}, and javac {their:?}"));
        }
    }
    Ok(())
}

/// What a run compared, for each version.
#[derive(Default)]
struct Report {
    agreed: usize,
    /// Those of them for which a lexer reports an error.
    with_lexer_error: usize,
    left_out: BTreeMap<&'static str, usize>,
    applied: BTreeMap<Difference, usize>,
}

impl Report {
    /// Counts what one comparison came to.
    ///
    /// # Errors
    ///
    /// When the two sides part. The message says where.
    fn add(&mut self, outcome: Outcome) -> Result<(), String> {
        match outcome {
            Outcome::Agrees {
                applied,
                stopped_by,
            } => {
                self.agreed += 1;
                self.with_lexer_error += usize::from(stopped_by.is_some());
                for difference in applied {
                    *self.applied.entry(difference).or_default() += 1;
                }
            }
            Outcome::LeftOut(reason) => *self.left_out.entry(reason).or_default() += 1,
            Outcome::Differs(difference) => return Err(difference),
        }
        Ok(())
    }
}

/// Says how much was compared at each version.
fn print(reports: &BTreeMap<JavaVersion, Report>) {
    for (version, report) in reports {
        println!("Java {version}: {} inputs agree", report.agreed);
        if report.with_lexer_error > 0 {
            println!(
                "  {} of them with an error of a lexer",
                report.with_lexer_error
            );
        }
        for (reason, count) in &report.left_out {
            println!("  {count} left out: {reason}");
        }
        for (difference, count) in &report.applied {
            println!("  {count} times: {}", difference.name());
        }
    }
}

#[test]
fn every_input_is_read_as_the_javac_of_each_version_reads_it() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/javac");
    let pins = fs::read_to_string(PINS).expect("the JDKs");
    let mut names = BTreeSet::new();
    for file in fs::read_dir(&folder).expect("the folder of the inputs") {
        let path = file.expect("a file").path();
        names.insert(path.with_extension(""));
    }
    let mut reports: BTreeMap<JavaVersion, Report> = BTreeMap::new();
    let mut failures = Vec::new();
    let mut shown: BTreeMap<(Difference, String, u8), usize> = BTreeMap::new();
    let mut left_out = BTreeSet::new();
    let mut one_sided = BTreeSet::new();
    for path in &names {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a name");
        // One without the other is a mistake, and stops here.
        let bytes = fs::read(path.with_extension("java")).expect(name);
        let recorded = fs::read_to_string(path.with_extension("txt")).expect(name);
        let answers = answers::read(&recorded);
        let versions: Vec<_> = answers
            .iter()
            .map(|(_, answer)| answer.version.number())
            .collect();
        assert!(versions.is_sorted_by(|one, next| one < next), "{name}");
        assert!(
            COMPARED_VERSIONS
                .iter()
                .all(|version| versions.contains(version)),
            "{name}"
        );
        for (file, answer) in &answers {
            assert_eq!(*file, format!("{name}.java"));
            let version = answer.version;
            let pin = format!("{} {}", version, answer.jdk);
            assert!(pins.lines().any(|line| line == pin), "{name}: {pin}");
            let report = reports.entry(version).or_default();
            let outcome = compare(&bytes, answer);
            match &outcome {
                Outcome::Agrees {
                    applied,
                    stopped_by,
                } => {
                    if let Some(side @ (StoppedBy::Ferrocup | StoppedBy::Javac)) = stopped_by {
                        one_sided.insert((name.to_owned(), *side, version.number()));
                    }
                    for difference in applied {
                        let key = (*difference, name.to_owned(), version.number());
                        *shown.entry(key).or_default() += 1;
                    }
                }
                Outcome::LeftOut(_) => {
                    left_out.insert((name.to_owned(), version.number()));
                }
                Outcome::Differs(_) => {}
            }
            if let Err(difference) = report.add(outcome) {
                failures.push(format!("{name} at Java {version}: {difference}"));
            }
        }
    }
    print(&reports);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(reports.values().all(|report| report.agreed > 0));

    // Ferrocup reads no text in the last two, and the javac of Java 27 throws on the first. No other
    // input may go without an answer.
    let javac_throws =
        ["annotated-method-reference-of-an-inner-class"].map(|name| (name, &[27][..]));
    let not_read = ["byte-order-mark", "not-utf8"].map(|name| (name, &COMPARED_VERSIONS[..]));
    let expected = javac_throws.into_iter().chain(not_read);
    let expected = expected.flat_map(|(name, versions)| {
        versions
            .iter()
            .map(move |&version| (name.to_owned(), version))
    });
    assert_eq!(left_out, expected.collect());

    // Another one may be a mistake of Ferrocup's lexer in what its grammar cannot read yet.
    let expected = ONE_SIDED.iter().flat_map(|(name, side, versions)| {
        let at = |version: &u8| ((*name).to_owned(), *side, *version);
        versions.iter().map(at)
    });
    assert_eq!(one_sided, expected.collect());

    // A listed difference applies on the inputs that show it, and on no other.
    let mut expected = BTreeMap::new();
    for &difference in Difference::ALL {
        assert!(!difference.shown_by().is_empty(), "{}", difference.name());
        for (name, versions, count) in difference.shown_by() {
            let recorded = fs::read_to_string(folder.join(format!("{name}.txt"))).expect(name);
            for (_, answer) in answers::read(&recorded) {
                let version = answer.version.number();
                if versions.contains(&version) {
                    expected.insert((difference, (*name).to_owned(), version), *count);
                }
            }
        }
    }
    assert_eq!(shown, expected);
}

/// The error of javac is the same for both, and Ferrocup has to report the one before an import.
#[test]
fn a_semicolon_before_an_import_is_not_the_one_before_a_record() {
    let listed = |text: &str, version: JavaVersion| {
        let at = text.find(" ;").expect("a `;` with a space before it") + 1;
        let answer = Answer {
            jdk: "",
            version,
            status: Status::Error,
            errors: vec!["compiler.err.extraneous.semicolon"],
            first_error: u32::try_from(at).ok(),
            scanner_error: None,
            tokens: Vec::new(),
            trees: Vec::new(),
            documented: Vec::new(),
        };
        let source = Arc::new(SourceText::from_string(text.to_owned()).expect("a short text"));
        let parsed = parse(&source, answer.version).expect("a tree");
        declared_after_a_semicolon(&source, &parsed.tree, &answer)
    };
    for text in [
        " ; record A() {}",
        "import a.B; ; record A() {}",
        "package a; ; ; record A() {}",
    ] {
        let difference = listed(text, JavaVersion::JAVA_21);
        assert_eq!(
            difference,
            Some(Difference::RecordAfterASemicolon),
            "{text}"
        );
    }
    for text in [
        " ; import c.D; record A() {}",
        " ; import c.D; ; record A() {}",
        "import a.B; ; import c.D; record A() {}",
        "package a; ; import c.D; record A() {}",
        " ; class A {}",
    ] {
        assert_eq!(listed(text, JavaVersion::JAVA_21), None, "{text}");
        assert_eq!(listed(text, JavaVersion::JAVA_25), None, "{text}");
    }
    let member = " ; A b;";
    assert_eq!(
        listed(member, JavaVersion::JAVA_25),
        Some(Difference::MemberAfterASemicolon)
    );
    assert_eq!(listed(member, JavaVersion::JAVA_21), None);
}

/// Each error is one that could be a mistake of Ferrocup's, near what a listed difference is about.
#[test]
fn an_error_elsewhere_in_a_label_is_no_known_difference() {
    let known = |label: &str, code: &'static str| {
        // The error is at the `|`.
        let text = format!("class A {{ {{ switch (a) {{ {label} b(); }} }} }}");
        let at = text.find('|').expect("a place");
        let answer = Answer {
            jdk: "",
            version: JavaVersion::JAVA_21,
            status: Status::Error,
            errors: vec![code],
            first_error: u32::try_from(at).ok(),
            scanner_error: None,
            tokens: Vec::new(),
            trees: Vec::new(),
            documented: Vec::new(),
        };
        let text = SourceText::from_string(text.replace('|', "")).expect("a short text");
        let text = Arc::new(text);
        let parsed = parse(&text, answer.version).expect("a tree");
        assert_eq!(parsed.errors, [], "{label}");
        refused_by_javac_alone(&text, &parsed.tree, &answer)
    };
    let expected = "compiler.err.expected";
    let expected2 = "compiler.err.expected2";
    for (label, code, difference) in [
        (
            "case c()| + 1:",
            expected2,
            Difference::ConstantLikeAPattern,
        ),
        (
            "case /** @deprecated */ C|:",
            expected,
            Difference::DeprecatedInAComment,
        ),
        (
            "case C(D| d) when (E) e ->",
            expected2,
            Difference::GuardAfterARecordPattern,
        ),
        (
            "case C(@D e.F |f) when (e) ->",
            "compiler.err.illegal.start.of.expr",
            Difference::GuardAfterARecordPattern,
        ),
        (
            "case C(int d, D<E>[]| f) when (e) ->",
            expected2,
            Difference::TypeOfAPatternInALabel,
        ),
        (
            "case C(D| d) when (e > 1):",
            expected2,
            Difference::GuardAfterARecordPattern,
        ),
    ] {
        assert_eq!(known(label, code), Some(difference), "{label}");
    }
    for (label, code) in [
        ("case c(d| + e) + 1:", expected),
        ("case new C() { int d| = (1); }:", expected),
        ("case C c /** @deprecated */ when d| ->", expected),
        ("case /** @deprecated */ C c| ->", expected),
        ("case /** @deprecatedly */ C|:", expected),
        (
            "case (switch (c) { case C(D| d) when e -> 1; }) + 1:",
            expected2,
        ),
        ("case (switch (c) { case d -> e| + 1; }) + 1:", expected2),
        ("case C(D d) when (E) e| ->", expected2),
        ("case C(D| d) when e && (f > 1) ->", expected2),
        ("case C(D| d) when (e > 1) ->", expected),
        ("case C(D d, E| e) when (e > 1) ->", expected2),
    ] {
        assert_eq!(known(label, code), None, "{label}");
    }
}

/// If a javac read such a lambda, the comparison would have to fail.
#[test]
fn a_lambda_in_a_guard_is_no_known_difference() {
    let known = |label: &str| {
        let text = format!("class A {{ {{ switch (a) {{ {label} b(); }} }} }}");
        let text = Arc::new(SourceText::from_string(text).expect("a short text"));
        taken_by_javac(&parse(&text, JavaVersion::NEWEST).expect("a tree"))
    };
    for label in [
        "case (b -> c):",
        "case b[c -> d] ->",
        "case B b when switch (c) { case (() -> d): }:",
    ] {
        assert_eq!(
            known(label),
            Some(vec![Difference::LambdaInLabel]),
            "{label}"
        );
    }
    for label in [
        "case B b when (c -> d):",
        "case B b when ((C) (d) -> e).f() ->",
        "case B b when c[d -> e] ->",
        "case B b when c ? d -> e : f:",
    ] {
        assert_eq!(known(label), None, "{label}");
    }
}

/// What the comparison at a version comes to for an input whose answers are changed by hand.
fn with_answers(name: &str, version: JavaVersion, change: impl Fn(&str) -> String) -> Outcome {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/javac");
    let bytes = fs::read(folder.join(format!("{name}.java"))).expect(name);
    let recorded = fs::read_to_string(folder.join(format!("{name}.txt"))).expect(name);
    let recorded = change(&recorded);
    let answers = answers::read(&recorded);
    let mut answers = answers.iter().map(|(_, answer)| answer);
    let answer = answers.find(|answer| answer.version == version);
    compare(&bytes, answer.expect("an answer of this version"))
}

/// Answers with an error of the scanner at the start of each file.
fn with_scanner_error(recorded: &str) -> String {
    let lines = recorded.lines().map(|line| {
        let error = "\nS 0 0 0 compiler.err.illegal.char";
        let is_file = line.starts_with("F ");
        format!("{line}{}\n", if is_file { error } else { "" })
    });
    lines.collect()
}

/// The scanner of javac gives a token for a string with a wrong escape, and only an `S` record says that it
/// refuses it.
#[test]
fn an_error_of_the_scanner_counts_without_a_token_for_it() {
    let stopped_by = |side| Outcome::Agrees {
        applied: Vec::new(),
        stopped_by: Some(side),
    };
    let java_8 = JavaVersion::JAVA_8;
    let name = "escape-of-a-later-version";
    let recorded = |recorded: &str| recorded.to_owned();
    let both = with_answers(name, java_8, recorded);
    assert_eq!(both, stopped_by(StoppedBy::Both));
    let without = with_answers(name, java_8, |recorded| {
        let lines = recorded.lines().filter(|line| !line.starts_with("S "));
        lines.collect::<Vec<_>>().join("\n")
    });
    assert_eq!(without, stopped_by(StoppedBy::Ferrocup));
    // One that is before Ferrocup's is another one, which Ferrocup does not report.
    let before = with_answers(name, java_8, with_scanner_error);
    assert_eq!(before, stopped_by(StoppedBy::Javac));

    // Both parsers refuse this one, and neither lexer does.
    let name = "for-each-with-one-name";
    let neither = Outcome::Agrees {
        applied: Vec::new(),
        stopped_by: None,
    };
    assert_eq!(with_answers(name, java_8, recorded), neither);
    let alone = with_answers(name, java_8, with_scanner_error);
    assert_eq!(alone, stopped_by(StoppedBy::Javac));
}

/// The quote counts only for a character literal. An `S` record at the start of a string is another
/// error than a later one of Ferrocup's.
#[test]
fn an_error_of_the_scanner_at_the_start_of_a_string_is_another_one() {
    let name = "escape-of-a-later-version";
    let moved = |recorded: &str| recorded.replace("S 27 27 27", "S 25 25 25");
    let outcome = with_answers(name, JavaVersion::JAVA_8, moved);
    let javac = Outcome::Agrees {
        applied: Vec::new(),
        stopped_by: Some(StoppedBy::Javac),
    };
    assert_eq!(outcome, javac);
}

/// Neither a file that javac accepts nor a listed difference that is about its parser has one.
#[test]
fn an_error_of_the_scanner_where_none_can_be_is_a_difference() {
    for name in ["escape-of-a-later-version", "record-after-a-semicolon"] {
        let at_21 = |change: fn(&str) -> String| with_answers(name, JavaVersion::JAVA_21, change);
        let unchanged = at_21(str::to_owned);
        assert!(matches!(unchanged, Outcome::Agrees { .. }), "{name}");
        let changed = at_21(with_scanner_error);
        assert!(matches!(changed, Outcome::Differs(_)), "{name}");
    }
}

/// Without this, a comparison that sees nothing would pass every test above.
#[test]
fn an_answer_that_is_changed_is_a_difference() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/javac");
    let differs = |bytes: &[u8], recorded: &str| {
        answers::read(recorded)
            .iter()
            .any(|(_, answer)| matches!(compare(bytes, answer), Outcome::Differs(_)))
    };
    for name in [
        "comments",
        "documentation-lines",
        "semicolon-before-an-import",
        "ctrl-z-in-the-middle",
        "modifiers-alone",
        "documented-declarations",
        "empty-documentation-before-a-class",
        "documentation-before-a-semicolon",
        "documentation-after-the-modifiers",
    ] {
        let bytes = fs::read(folder.join(format!("{name}.java"))).expect(name);
        let recorded = fs::read_to_string(folder.join(format!("{name}.txt"))).expect(name);
        assert!(!differs(&bytes, &recorded));
        let lines: Vec<_> = recorded.lines().collect();
        // Each javac's answer starts with a line `J`, and a line changes only the answer that it is in.
        for (lines, index) in lines
            .chunk_by(|_, next| !next.starts_with("J "))
            .flat_map(|answer| (0..answer.len()).map(move |index| (answer, index)))
        {
            let line = &lines[index];
            let with = |changed: &[&str]| {
                let (before, after) = (&lines[..index], &lines[index + 1..]);
                [before, changed, after].concat().join("\n")
            };
            // Ferrocup refuses this one, and not all is compared where javac does too.
            let status = lines[..index].iter().rfind(|line| line.starts_with("F "));
            let is_partly = name == "ctrl-z-in-the-middle"
                && status.is_none_or(|status| status.starts_with("F error"));
            let changed = match line.split_at(2) {
                _ if is_partly => continue,
                ("F ", _) if matches!(name, "ctrl-z-in-the-middle" | "modifiers-alone") => continue,
                // What an error is, or where, is not compared.
                ("J " | "V " | "E ", _) => continue,
                // The answer is the other one.
                ("F ", rest) => {
                    if let Some(path) = rest.strip_prefix("ok ") {
                        with(&[&format!("F error {path}"), "E 0 0 0 compiler.err.expected"])
                    } else {
                        with(&[&line.replace("error", "ok")])
                    }
                }
                // A record that is missing, one too many, and one of another kind.
                _ => {
                    assert!(
                        differs(&bytes, &with(&[line, line])),
                        "{name}: {line} twice"
                    );
                    let other = match line
                        .strip_prefix("D ")
                        .and_then(|line| line.split_once(' '))
                    {
                        Some((start, _)) => format!("D {start} 999999"),
                        None => format!("{line}X"),
                    };
                    if let Some((given, content)) = line.rsplit_once(' ')
                        && given.starts_with("D ")
                        && content != "-"
                        && name != "empty-documentation-before-a-class"
                    {
                        let empty = format!("{given} -");
                        assert!(differs(&bytes, &with(&[&empty])), "{name}: {empty}");
                    }
                    assert!(differs(&bytes, &with(&[&other])), "{name}: {other}");
                    with(&[])
                }
            };
            assert!(
                differs(&bytes, &changed),
                "{name}, line {}: {line}",
                index + 1
            );
        }
    }
}
