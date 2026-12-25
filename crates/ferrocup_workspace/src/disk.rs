//! Every call that touches the file system.
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "this module alone, of all the code that ships, touches the file system"
)]

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, Prefix};

use ferrocup_config::{Kind, ReadFailure};

use crate::path::FilePath;

/// The folder that the process runs in, as the system gives it.
///
/// # Errors
///
/// The system can't give it, such as when the folder is gone.
pub fn current_folder() -> Result<FilePath, ReadFailure> {
    let folder = std::env::current_dir().map_err(|error| failure(&error))?;
    FilePath::new(&folder, None).map_err(|_| ReadFailure::Other)
}

/// What is at `path`, or what the link there leads to. Nothing is opened to read it, because opening
/// a pipe can wait for ever.
pub(crate) fn kind(path: &Path) -> Result<Kind, ReadFailure> {
    // On Windows a path such as `\\.\pipe\name` is a pipe or a device, and asking what it is opens
    // it.
    if let Some(Component::Prefix(prefix)) = path.components().next()
        && matches!(prefix.kind(), Prefix::DeviceNS(_))
    {
        return Err(ReadFailure::WrongKind);
    }
    let metadata = fs::metadata(path).map_err(|error| failure(&error))?;
    if metadata.is_file() {
        Ok(Kind::File)
    } else if metadata.is_dir() {
        Ok(Kind::Folder)
    } else {
        Err(ReadFailure::WrongKind)
    }
}

/// Why [`read`] gives no bytes.
pub(crate) enum NotRead {
    /// The file has more bytes than a `u32` can count.
    TooLarge {
        /// How many it has.
        len: usize,
    },
    /// The file could not be read.
    Failed(ReadFailure),
}

/// The bytes of the file at `path`, or of the file that a link there leads to.
///
/// A file that is too large is refused by its size, before any of it is in memory.
pub(crate) fn read(path: &Path) -> Result<Vec<u8>, NotRead> {
    const MOST: u64 = u32::MAX as u64;

    let failed = |error: io::Error| NotRead::Failed(failure(&error));
    let too_large = |len: u64| NotRead::TooLarge {
        len: usize::try_from(len).unwrap_or(usize::MAX),
    };
    if kind(path).map_err(NotRead::Failed)? != Kind::File {
        return Err(NotRead::Failed(ReadFailure::WrongKind));
    }
    let file = File::open(path).map_err(failed)?;
    let len = file.metadata().map_err(failed)?.len();
    if len > MOST {
        return Err(too_large(len));
    }
    let mut bytes = Vec::new();
    let room = usize::try_from(len).unwrap_or(usize::MAX);
    bytes
        .try_reserve_exact(room)
        .map_err(|_| NotRead::Failed(ReadFailure::Other))?;
    // The file may grow while it is read.
    let read = file
        .take(MOST + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    let read = u64::try_from(read).unwrap_or(u64::MAX);
    if read > MOST {
        return Err(too_large(read));
    }
    Ok(bytes)
}

/// The kind of an error of the system. Its own words are dropped, because they differ by platform and
/// by language.
fn failure(error: &io::Error) -> ReadFailure {
    match error.kind() {
        // Below a file there is nothing.
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => ReadFailure::NotFound,
        io::ErrorKind::PermissionDenied => ReadFailure::PermissionDenied,
        _ if is_in_use(error) => ReadFailure::InUse,
        _ => ReadFailure::Other,
    }
}

/// Whether Windows says that another program holds the file. The standard library has no kind for
/// these, so their numbers in the Windows documentation are used: `ERROR_SHARING_VIOLATION` and
/// `ERROR_LOCK_VIOLATION`.
fn is_in_use(error: &io::Error) -> bool {
    cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33))
}
