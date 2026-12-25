//! What is known about a path, and the words for when it is not.

use std::sync::Arc;

use ferrocup_diagnostics::{Diagnostic, Subject};
use ferrocup_text::{SourceText, TextError};

use crate::keys::{DefaultValue, Key};
use crate::left_out::LeftOut;
use crate::problem::Problem;
use crate::settings::Settings;
use crate::text_path::{Kind, TextPath};

/// The folder whose `ferrocup.toml` applies to `path`, of the folders that hold one: the deepest at
/// or above it. The one in a folder itself applies to that folder.
///
/// Nothing of any other `ferrocup.toml` is used for the path.
pub fn closest<'a>(
    folders: impl IntoIterator<Item = &'a TextPath>,
    path: &TextPath,
    kind: Kind,
) -> Option<&'a TextPath> {
    folders
        .into_iter()
        .filter(|folder| path.below(folder).is_some() || (kind == Kind::Folder && *folder == path))
        // Each of them is the start of the same path, so the longest is the deepest.
        .max_by_key(|folder| folder.as_str().len())
}

/// What is known about one path before its text is looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathFacts<'a> {
    /// The settings for the path, or why it has none.
    pub settings: Result<&'a Settings, &'a NoSettings>,
    /// The folder of the `ferrocup.toml` that applies, also when that file gives no settings. It is
    /// `None` when there is no such file.
    pub settings_from: Option<&'a TextPath>,
    /// What leaves the path out.
    pub left_out: LeftOut,
}

/// Why a path has no settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoSettings {
    /// No `ferrocup.toml` is at or above the path.
    NoFile,
    /// The `ferrocup.toml` that applies has an error.
    Problems {
        /// The path of that file, as it is shown to a person.
        path: String,
        /// Its text, which the places of the problems are in.
        text: Arc<SourceText>,
        /// Everything that is wrong with it.
        problems: Vec<Problem>,
    },
    /// The `ferrocup.toml` that applies is no text that Ferrocup reads.
    Refused {
        /// The path of that file, as it is shown to a person.
        path: String,
        /// Why it was refused.
        error: TextError,
    },
}

impl NoSettings {
    /// What the [diagnostics](Self::to_diagnostics) are about: the `ferrocup.toml`, or where there is
    /// none, the path that was asked about, which is given as it is shown to a person.
    pub fn subject<'a>(&'a self, asked: &'a str) -> Subject<'a> {
        match self {
            Self::NoFile => Subject::File { path: asked },
            Self::Problems { path, text, .. } => Subject::Text { path, text },
            Self::Refused { path, .. } => Subject::File { path },
        }
    }

    /// The reason in the form that the command line and an editor show.
    pub fn to_diagnostics(&self) -> Vec<Diagnostic> {
        match self {
            Self::NoFile => {
                let lines: Vec<String> = Key::ALL
                    .into_iter()
                    .map(Key::definition)
                    .filter(|definition| definition.default == DefaultValue::Required)
                    .map(|definition| format!("`{} = {}`", definition.name, definition.example))
                    .collect();
                vec![
                    Diagnostic::error("no `ferrocup.toml` is at or above this path").with_help(
                        format!(
                            "create one in the top folder of the project, with the lines {}",
                            lines.join(" and ")
                        ),
                    ),
                ]
            }
            Self::Problems { problems, .. } => {
                problems.iter().map(Problem::to_diagnostic).collect()
            }
            Self::Refused { error, .. } => vec![refusal(error)],
        }
    }
}

/// The words for a `ferrocup.toml` that was refused as text.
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

/// Why the facts of a path cannot be given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactsError {
    /// The path that failed, as it is shown to a person. It may be a folder above the path that was
    /// asked about, or a file in one.
    pub path: String,
    /// What failed.
    pub kind: FactsErrorKind,
}

/// What failed, in a [`FactsError`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FactsErrorKind {
    /// A `ferrocup.toml` that applies could not be read.
    Configuration(ReadFailure),
    /// A `.gitignore` file that applies could not be read.
    Gitignore(ReadFailure),
    /// A folder could not be looked at.
    Folder(ReadFailure),
    /// The last name of [`FactsError::path`] is spelled in another way than the disk spells it.
    Spelling {
        /// The name on the disk, when exactly one differs only in case.
        on_disk: Option<String>,
    },
}

/// Why something could not be read. It is chosen from the kind of the system's error, whose own
/// words differ by platform and by language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadFailure {
    /// It is gone.
    NotFound,
    /// The system does not let this person read it.
    PermissionDenied,
    /// It is something else than it should be: a folder or a pipe in the place of a file, or a file
    /// in the place of a folder.
    WrongKind,
    /// Another program holds it, and lets no other read it. Only Windows says so.
    InUse,
    /// It has more bytes than Ferrocup reads. This is for a `.gitignore` file alone: a `ferrocup.toml`
    /// that is too large is [refused as text](NoSettings::Refused).
    TooLarge,
    /// Anything else.
    Other,
}

impl ReadFailure {
    /// The words for it. `expected` is what should be there, such as `file`.
    fn words(self, expected: &str) -> String {
        match self {
            Self::NotFound => "it is no longer there".to_owned(),
            Self::PermissionDenied => "permission is denied".to_owned(),
            Self::WrongKind => format!("it is not a {expected}"),
            Self::InUse => "another program holds it".to_owned(),
            Self::TooLarge => "it is too large".to_owned(),
            Self::Other => "the system reports an error".to_owned(),
        }
    }
}

impl FactsError {
    /// What the [diagnostic](Self::to_diagnostic) is about.
    pub fn subject(&self) -> Subject<'_> {
        Subject::File { path: &self.path }
    }

    /// The error in the form that the command line and an editor show.
    pub fn to_diagnostic(&self) -> Diagnostic {
        match &self.kind {
            FactsErrorKind::Configuration(failure) => Diagnostic::error(format!(
                "cannot read this `ferrocup.toml`: {}",
                failure.words("file")
            )),
            FactsErrorKind::Gitignore(failure) => Diagnostic::error(format!(
                "cannot read this `.gitignore`: {}",
                failure.words("file")
            )),
            FactsErrorKind::Folder(failure) => Diagnostic::error(format!(
                "cannot look into this folder: {}",
                failure.words("folder")
            )),
            FactsErrorKind::Spelling { on_disk } => {
                let error = Diagnostic::error(
                    "the last name of this path is spelled another way on the disk",
                );
                match on_disk {
                    Some(name) => error.with_help(format!("write it as `{name}`")),
                    None => error,
                }
            }
        }
    }
}

/// Something that a person should know about the facts of a path, though the facts are right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FactsWarning {
    /// A `.gitignore` is a symbolic link, so it was not read. Git does not read one either.
    LinkedGitignore {
        /// Its path, as it is shown to a person.
        path: String,
    },
}

impl FactsWarning {
    /// What the [diagnostic](Self::to_diagnostic) is about.
    pub fn subject(&self) -> Subject<'_> {
        match self {
            Self::LinkedGitignore { path } => Subject::File { path },
        }
    }

    /// The warning in the form that the command line and an editor show.
    pub fn to_diagnostic(&self) -> Diagnostic {
        match self {
            Self::LinkedGitignore { .. } => {
                Diagnostic::warning("this `.gitignore` is a symbolic link, so it is not read")
                    .with_note("Git does not read one that is a link either")
                    .with_help("put a file in its place")
            }
        }
    }
}
