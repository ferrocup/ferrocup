//! What is known about a path.

use std::path::Path;
use std::sync::Arc;

use ferrocup_config::{
    FactsError, FactsErrorKind, FactsWarning, Kind, NoSettings, PathFacts, PatternList,
    ReadFailure, Settings, TextPath, left_out, read,
};
use ferrocup_text::{SourceText, TextError};

use crate::disk::{self, Entry, Listed, ListedKind, NotRead};
use crate::folders::{Folder, Names};
use crate::path::FilePath;
use crate::workspace::Workspace;

/// The name of the file that holds the settings of a project.
pub const FERROCUP_TOML: &str = "ferrocup.toml";

/// The name of the file that says what Git ignores.
pub const GITIGNORE: &str = ".gitignore";

/// The name of the entry that makes a folder the root of what is in it.
const GIT: &str = ".git";

/// Why a path has no settings when no `ferrocup.toml` applies to it.
static NO_FILE: NoSettings = NoSettings::NoFile;

/// What applies to a path, or to every entry of one folder.
#[derive(Debug)]
pub(crate) struct Place<'a> {
    /// The folder of the `ferrocup.toml` that applies, and what that file sets.
    settings: Option<(&'a Folder, &'a Result<Settings, NoSettings>)>,
    /// Each `.gitignore` file that applies, with its folder, from the root down.
    gitignores: Vec<(&'a TextPath, &'a PatternList)>,
}

impl<'a> Place<'a> {
    /// The facts of `path`, which this is the place of.
    pub(crate) fn facts(&self, path: &FilePath, kind: Kind) -> PathFacts<'a> {
        let applies = self
            .settings
            .and_then(|(folder, settings)| Some((&folder.matched, settings.as_ref().ok()?)));
        PathFacts {
            settings: match self.settings {
                Some((_, settings)) => settings.as_ref(),
                None => Err(&NO_FILE),
            },
            settings_from: self.settings.map(|(folder, _)| &folder.matched),
            left_out: left_out(applies, &path.matched(), kind, &self.gitignores),
        }
    }
}

impl Workspace {
    /// What is known about `path`, whether or not anything is there. `kind` says what it is, or what
    /// it would be.
    ///
    /// # Errors
    ///
    /// A `ferrocup.toml`, a `.gitignore` file or a folder that the answer needs can't be read. None of
    /// them is ever taken as absent, because the answer without it could be to format a file that
    /// should be left alone.
    pub fn facts(&self, path: &FilePath, kind: Kind) -> Result<PathFacts<'_>, FactsError> {
        // A folder's own `.gitignore` file says nothing about the folder.
        let place = self.place(self.upward(path, kind), self.upward(path, Kind::File))?;
        Ok(place.facts(path, kind))
    }

    /// What applies to every entry of `folder`.
    pub(crate) fn place_of_entries(&self, folder: &FilePath) -> Result<Place<'_>, FactsError> {
        let folders = || self.upward(folder, Kind::Folder);
        self.place(folders(), folders())
    }

    /// Whether `folder` is the `.git` of the folder it is in. Its path may have the name in another case,
    /// and the system says whether that is the same folder.
    pub(crate) fn is_git(folder: &Path) -> bool {
        let Some(name) = folder.file_name() else {
            return false;
        };
        name == GIT
            || name.eq_ignore_ascii_case(GIT)
                && disk::is_same_entry(folder, &folder.with_file_name(GIT))
    }

    /// Keeps which names `folder` holds, when a whole listing of it can tell.
    pub(crate) fn keep_names(&self, folder: &FilePath, listed: &[Listed]) {
        // One that can be listed and not entered is an error when it is asked for the names. That
        // must not depend on whether a walk came first.
        if !disk::can_be_entered(folder.as_path()) {
            return;
        }
        // Only the system knows whether it finds an entry that has one of the names in another case.
        let in_another_case = |listed: &Listed| {
            [FERROCUP_TOML, GIT, GITIGNORE]
                .iter()
                .any(|name| listed.name != *name && listed.name.eq_ignore_ascii_case(name))
        };
        if listed.iter().any(in_another_case) {
            return;
        }
        let find = |name: &str| {
            let listed = listed.iter().find(|listed| listed.name == name)?;
            Some(match listed.kind {
                ListedKind::Link => Entry::Link,
                ListedKind::File | ListedKind::Folder | ListedKind::Other => Entry::Other,
            })
        };
        let names = Names {
            ferrocup_toml: find(FERROCUP_TOML),
            has_git: find(GIT).is_some(),
            gitignore: find(GITIGNORE),
        };
        // It may be known already, and what is known first stays.
        let _ = self.folders.get(folder.as_path()).names.set(Ok(names));
    }

    /// What applies to a path. `folders` are the ones that decide its settings and its root, and
    /// `above` the ones that it is an entry of or below. Both go from the deepest up.
    fn place<'p>(
        &self,
        folders: impl Iterator<Item = &'p Path>,
        above: impl Iterator<Item = &'p Path>,
    ) -> Result<Place<'_>, FactsError> {
        let mut settings = None;
        let mut root = None;
        for folder in folders {
            let folder = self.folders.get(folder);
            let names = self.names(folder)?;
            if let Some(entry) = names.ferrocup_toml
                && settings.is_none()
            {
                settings = Some((folder, self.settings(folder, entry)?));
            }
            if names.has_git && root.is_none() {
                root = Some(folder);
            }
            if settings.is_some() && (root.is_some() || !self.reads_gitignore) {
                break;
            }
        }
        let mut gitignores = Vec::new();
        if self.reads_gitignore
            && let Some(root) = root.or(settings.map(|(folder, _)| folder))
        {
            let root = root.path.as_path();
            let mut folders: Vec<&Path> = above
                .take_while(|folder| folder.starts_with(root))
                .collect();
            folders.reverse();
            // No `.gitignore` file inside a `.git` folder is read, also for a path that is in one.
            let outside_git = folders
                .into_iter()
                .take_while(|folder| *folder == root || !Self::is_git(folder));
            for folder in outside_git {
                let folder = self.folders.get(folder);
                if let Some(entry) = self.names(folder)?.gitignore
                    && let Some(list) = self.gitignore(folder, entry)?
                {
                    gitignores.push((&folder.matched, list));
                }
            }
        }
        Ok(Place {
            settings,
            gitignores,
        })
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
                let path = folder.path.as_path();
                let found = if self.reads_gitignore {
                    disk::find(path, [FERROCUP_TOML, GIT, GITIGNORE])
                } else {
                    disk::find(path, [FERROCUP_TOML]).map(|[toml]| [toml, None, None])
                };
                let [ferrocup_toml, git, gitignore] = found
                    .map_err(|failure| self.error(&folder.path, FactsErrorKind::Folder(failure)))?;
                Ok(Names {
                    ferrocup_toml,
                    has_git: git.is_some(),
                    gitignore,
                })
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

    /// The lines of the `.gitignore` file in `folder`, which is there as `entry`. A link is not read.
    fn gitignore<'a>(
        &self,
        folder: &'a Folder,
        entry: Entry,
    ) -> Result<Option<&'a PatternList>, FactsError> {
        let read_file = || {
            let path = folder.path.join(GITIGNORE);
            if entry == Entry::Link {
                self.warn(FactsWarning::LinkedGitignore {
                    path: self.shown(&path),
                });
                return Ok(None);
            }
            match disk::read(path.as_path()) {
                Ok(bytes) => Ok(Some(PatternList::from_gitignore(&bytes))),
                Err(not_read) => {
                    let failure = match not_read {
                        NotRead::TooLarge { .. } => ReadFailure::TooLarge,
                        NotRead::Failed(failure) => failure,
                    };
                    Err(self.error(&path, FactsErrorKind::Gitignore(failure)))
                }
            }
        };
        let read = folder.gitignore.get_or_init(read_file);
        read.as_ref().map(Option::as_ref).map_err(FactsError::clone)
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
