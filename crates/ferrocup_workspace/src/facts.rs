//! What is known about a path.

use std::path::Path;
use std::sync::Arc;

use ferrocup_config::{
    FactsError, FactsErrorKind, Kind, NoSettings, PathFacts, ReadFailure, Settings, left_out, read,
};
use ferrocup_text::{SourceText, TextError};

use crate::disk::{self, Entry, NotRead};
use crate::folders::{Folder, Names};
use crate::path::FilePath;
use crate::workspace::Workspace;

/// The name of the file that holds the settings of a project.
pub const FERROCUP_TOML: &str = "ferrocup.toml";

/// Why a path has no settings when no `ferrocup.toml` applies to it.
static NO_FILE: NoSettings = NoSettings::NoFile;

/// What applies to every entry of one folder, or to the folder itself.
#[derive(Clone, Debug)]
pub(crate) struct Place<'a> {
    /// The folder of the `ferrocup.toml` that applies, and what that file sets.
    settings: Option<(&'a Folder, &'a Result<Settings, NoSettings>)>,
}

impl<'a> Place<'a> {
    /// The facts of `path`, which this is the place of.
    fn facts(&self, path: &FilePath, kind: Kind) -> PathFacts<'a> {
        let applies = self
            .settings
            .and_then(|(folder, settings)| Some((&folder.matched, settings.as_ref().ok()?)));
        PathFacts {
            settings: match self.settings {
                Some((_, settings)) => settings.as_ref(),
                None => Err(&NO_FILE),
            },
            settings_from: self.settings.map(|(folder, _)| &folder.matched),
            left_out: left_out(applies, &path.matched(), kind, &[]),
        }
    }
}

impl Workspace {
    /// What is known about `path`, whether or not anything is there. `kind` says what it is, or what
    /// it would be.
    ///
    /// # Errors
    ///
    /// A `ferrocup.toml` or a folder that the answer needs can't be read. Neither is ever taken as
    /// absent, because the answer without it could be to format a file that should be left alone.
    pub fn facts(&self, path: &FilePath, kind: Kind) -> Result<PathFacts<'_>, FactsError> {
        Ok(self.place(path, kind)?.facts(path, kind))
    }

    /// What applies to `path`.
    fn place(&self, path: &FilePath, kind: Kind) -> Result<Place<'_>, FactsError> {
        let mut settings = None;
        for folder in self.upward(path, kind) {
            let folder = self.folders.get(folder);
            if let Some(entry) = self.names(folder)?.ferrocup_toml {
                settings = Some((folder, self.settings(folder, entry)?));
                break;
            }
        }
        Ok(Place { settings })
    }

    /// The folders that say something about `path`, from the deepest up.
    fn upward<'p>(&self, path: &'p FilePath, kind: Kind) -> impl Iterator<Item = &'p Path> {
        path.folders(kind).take_while(|folder| {
            self.highest
                .as_ref()
                .is_none_or(|highest| folder.starts_with(highest.as_path()))
        })
    }

    /// Which of the names that Ferrocup looks for `folder` holds.
    fn names(&self, folder: &Folder) -> Result<Names, FactsError> {
        folder
            .names
            .get_or_init(|| {
                let [ferrocup_toml] = disk::find(folder.path.as_path(), [FERROCUP_TOML])
                    .map_err(|failure| self.error(&folder.path, FactsErrorKind::Folder(failure)))?;
                Ok(Names { ferrocup_toml })
            })
            .clone()
    }

    /// What the `ferrocup.toml` in `folder` sets, which is there as `entry`.
    fn settings<'a>(
        &self,
        folder: &'a Folder,
        entry: Entry,
    ) -> Result<&'a Result<Settings, NoSettings>, FactsError> {
        let read_file = || {
            let path = folder.path.join(FERROCUP_TOML);
            let refused = |error| NoSettings::Refused {
                path: self.shown(&path),
                error,
            };
            let text = match disk::read(path.as_path()) {
                Ok(bytes) => SourceText::from_bytes(bytes),
                Err(NotRead::TooLarge { len }) => Err(TextError::TooLarge { len }),
                Err(NotRead::Failed(failure)) => {
                    let failure = failure_of(entry, failure);
                    return Err(self.error(&path, FactsErrorKind::Configuration(failure)));
                }
            };
            let text = match text {
                Ok(text) => text,
                Err(error) => return Ok(Err(refused(error))),
            };
            let file = read(&text);
            Ok(file
                .settings()
                .cloned()
                .ok_or_else(|| NoSettings::Problems {
                    path: self.shown(&path),
                    problems: file.problems().to_vec(),
                    text: Arc::new(text),
                }))
        };
        let read = folder.settings.get_or_init(read_file);
        read.as_ref().map_err(FactsError::clone)
    }

    fn error(&self, path: &FilePath, kind: FactsErrorKind) -> FactsError {
        FactsError {
            path: self.shown(path),
            kind,
        }
    }
}

/// Why a file that is there as `entry` could not be read. A link that leads nowhere is itself still
/// there, and is no file.
fn failure_of(entry: Entry, failure: ReadFailure) -> ReadFailure {
    match (entry, failure) {
        (Entry::Link, ReadFailure::NotFound) => ReadFailure::WrongKind,
        (_, failure) => failure,
    }
}
