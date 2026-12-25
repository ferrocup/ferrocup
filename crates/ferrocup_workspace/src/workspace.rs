//! What a run works with, and the reading of a Java file.

use std::path::Path;

use ferrocup_config::ReadFailure;
use ferrocup_text::{SourceText, TextError};

use crate::disk;
use crate::path::{FilePath, PathError};

/// The files of one piece of work, such as one run of a command.
#[derive(Debug)]
pub struct Workspace {
    current: Option<FilePath>,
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
        Self { current }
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

    /// The text of the file at `path`, or of the file that a link there leads to. The file is read
    /// again each time.
    ///
    /// # Errors
    ///
    /// Refuses a file that `ferrocup_text` refuses as text, and one that can't be read. What is no
    /// file, such as a pipe, is told apart before it is opened.
    pub fn read(&self, path: &FilePath) -> Result<SourceText, ReadError> {
        match disk::read(path.as_path()) {
            Ok(bytes) => SourceText::from_bytes(bytes).map_err(ReadError::Refused),
            Err(disk::NotRead::TooLarge { len }) => {
                Err(ReadError::Refused(TextError::TooLarge { len }))
            }
            Err(disk::NotRead::Failed(failure)) => Err(ReadError::Failed(failure)),
        }
    }
}
