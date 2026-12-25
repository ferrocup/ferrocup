//! From the paths that a person names to the Java files below them.

use std::collections::{HashSet, VecDeque};

use ferrocup_config::{FactsError, Kind, PathFacts, ReadFailure};

use crate::disk::{self, ListedKind};
use crate::path::FilePath;
use crate::workspace::Workspace;

/// A file that a walk gives. Nothing leaves it out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found<'a> {
    /// The path of the file.
    pub path: FilePath,
    /// The same that [`Workspace::facts`] gives. The file may have no settings.
    pub facts: PathFacts<'a>,
}

/// Something that a walk could not work out. The walk goes on after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WalkError {
    /// What it is about.
    pub path: FilePath,
    /// What is wrong.
    pub kind: WalkErrorKind,
}

/// What is wrong, in a [`WalkError`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WalkErrorKind {
    /// This is a named path. Nothing is there, or something that is neither a file nor a folder, or
    /// the system does not say what it is.
    Named(ReadFailure),
    /// This folder can't be listed, so nothing below it is given.
    Folder(ReadFailure),
    /// The facts of this file or folder can't be given. A folder is then not entered.
    Facts(FactsError),
}

impl Workspace {
    /// The files at and below the `named` paths that are not left out, each with its facts, and what
    /// went wrong on the way.
    ///
    /// The files come in no order that means anything. One that two of the paths reach by the same
    /// text comes once.
    ///
    /// Below a named folder, the walk passes over links, and does not enter a folder that is left out
    /// or one named `.git`. The named folder itself is walked in any case, unless its facts can't be
    /// given.
    pub fn walk(&self, named: &[FilePath]) -> Walk<'_> {
        Walk {
            workspace: self,
            named: named.iter().cloned().collect(),
            seen: HashSet::new(),
            folders: Vec::new(),
            listed: HashSet::new(),
            ready: VecDeque::new(),
        }
    }
}

/// The files that [`Workspace::walk`] finds. They are looked for as they are asked for.
///
/// The [stop flag](crate::StopFlag) of the workspace is asked before each named path is looked at and
/// before each folder is listed. Once it is set, the walk ends after what it has found already, so
/// `None` does not mean then that everything was found.
#[derive(Debug)]
pub struct Walk<'a> {
    workspace: &'a Workspace,
    /// The named paths that were not looked at yet. No folder is listed before all of them were, so
    /// that a named file is known when the walk of a folder meets it.
    named: VecDeque<FilePath>,
    /// The named paths that were looked at.
    seen: HashSet<FilePath>,
    /// The folders to list.
    folders: Vec<FilePath>,
    /// The folders that were listed.
    listed: HashSet<FilePath>,
    /// What was found and not given yet.
    ready: VecDeque<Result<Found<'a>, WalkError>>,
}

impl<'a> Iterator for Walk<'a> {
    type Item = Result<Found<'a>, WalkError>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(ready) = self.ready.pop_front() {
                return Some(ready);
            }
            if self.workspace.stop.is_set() {
                return None;
            }
            if let Some(path) = self.named.pop_front() {
                self.look_at_named(path);
            } else {
                let folder = self.folders.pop()?;
                self.look_into(&folder);
            }
        }
    }
}

impl Walk<'_> {
    fn look_at_named(&mut self, path: FilePath) {
        if !self.seen.insert(path.clone()) {
            return;
        }
        match disk::kind(path.as_path()) {
            Ok(kind) => match self.workspace.facts(&path, kind) {
                // What leaves out the folder that a walk starts in is not asked.
                Ok(_) if kind == Kind::Folder => self.folders.push(path),
                Ok(facts) => self.take(path, facts),
                Err(error) => self.fail(path, WalkErrorKind::Facts(error)),
            },
            Err(failure) => self.fail(path, WalkErrorKind::Named(failure)),
        }
    }

    fn look_into(&mut self, folder: &FilePath) {
        if !self.listed.insert(folder.clone()) {
            return;
        }
        let entries = match disk::list(folder.as_path()) {
            Ok(entries) => entries,
            Err(failure) => return self.fail(folder.clone(), WalkErrorKind::Folder(failure)),
        };
        // The three names most often need not be looked for again.
        self.workspace.keep_names(folder, &entries);
        let place = self.workspace.place_of_entries(folder);
        for entry in entries {
            let kind = match entry.kind {
                ListedKind::File => Kind::File,
                ListedKind::Folder => Kind::Folder,
                ListedKind::Link | ListedKind::Other => continue,
            };
            let path = folder.entry(&entry.name);
            let is_passed_over = match kind {
                Kind::File => self.seen.contains(&path),
                Kind::Folder => Workspace::is_git(path.as_path()),
            };
            if is_passed_over {
                continue;
            }
            let facts = match &place {
                Ok(place) => place.facts(&path, kind),
                Err(error) => {
                    self.fail(path, WalkErrorKind::Facts(error.clone()));
                    continue;
                }
            };
            if kind == Kind::File {
                self.take(path, facts);
            } else if !is_left_out(&facts) {
                self.folders.push(path);
            }
        }
    }

    fn fail(&mut self, path: FilePath, kind: WalkErrorKind) {
        self.ready.push_back(Err(WalkError { path, kind }));
    }
}

impl<'a> Walk<'a> {
    fn take(&mut self, path: FilePath, facts: PathFacts<'a>) {
        if !is_left_out(&facts) {
            self.ready.push_back(Ok(Found { path, facts }));
        }
    }
}

fn is_left_out(facts: &PathFacts<'_>) -> bool {
    facts.left_out.by_gitignore.is_some() || facts.left_out.by_configuration.is_some()
}
