//! What is said about a file that is left as it is.

use std::sync::Arc;

use ferrocup_config::NoSettings;
use ferrocup_diagnostics::{Diagnostic, Subject};
use ferrocup_java_parser::SyntaxError;
use ferrocup_text::{SourceText, TextError};

/// The most syntax errors that are shown for one file. The later ones are often consequences of the
/// first, and a file with one is left as it is anyway.
pub const SYNTAX_ERRORS_SHOWN: usize = 100;

/// Why a file is reported, for a caller that has to choose by it. What a person is told is in the
/// diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The path has no settings.
    NoSettings,
    /// The bytes are no text that Ferrocup reads.
    Refused,
    /// The text has a syntax error, or a construct that its Java version does not have.
    SyntaxError,
    /// The formatted text would have more bytes than a `u32` can count.
    TooLarge,
}

/// A file that is left as it is, with the diagnostics that say why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reported {
    reason: Reason,
    about: About,
    diagnostics: Vec<Diagnostic>,
    left_out: u32,
}

/// What the diagnostics are about. A range in one is a place in this text and in no other.
#[derive(Clone, Debug, PartialEq, Eq)]
enum About {
    /// The Java file.
    JavaFile,
    /// The `ferrocup.toml` that applies to it.
    Configuration {
        /// Its path, as it is shown to a person.
        path: String,
        /// Its text, unless it was refused.
        text: Option<Arc<SourceText>>,
    },
}

impl Reported {
    /// The report of a path that has no settings.
    pub(crate) fn no_settings(reason: &NoSettings) -> Self {
        let configuration = |path: &String, text| About::Configuration {
            path: path.clone(),
            text,
        };
        let about = match reason {
            NoSettings::NoFile => About::JavaFile,
            NoSettings::Problems { path, text, .. } => configuration(path, Some(Arc::clone(text))),
            NoSettings::Refused { path, .. } => configuration(path, None),
        };
        Self {
            reason: Reason::NoSettings,
            about,
            diagnostics: reason.to_diagnostics(),
            left_out: 0,
        }
    }

    /// The report of bytes that were refused as text.
    pub(crate) fn refused(error: &TextError) -> Self {
        Self::java_file(Reason::Refused, vec![refusal(error)])
    }

    /// The report of a text with these errors, of which there is at least one. They are in the order of
    /// where each starts, and only the first are put into words.
    pub(crate) fn syntax_errors(errors: Vec<SyntaxError>) -> Self {
        let left_out = errors.len().saturating_sub(SYNTAX_ERRORS_SHOWN);
        let shown = errors.into_iter().take(SYNTAX_ERRORS_SHOWN);
        Self {
            left_out: u32::try_from(left_out).unwrap_or(u32::MAX),
            ..Self::java_file(Reason::SyntaxError, shown.map(Diagnostic::from).collect())
        }
    }

    /// The report of a text that would be too large once it is formatted.
    pub(crate) fn too_large() -> Self {
        let diagnostic = Diagnostic::error(format!(
            "once formatted, this file would have more than {} bytes, which is the most that Ferrocup reads",
            u32::MAX
        ));
        Self::java_file(Reason::TooLarge, vec![diagnostic])
    }

    fn java_file(reason: Reason, diagnostics: Vec<Diagnostic>) -> Self {
        Self {
            reason,
            about: About::JavaFile,
            diagnostics,
            left_out: 0,
        }
    }

    /// Why the file is reported.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What is wrong. There is always at least one.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// How many more syntax errors the text has than there are [diagnostics](Self::diagnostics).
    /// Whoever shows the diagnostics says so when it is not 0.
    pub fn left_out(&self) -> u32 {
        self.left_out
    }

    /// The path of the `ferrocup.toml` that the diagnostics are about, as it is shown to a person, or
    /// `None` when they are about the Java file. Every file under that `ferrocup.toml` gets the same
    /// diagnostics, so a caller can show them once.
    pub fn configuration(&self) -> Option<&str> {
        match &self.about {
            About::JavaFile => None,
            About::Configuration { path, .. } => Some(path),
        }
    }

    /// What the diagnostics are about, in the form that shows them. `path` is the Java file's, as it
    /// is shown to a person, and `text` is its text when it has one. Neither is used when they are
    /// about a `ferrocup.toml`.
    pub fn subject<'a>(&'a self, path: &'a str, text: Option<&'a SourceText>) -> Subject<'a> {
        let (path, text) = match &self.about {
            About::JavaFile => (path, text),
            About::Configuration { path, text } => (path.as_str(), text.as_deref()),
        };
        match text {
            Some(text) => Subject::Text { path, text },
            None => Subject::File { path },
        }
    }
}

/// The words for a Java file whose bytes were refused.
fn refusal(error: &TextError) -> Diagnostic {
    match error {
        TextError::TooLarge { len } => Diagnostic::error(format!(
            "this file has {len} bytes, and Ferrocup reads at most {}",
            u32::MAX
        )),
        TextError::ByteOrderMark => Diagnostic::error("this file starts with a byte-order mark")
            .with_help("save it as UTF-8 without a byte-order mark"),
        TextError::InvalidUtf8 { at, .. } => Diagnostic::error(format!(
            "this file is not UTF-8: byte {} of line {} is not part of a character",
            u64::from(at.column) + 1,
            u64::from(at.line) + 1
        ))
        .with_help("save it as UTF-8"),
    }
}
