//! The formatter's options: the keys of the `formatter` table, and the type that holds the values.

use std::fmt;

use ferrocup_java_lexer::{UnitValue, units};
use ferrocup_text::{Offset, SourceText, TextRange};

use crate::keys::{DefaultValue, Definition, Table};

/// What the `formatter` table of a `ferrocup.toml` sets, with the default of each key that it does
/// not set. The default of the type is a table that sets nothing.
///
/// [`read`](crate::read()) gives only values that the keys accept. A field can hold others.
#[derive(Clone, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a rewrite that a key turns off by itself"
)]
pub struct FormatterSettings {
    /// `indent-width`: the spaces of one indent.
    pub indent_width: u8,
    /// `line-width`: the longest line, in Unicode code points.
    pub line_width: u16,
    /// `line-ending`: what ends each line that the formatter writes.
    pub line_ending: LineEnding,
    /// `sort-imports`: whether imports are put in order.
    pub sort_imports: bool,
    /// `remove-unused-imports`: whether unused imports are removed.
    pub remove_unused_imports: bool,
    /// `reorder-modifiers`: whether modifiers are put in the style's order.
    pub reorder_modifiers: bool,
    /// `reflow-long-strings`: whether long strings are split, and split ones joined.
    pub reflow_strings: bool,
    /// `format-doc-comments`: whether documentation comments are formatted.
    pub format_doc_comments: bool,
    /// `remove-redundant-semicolons`: whether a semicolon that adds nothing is removed.
    pub remove_redundant_semicolons: bool,
    /// `remove-empty-annotation-parentheses`: whether an annotation's empty parentheses are removed.
    pub remove_empty_annotation_parentheses: bool,
    /// `remove-lambda-parameter-parentheses`: whether the parentheses around a lambda's single
    /// parameter are removed.
    pub remove_lambda_parameter_parentheses: bool,
    /// `sort-module-directives`: whether a module's directives are put in the style's order.
    pub sort_module_directives: bool,
    /// `add-braces`: whether braces are put around the body of every `if`, `else`, `for`, `do` and
    /// `while`.
    pub add_braces: bool,
    /// `uppercase-long-suffix`: whether the suffix of a `long` literal is written `L`.
    pub uppercase_long_suffix: bool,
    /// `sort-doc-tags`: whether the block tags of a documentation comment are put in the style's
    /// order.
    pub sort_doc_tags: bool,
    /// `off-marker`: the content of the comment that turns formatting off.
    pub off_marker: String,
    /// `on-marker`: the content of the comment that turns formatting on again.
    pub on_marker: String,
}

/// The one place that holds the defaults.
impl Default for FormatterSettings {
    fn default() -> Self {
        Self {
            indent_width: 2,
            line_width: 100,
            line_ending: LineEnding::Lf,
            sort_imports: true,
            remove_unused_imports: true,
            reorder_modifiers: true,
            reflow_strings: true,
            format_doc_comments: true,
            remove_redundant_semicolons: true,
            remove_empty_annotation_parentheses: true,
            remove_lambda_parameter_parentheses: true,
            sort_module_directives: true,
            add_braces: true,
            uppercase_long_suffix: true,
            sort_doc_tags: true,
            off_marker: "@formatter:off".to_owned(),
            on_marker: "@formatter:on".to_owned(),
        }
    }
}

/// What ends each line that the formatter writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnding {
    /// A line feed.
    Lf,
    /// A carriage return followed by a line feed.
    CrLf,
    /// A carriage return.
    Cr,
}

impl LineEnding {
    const ALL: [Self; 3] = [Self::Lf, Self::CrLf, Self::Cr];

    /// The line ending itself.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
            Self::Cr => "\r",
        }
    }

    /// The value of `line-ending` that means it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Lf => "lf",
            Self::CrLf => "crlf",
            Self::Cr => "cr",
        }
    }

    /// The line ending that a value of `line-ending` means.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|ending| ending.name() == name)
    }
}

/// A key of the `formatter` table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FormatterKey {
    IndentWidth,
    LineWidth,
    LineEnding,
    SortImports,
    RemoveUnusedImports,
    ReorderModifiers,
    ReflowLongStrings,
    FormatDocComments,
    RemoveRedundantSemicolons,
    RemoveEmptyAnnotationParentheses,
    RemoveLambdaParameterParentheses,
    SortModuleDirectives,
    AddBraces,
    UppercaseLongSuffix,
    SortDocTags,
    OffMarker,
    OnMarker,
}

/// The field of the settings that a key sets, with the type of the key's value.
pub(crate) enum Field<'a> {
    IndentWidth(&'a mut u8),
    LineWidth(&'a mut u16),
    LineEnding(&'a mut LineEnding),
    Switch(&'a mut bool),
    Marker(&'a mut String),
}

impl FormatterKey {
    /// Every key, in the order that the product document lists them.
    pub(crate) const ALL: [Self; 17] = [
        Self::IndentWidth,
        Self::LineWidth,
        Self::LineEnding,
        Self::SortImports,
        Self::RemoveUnusedImports,
        Self::ReorderModifiers,
        Self::ReflowLongStrings,
        Self::FormatDocComments,
        Self::RemoveRedundantSemicolons,
        Self::RemoveEmptyAnnotationParentheses,
        Self::RemoveLambdaParameterParentheses,
        Self::SortModuleDirectives,
        Self::AddBraces,
        Self::UppercaseLongSuffix,
        Self::SortDocTags,
        Self::OffMarker,
        Self::OnMarker,
    ];

    pub(crate) const fn definition(self) -> Definition {
        // A person writes a switch to turn it off.
        let (name, example) = match self {
            Self::IndentWidth => ("indent-width", "2"),
            Self::LineWidth => ("line-width", "100"),
            Self::LineEnding => ("line-ending", "\"lf\""),
            Self::SortImports => ("sort-imports", "false"),
            Self::RemoveUnusedImports => ("remove-unused-imports", "false"),
            Self::ReorderModifiers => ("reorder-modifiers", "false"),
            Self::ReflowLongStrings => ("reflow-long-strings", "false"),
            Self::FormatDocComments => ("format-doc-comments", "false"),
            Self::RemoveRedundantSemicolons => ("remove-redundant-semicolons", "false"),
            Self::RemoveEmptyAnnotationParentheses => {
                ("remove-empty-annotation-parentheses", "false")
            }
            Self::RemoveLambdaParameterParentheses => {
                ("remove-lambda-parameter-parentheses", "false")
            }
            Self::SortModuleDirectives => ("sort-module-directives", "false"),
            Self::AddBraces => ("add-braces", "false"),
            Self::UppercaseLongSuffix => ("uppercase-long-suffix", "false"),
            Self::SortDocTags => ("sort-doc-tags", "false"),
            Self::OffMarker => ("off-marker", "\"@formatter:off\""),
            Self::OnMarker => ("on-marker", "\"@formatter:on\""),
        };
        Definition {
            name,
            table: Table::Formatter,
            default: DefaultValue::OfTheFormatter,
            example,
        }
    }

    /// The field that this key sets. The reader and the writer both ask here.
    pub(crate) fn field(self, settings: &mut FormatterSettings) -> Field<'_> {
        match self {
            Self::IndentWidth => Field::IndentWidth(&mut settings.indent_width),
            Self::LineWidth => Field::LineWidth(&mut settings.line_width),
            Self::LineEnding => Field::LineEnding(&mut settings.line_ending),
            Self::SortImports => Field::Switch(&mut settings.sort_imports),
            Self::RemoveUnusedImports => Field::Switch(&mut settings.remove_unused_imports),
            Self::ReorderModifiers => Field::Switch(&mut settings.reorder_modifiers),
            Self::ReflowLongStrings => Field::Switch(&mut settings.reflow_strings),
            Self::FormatDocComments => Field::Switch(&mut settings.format_doc_comments),
            Self::RemoveRedundantSemicolons => {
                Field::Switch(&mut settings.remove_redundant_semicolons)
            }
            Self::RemoveEmptyAnnotationParentheses => {
                Field::Switch(&mut settings.remove_empty_annotation_parentheses)
            }
            Self::RemoveLambdaParameterParentheses => {
                Field::Switch(&mut settings.remove_lambda_parameter_parentheses)
            }
            Self::SortModuleDirectives => Field::Switch(&mut settings.sort_module_directives),
            Self::AddBraces => Field::Switch(&mut settings.add_braces),
            Self::UppercaseLongSuffix => Field::Switch(&mut settings.uppercase_long_suffix),
            Self::SortDocTags => Field::Switch(&mut settings.sort_doc_tags),
            Self::OffMarker => Field::Marker(&mut settings.off_marker),
            Self::OnMarker => Field::Marker(&mut settings.on_marker),
        }
    }
}

/// What makes a text one that no marker can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerFault {
    /// It is empty.
    Empty,
    /// It starts or ends with whitespace, which is no part of what a comment is compared by.
    OuterWhitespace,
    /// It holds a line terminator, and a marker is a comment on one line. One that is written as a
    /// Java Unicode escape is one too.
    LineTerminator {
        /// Whether it shows only once the Unicode escapes are translated.
        is_escaped: bool,
    },
    /// It holds `*/`, which ends a comment, also when Java Unicode escapes write it.
    CommentEnd {
        /// Whether it shows only once the Unicode escapes are translated.
        is_escaped: bool,
    },
}

impl MarkerFault {
    /// Everything that is wrong with `text` as a marker.
    pub(crate) fn all_of(text: &str) -> impl Iterator<Item = Self> {
        let read = as_java_reads(text);
        [
            (text.is_empty(), Self::Empty),
            (text.trim() != text, Self::OuterWhitespace),
            // JLS 3.4.
            (
                read.contains(['\n', '\r']),
                Self::LineTerminator {
                    is_escaped: !text.contains(['\n', '\r']),
                },
            ),
            (
                read.contains("*/"),
                Self::CommentEnd {
                    is_escaped: !text.contains("*/"),
                },
            ),
        ]
        .into_iter()
        .filter_map(|(is_so, fault)| is_so.then_some(fault))
    }
}

/// The line comment that has `text`, with its Unicode escapes translated, as Java reads it (JLS 3.3).
///
/// A surrogate without its partner becomes U+FFFD, which is no part of what is looked for.
fn as_java_reads(text: &str) -> String {
    let comment = format!("//{text}");
    let Ok(source) = SourceText::from_string(comment) else {
        // It is larger than any file that could hold it.
        return text.to_owned();
    };
    let end = Offset::from_usize(source.as_str().len());
    end.and_then(|end| TextRange::new(Offset::new(0), end))
        .and_then(|all| units(&source, all))
        .into_iter()
        .flatten()
        .map(|unit| match unit.value {
            UnitValue::Character(character) => character,
            UnitValue::Surrogate(_) => char::REPLACEMENT_CHARACTER,
        })
        .collect()
}

impl fmt::Display for MarkerFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Empty => "is empty",
            Self::OuterWhitespace => "starts or ends with whitespace",
            Self::LineTerminator { is_escaped: false } => "holds a line break",
            Self::LineTerminator { is_escaped: true } => "holds a Unicode escape for a line break",
            Self::CommentEnd { is_escaped: false } => "holds `*/`",
            Self::CommentEnd { is_escaped: true } => "holds `*/`, written with a Unicode escape",
        })
    }
}
