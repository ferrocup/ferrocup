//! What a run works with, and the reading of a Java file.

use std::path::Path;
use std::sync::{Mutex, PoisonError, RwLock};

use ferrocup_config::{FactsWarning, Kind, ReadFailure};
use ferrocup_text::{SourceText, TextError};

use crate::disk;
use crate::folders::Folders;
use crate::path::{FilePath, PathError};
use crate::stop::StopFlag;

/// The files of one piece of work, such as one run of a command, and what was learned of the folders
/// they are in.
///
/// Each `ferrocup.toml` and each `.gitignore` file is read once. A change to one after that is not seen, so a program that lives
/// on makes a workspace for each piece of work. Threads can share one.
#[derive(Debug)]
pub struct Workspace {
    pub(crate) current: Option<FilePath>,
    /// The highest folder that is looked into on the way up. `None` is the top of the file system.
    pub(crate) highest: Option<FilePath>,
    /// Whether `.gitignore` files are read.
    pub(crate) reads_gitignore: bool,
    pub(crate) folders: Folders,
    pub(crate) warnings: Mutex<Vec<FactsWarning>>,
    /// Held by the one write that is going on, or by the reads that are.
    pub(crate) files: RwLock<()>,
    /// It is never set when nobody gave one.
    pub(crate) stop: StopFlag,
}

/// Why a file gives no text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// The file was read, or its size was, and Ferrocup refuses it as text.
    Refused(TextError),
    /// The file could not be read. The failure is never [`ReadFailure::TooLarge`].
    Failed(ReadFailure),
}

impl Workspace {
    /// A workspace whose relative paths start from the folder `current`. With `None`, a relative path
    /// is refused, and every path is shown in full.
    pub fn new(current: Option<FilePath>) -> Self {
        Self {
            current,
            highest: None,
            reads_gitignore: true,
            folders: Folders::default(),
            warnings: Mutex::default(),
            files: RwLock::default(),
            stop: StopFlag::default(),
        }
    }

    /// Reads no `.gitignore` file, so that none leaves a path out. What the configuration leaves out
    /// stays left out.
    #[must_use]
    pub fn without_gitignore(self) -> Self {
        Self {
            reads_gitignore: false,
            ..self
        }
    }

    /// Starts no write once `stop` is set, and ends a walk. A write that has begun by then is finished,
    /// so a stop never cuts one short.
    #[must_use]
    pub fn stopped_by(self, stop: StopFlag) -> Self {
        Self { stop, ..self }
    }

    /// Whether the flag of [`stopped_by`](Self::stopped_by) is set. No write starts then.
    pub fn is_stopped(&self) -> bool {
        self.stop.is_set()
    }

    /// Looks into no folder above `highest`. This is for a test, so that what is above its own folder
    /// can't change its answer.
    #[must_use]
    pub fn looking_no_higher_than(self, highest: FilePath) -> Self {
        Self {
            highest: Some(highest),
            ..self
        }
    }

    /// The path that `given` names, as [`FilePath::new`] reads it.
    ///
    /// # Errors
    ///
    /// Refuses what [`FilePath::new`] refuses.
    pub fn path(&self, given: &Path) -> Result<FilePath, PathError> {
        FilePath::new(given, self.current.as_ref())
    }

    /// The path as it is shown to a person, as [`FilePath::shown`] gives it.
    pub fn shown(&self, path: &FilePath) -> String {
        path.shown(self.current.as_ref())
    }

    /// What is at `path`, or what a link there leads to. It is `None` where nothing is, and where a link
    /// leads nowhere. Nothing is opened to find out.
    ///
    /// # Errors
    ///
    /// Something is there that is neither a file nor a folder, or the system does not say what it is.
    /// The failure is never [`ReadFailure::NotFound`].
    pub fn kind(&self, path: &FilePath) -> Result<Option<Kind>, ReadFailure> {
        match disk::kind(path.as_path()) {
            Ok(kind) => Ok(Some(kind)),
            Err(ReadFailure::NotFound) => Ok(None),
            Err(failure) => Err(failure),
        }
    }

    /// The warnings met since this was last called. Each comes once.
    pub fn take_warnings(&self) -> Vec<FactsWarning> {
        // A thread that panicked can't have left the list half changed.
        let mut warnings = self.warnings.lock().unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *warnings)
    }

    pub(crate) fn warn(&self, warning: FactsWarning) {
        self.warnings
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(warning);
    }

    /// The text of the file at `path`, or of the file that a link there leads to. The file is read
    /// again each time. It waits for a [write](Self::write) of this workspace that is going on, so it
    /// never gives a part of a new text: another path may lead to the file that is written.
    ///
    /// # Errors
    ///
    /// Refuses a file that `ferrocup_text` refuses as text, and one that can't be read. What is no
    /// file, such as a pipe, is told apart before it is opened.
    pub fn read(&self, path: &FilePath) -> Result<SourceText, ReadError> {
        let read = {
            // It guards the files, and nothing in memory that a panic could leave half changed.
            let _reading = self.files.read().unwrap_or_else(PoisonError::into_inner);
            disk::read(path.as_path())
        };
        match read {
            Ok(bytes) => SourceText::from_bytes(bytes).map_err(ReadError::Refused),
            Err(disk::NotRead::TooLarge { len }) => {
                Err(ReadError::Refused(TextError::TooLarge { len }))
            }
            Err(disk::NotRead::Failed(failure)) => Err(ReadError::Failed(failure)),
        }
    }
}
