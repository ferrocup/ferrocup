//! What can be wrong with a `ferrocup.toml`, and how it is worded.

use std::ops::RangeInclusive;

use ferrocup_diagnostics::{Diagnostic, Severity};
use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use crate::FERROCUP_VERSION;
use crate::formatter::MarkerFault;
use crate::keys::Key;
use crate::line::PatternFault;
use crate::write::toml_string;

/// One thing that is wrong with a `ferrocup.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub(crate) kind: ProblemKind,
    pub(crate) range: Option<TextRange>,
}

/// The most problems of one file that are shown.
///
/// Nobody reads more at once, and to show each takes the longer the longer its line is, so a file could
/// otherwise be written that stalls `ferr`.
const MOST_SHOWN: usize = 100;

/// The problems of one file in the form that the command line and an editor show. Of more than 100, the
/// first 100 are there, and one more that is shown last says how many are not.
pub fn to_diagnostics(problems: &[Problem]) -> Vec<Diagnostic> {
    let (shown, others) = problems.split_at(problems.len().min(MOST_SHOWN));
    let mut diagnostics: Vec<Diagnostic> = shown.iter().map(Problem::to_diagnostic).collect();
    let message = match others.len() {
        0 => return diagnostics,
        1 => "1 more problem is not shown".to_owned(),
        more => format!("{more} more problems are not shown"),
    };
    let has_error = others
        .iter()
        .any(|problem| problem.severity() == Severity::Error);
    let more = if has_error {
        Diagnostic::error(message)
    } else {
        Diagnostic::warning(message)
    };
    diagnostics.push(more.shown_last());
    diagnostics
}

/// What is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProblemKind {
    /// The text is not valid TOML.
    InvalidToml {
        /// What the parser says, or what Ferrocup says of a mistake that the parser lets through.
        message: String,
    },
    /// A required key is not set.
    MissingKey {
        /// The key.
        key: &'static str,
        /// A value for it, as it would be written.
        example: &'static str,
    },
    /// A key is not known where it is written.
    UnknownKey {
        /// The key.
        key: String,
        /// The table it is in, or `None` at the top level.
        table: Option<&'static str>,
        /// What the person may have meant.
        advice: KeyAdvice,
    },
    /// A value is of the wrong type.
    WrongType {
        /// The key.
        key: &'static str,
        /// Whether the value is an entry of the key's list, and not the whole value.
        is_entry: bool,
        /// The type it must have, such as `a string`.
        expected: &'static str,
        /// The type it has.
        found: &'static str,
        /// Text that would be right in a file.
        example: String,
    },
    /// An entry of a list of patterns matches nothing.
    InvalidPattern {
        /// The key of the list.
        key: &'static str,
        /// The entry.
        written: String,
        /// Why it matches nothing.
        fault: PatternFault,
    },
    /// A number is not one that its key takes.
    NumberOutOfRange {
        /// The key.
        key: &'static str,
        /// The number as written.
        written: String,
        /// The numbers that the key takes.
        range: RangeInclusive<u16>,
        /// One of them, as it would be written.
        example: &'static str,
    },
    /// `line-ending` names no line ending.
    UnknownLineEnding {
        /// What it is.
        written: String,
    },
    /// The text of a marker is one that no marker can have.
    InvalidMarker {
        /// The key.
        key: &'static str,
        /// The text.
        written: String,
        /// What is wrong with it.
        fault: MarkerFault,
    },
    /// The two markers have the same text.
    SameMarkers {
        /// The key that comes later in the file.
        key: &'static str,
        /// The text.
        written: String,
        /// The key of the other marker.
        other: &'static str,
        /// Whether the file does not set the other marker, so that it has its default.
        other_is_default: bool,
    },
    /// The Java version is older than the oldest that Ferrocup reads.
    JavaVersionTooOld {
        /// The version as written.
        written: String,
    },
    /// The Java version is newer than the newest that this Ferrocup knows.
    JavaVersionTooNew {
        /// The version as written.
        written: String,
    },
    /// The file names another version of Ferrocup than the running one.
    OtherFerrocupVersion {
        /// The version it names.
        named: String,
    },
    /// `ferrocup-version` is not one exact version.
    InexactFerrocupVersion {
        /// What it is.
        written: String,
    },
    /// `ferrocup-version` is not written in the one form that every reader finds.
    FerrocupVersionForm,
    /// A line before the one that sets `ferrocup-version` has its form, so that a reader that is
    /// not `ferr` takes it for the key.
    FerrocupVersionHidden {
        /// The number of that line, from 1.
        line: u64,
    },
}

/// What the person who wrote an unknown key may have meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAdvice {
    /// The known key of the table that is closest to what was written.
    Closest(&'static str),
    /// The key belongs in the table with this name, or for `None` at the top level.
    BelongsIn(Option<&'static str>),
    /// The key belongs elsewhere, and the file sets it there too.
    SetWhereItBelongs,
    /// It is the name of a table of the top level.
    IsATable(&'static str),
    /// This version of Ferrocup has no key in the table.
    NoKeys,
}

impl Problem {
    /// What is wrong.
    pub fn kind(&self) -> &ProblemKind {
        &self.kind
    }

    /// Where in the text it is, or `None` when it is about the whole file.
    pub fn range(&self) -> Option<TextRange> {
        self.range
    }

    /// How serious it is. A file with an error has no settings.
    // Every kind is an error. A warning would be a match on the kind here.
    pub fn severity(&self) -> Severity {
        Severity::Error
    }

    /// The code that an editor shows, which stays as it is once it is released.
    pub fn code(&self) -> &'static str {
        match self.kind {
            ProblemKind::InvalidToml { .. } => "invalid-toml",
            ProblemKind::MissingKey { .. } => "missing-key",
            ProblemKind::UnknownKey { .. } => "unknown-key",
            ProblemKind::WrongType { .. } => "wrong-type",
            ProblemKind::InvalidPattern { .. } => "invalid-pattern",
            ProblemKind::NumberOutOfRange { .. }
            | ProblemKind::UnknownLineEnding { .. }
            | ProblemKind::InvalidMarker { .. }
            | ProblemKind::SameMarkers { .. } => "invalid-value",
            ProblemKind::JavaVersionTooOld { .. } | ProblemKind::JavaVersionTooNew { .. } => {
                "unsupported-java-version"
            }
            ProblemKind::OtherFerrocupVersion { .. } => "wrong-ferrocup-version",
            ProblemKind::InexactFerrocupVersion { .. } => "invalid-ferrocup-version",
            ProblemKind::FerrocupVersionForm | ProblemKind::FerrocupVersionHidden { .. } => {
                "misplaced-ferrocup-version"
            }
        }
    }

    /// The problem in the form that the command line and an editor show.
    pub fn to_diagnostic(&self) -> Diagnostic {
        let message = self.message();
        let mut diagnostic = match self.severity() {
            Severity::Error => Diagnostic::error(message),
            Severity::Warning => Diagnostic::warning(message),
        }
        .with_code(self.code());
        if let Some(range) = self.range {
            diagnostic = diagnostic.at(range);
        }
        match self.help() {
            Some(help) => diagnostic.with_help(help),
            None => diagnostic,
        }
    }

    fn message(&self) -> String {
        match &self.kind {
            ProblemKind::InvalidToml { message } => format!("this is not valid TOML: {message}"),
            ProblemKind::MissingKey { key, .. } => format!("`{key}` is missing"),
            ProblemKind::UnknownKey {
                key, table: None, ..
            } => format!("unknown key `{key}`"),
            ProblemKind::UnknownKey {
                key,
                table: Some(table),
                ..
            } => format!("unknown key `{key}` in the table `{table}`"),
            ProblemKind::WrongType {
                key,
                is_entry,
                expected,
                found,
                ..
            } => {
                let entry = if *is_entry { "an entry of " } else { "" };
                format!("{entry}`{key}` must be {expected}, and this is {found}")
            }
            ProblemKind::InvalidPattern {
                key,
                fault: PatternFault::Blank,
                ..
            } => format!("an entry of `{key}` is blank, so it matches nothing"),
            ProblemKind::InvalidPattern {
                key,
                written,
                fault: PatternFault::LineBreak,
            } => format!("the entry `{written}` of `{key}` holds a line break"),
            ProblemKind::InvalidPattern {
                key,
                written,
                fault,
            } => format!("the entry `{written}` of `{key}` can never match: {fault}"),
            ProblemKind::NumberOutOfRange {
                key,
                written,
                range,
                ..
            } => format!(
                "`{key}` must be from {} to {}, and this is `{written}`",
                range.start(),
                range.end()
            ),
            ProblemKind::UnknownLineEnding { written } => format!(
                "`line-ending` must be `\"lf\"`, `\"crlf\"` or `\"cr\"`, and this is `{}`",
                toml_string(written)
            ),
            ProblemKind::InvalidMarker {
                key,
                fault: MarkerFault::Empty,
                ..
            } => format!("`{key}` is empty"),
            ProblemKind::InvalidMarker {
                key,
                written,
                fault,
            } => format!("`{key}` is `{written}`, which {fault}"),
            ProblemKind::SameMarkers {
                key,
                written,
                other,
                other_is_default,
            } => {
                let of = if *other_is_default {
                    "the default of "
                } else {
                    ""
                };
                format!("`{key}` is `{written}`, the same as {of}`{other}`")
            }
            ProblemKind::JavaVersionTooOld { written } => format!(
                "`java-version` is `{written}`, and Java {} is the oldest version that Ferrocup reads",
                JavaVersion::OLDEST
            ),
            ProblemKind::JavaVersionTooNew { written } => format!(
                "`java-version` is `{written}`, and Java {} is the newest version that this Ferrocup knows",
                JavaVersion::NEWEST
            ),
            ProblemKind::OtherFerrocupVersion { named } => {
                format!(
                    "this file is for Ferrocup `{named}`, and this is Ferrocup {FERROCUP_VERSION}"
                )
            }
            ProblemKind::InexactFerrocupVersion { written } => {
                format!("`ferrocup-version` must be one exact version, and `{written}` is not one")
            }
            ProblemKind::FerrocupVersionForm => {
                "`ferrocup-version` is not written in the one form that every tool can read"
                    .to_owned()
            }
            ProblemKind::FerrocupVersionHidden { line } => format!(
                "an editor's extension or a build tool reads line {line} in place of this \
                 `ferrocup-version`"
            ),
        }
    }

    /// What the person can do, with a line that would be right.
    fn help(&self) -> Option<String> {
        let version = Key::FerrocupVersion.definition();
        let version_line = format!("`{} = {}`", version.name, version.example);
        Some(match &self.kind {
            ProblemKind::InvalidToml { .. } => return None,
            ProblemKind::MissingKey { key, example } => {
                format!("add it above the first table, such as `{key} = {example}`")
            }
            ProblemKind::UnknownKey { advice, .. } => match advice {
                KeyAdvice::Closest(closest) => format!("the closest known key is `{closest}`"),
                KeyAdvice::BelongsIn(None) => "write it above the first table".to_owned(),
                KeyAdvice::BelongsIn(Some(table)) => {
                    format!("write it in the table `{table}`")
                }
                KeyAdvice::SetWhereItBelongs => {
                    "the file sets it where it belongs too, so remove it here".to_owned()
                }
                KeyAdvice::IsATable(name) => {
                    format!("it is a table of its own, which starts with `[{name}]`")
                }
                KeyAdvice::NoKeys => {
                    "this version of Ferrocup has no settings in that table".to_owned()
                }
            },
            ProblemKind::WrongType { example, .. } => format!("write it as in `{example}`"),
            ProblemKind::InvalidPattern { fault, .. } => help_for(fault).to_owned(),
            ProblemKind::NumberOutOfRange { key, example, .. } => {
                format!("write it as in `{key} = {example}`")
            }
            ProblemKind::UnknownLineEnding { .. } => {
                "`\"lf\"` is a line feed, `\"crlf\"` a carriage return and a line feed, and `\"cr\"` a \
                 carriage return"
                    .to_owned()
            }
            ProblemKind::InvalidMarker { fault, .. } => help_for_marker(*fault).to_owned(),
            ProblemKind::SameMarkers { .. } => {
                "one turns formatting off and the other turns it on, so give each its own text"
                    .to_owned()
            }
            ProblemKind::JavaVersionTooOld { .. } => {
                format!(
                    "the versions are {} to {}, such as `java-version = 17`",
                    JavaVersion::OLDEST,
                    JavaVersion::NEWEST
                )
            }
            ProblemKind::JavaVersionTooNew { .. } => format!(
                "use a newer Ferrocup, or set a version it knows, such as `java-version = {}`",
                JavaVersion::NEWEST
            ),
            ProblemKind::OtherFerrocupVersion { named } => {
                format!("run Ferrocup `{named}`, or change the line to {version_line}")
            }
            ProblemKind::InexactFerrocupVersion { .. } => format!("write it as in {version_line}"),
            ProblemKind::FerrocupVersionForm => {
                format!("write it on a line of its own, as {version_line}")
            }
            ProblemKind::FerrocupVersionHidden { .. } => {
                format!("make {version_line} the first line of the file")
            }
        })
    }
}

/// What the person can do about a text that no marker can have.
fn help_for_marker(fault: MarkerFault) -> &'static str {
    match fault {
        MarkerFault::Empty => "write the text of the comment, or remove the line for the default",
        MarkerFault::OuterWhitespace => {
            "remove it: the whitespace around the text of a comment does not count"
        }
        MarkerFault::LineTerminator { .. } => {
            "leave it out, because a marker is a comment on one line"
        }
        MarkerFault::CommentEnd { .. } => "leave it out, because it ends a comment",
    }
}

/// What the person can do about an entry that matches nothing.
fn help_for(fault: &PatternFault) -> &'static str {
    match fault {
        PatternFault::Blank => "remove it",
        PatternFault::Comment => {
            "for a name that starts with `#`, write a backslash first, as in `'\\#name'`"
        }
        PatternFault::LineBreak => "write each pattern as an entry of its own",
        PatternFault::NoName => "write a name, as in `/build/`",
        PatternFault::EmptyName => "write one `/` between two names",
        PatternFault::DotName => {
            "leave the `.` out, as in `/src/generated/`: a pattern starts at the folder of this file"
        }
        PatternFault::ZeroByte => "remove the zero byte",
        PatternFault::TrailingBackslash => {
            "a separator is `/`, as in `src/generated/`, and `'\\\\'` is a backslash in a name"
        }
        PatternFault::UnclosedBracket => {
            "close the set, as in `[ab]`, or write `'\\['` for a bracket in a name"
        }
        PatternFault::UnknownClass(_) => {
            "the classes are `alnum`, `alpha`, `blank`, `cntrl`, `digit`, `graph`, `lower`, \
             `print`, `punct`, `space`, `upper` and `xdigit`"
        }
        PatternFault::SlashInBrackets => "write the `/` without brackets",
        PatternFault::TooLarge => "write it as several patterns",
    }
}
