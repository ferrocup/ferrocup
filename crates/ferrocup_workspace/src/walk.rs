//! From the paths that a person names to the Java files below them.

use std::collections::{HashSet, VecDeque};

use ferrocup_config::{FactsError, Kind, PathFacts, ReadFailure};

use crate::disk::{self, Listed, ListedKind};
use crate::facts::Place;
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

/// A file that nothing leaves out and that a walk does not reach, from [`Workspace::not_reached`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotReached<'a> {
    /// The folder that the walk starts in.
    pub start: FilePath,
    /// Where the walk stops short of the file: the file itself, or a folder above it and below
    /// `start`.
    pub at: FilePath,
    /// Why it does.
    pub why: PassedOver<'a>,
}

/// Why a walk goes past an entry of a folder that it lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PassedOver<'a> {
    /// It is a symbolic link, or on Windows a junction.
    Link,
    /// It is a folder named `.git`.
    Git,
    /// It is a folder that is left out. These are its facts, which say by what.
    LeftOut(PathFacts<'a>),
}

/// What a walk does with an entry of a folder that it lists.
enum Step<'a> {
    /// It is a file, which is given when its facts do not leave it out.
    Take(PathFacts<'a>),
    /// It is a folder, which is listed next.
    Enter,
    PassOver(PassedOver<'a>),
    /// It is neither a file nor a folder nor a link.
    Ignore,
    Fail(FactsError),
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

    /// Why a [walk](Self::walk) does not reach the file at `path`, though its facts do not leave it
    /// out. The walk is one of the current folder, or where the file is not below that, of the folder of
    /// the `ferrocup.toml` that applies to the file.
    ///
    /// It is `None` when the walk gives the file, and wherever that is not certain: when `path` is
    /// no file, when the file is left out, when there is no folder to start in, when something can't
    /// be read, and when a folder on the way has the next name in another case.
    ///
    /// This takes the steps of the walk along `path`, so it may read a `.gitignore` file that has no
    /// say in the facts of `path`, and meet a [warning](Self::take_warnings) about one.
    pub fn not_reached(&self, path: &FilePath) -> Option<NotReached<'_>> {
        if disk::kind(path.as_path()) != Ok(Kind::File) {
            return None;
        }
        let facts = self.facts(path, Kind::File).ok()?;
        if is_left_out(&facts) {
            return None;
        }
        let is_below = |folder: &&FilePath| path.as_path().starts_with(folder.as_path());
        let start = match self.current.as_ref().filter(is_below) {
            Some(current) => current.clone(),
            None => path.at_or_above(facts.settings_from?)?,
        };
        let mut at = start.clone();
        for name in path.as_path().strip_prefix(start.as_path()).ok()? {
            let entries = self.list(&at).ok()?;
            let entry = entries.iter().find(|entry| entry.name == name)?;
            let place = self.place_of_entries(&at);
            at = at.entry(name);
            match Self::step(&place, &at, entry.kind) {
                Step::Enter => {}
                Step::PassOver(why) => return Some(NotReached { start, at, why }),
                Step::Take(_) | Step::Ignore | Step::Fail(_) => return None,
            }
        }
        None
    }

    /// The entries of `folder`, for a walk.
    fn list(&self, folder: &FilePath) -> Result<Vec<Listed>, ReadFailure> {
        let entries = disk::list(folder.as_path())?;
        // The three names most often need not be looked for again.
        self.keep_names(folder, &entries);
        Ok(entries)
    }

    /// What a walk does with the entry at `path`, which was listed as `kind`. `place` is the one of
    /// the entries of its folder.
    fn step<'a>(
        place: &Result<Place<'a>, FactsError>,
        path: &FilePath,
        kind: ListedKind,
    ) -> Step<'a> {
        let kind = match kind {
            ListedKind::File => Kind::File,
            ListedKind::Folder if Self::is_git(path.as_path()) => {
                return Step::PassOver(PassedOver::Git);
            }
            ListedKind::Folder => Kind::Folder,
            ListedKind::Link => return Step::PassOver(PassedOver::Link),
            ListedKind::Other => return Step::Ignore,
        };
        let facts = match place {
            Ok(place) => place.facts(path, kind),
            Err(error) => return Step::Fail(error.clone()),
        };
        match kind {
            Kind::File => Step::Take(facts),
            Kind::Folder if is_left_out(&facts) => Step::PassOver(PassedOver::LeftOut(facts)),
            Kind::Folder => Step::Enter,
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
        let entries = match self.workspace.list(folder) {
            Ok(entries) => entries,
            Err(failure) => return self.fail(folder.clone(), WalkErrorKind::Folder(failure)),
        };
        let place = self.workspace.place_of_entries(folder);
        for entry in entries {
            let path = folder.entry(&entry.name);
            if entry.kind == ListedKind::File && self.seen.contains(&path) {
                continue;
            }
            match Workspace::step(&place, &path, entry.kind) {
                Step::Take(facts) => self.take(path, facts),
                Step::Enter => self.folders.push(path),
                Step::PassOver(_) | Step::Ignore => {}
                Step::Fail(error) => self.fail(path, WalkErrorKind::Facts(error)),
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
