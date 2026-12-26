//! What is said about a file that is left as it is.

use std::sync::Arc;

use ferrocup_config::NoSettings;
use ferrocup_diagnostics::{Diagnostic, Subject};
use ferrocup_text::SourceText;

/// Why a file is reported, for a caller that has to choose by it. What a person is told is in the
/// diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// The path has no settings.
    NoSettings,
}

/// A file that is left as it is, with the diagnostics that say why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reported {
    reason: Reason,
    about: About,
    diagnostics: Vec<Diagnostic>,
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
