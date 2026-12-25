//! Every call that touches the file system.
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "this module alone, of all the code that ships, touches the file system"
)]

use std::collections::HashSet;
use std::ffi::OsString;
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

/// An entry of a folder that was looked for by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    /// A symbolic link, or on Windows a junction.
    Link,
    /// A file, a folder or anything else.
    Other,
}

/// Says for each of `names` whether `folder` holds an entry with exactly that name.
///
/// A folder that is not there holds nothing.
pub(crate) fn find<const N: usize>(
    folder: &Path,
    names: [&str; N],
) -> Result<[Option<Entry>; N], ReadFailure> {
    let mut found = [None; N];
    for (found, name) in found.iter_mut().zip(names) {
        *found = match fs::symlink_metadata(folder.join(name)) {
            Ok(metadata) if metadata.is_symlink() => Some(Entry::Link),
            Ok(_) => Some(Entry::Other),
            Err(error) => match failure(&error) {
                ReadFailure::NotFound => None,
                failure => return Err(failure),
            },
        };
    }
    if found.iter().all(Option::is_none) {
        return Ok(found);
    }
    // Where the file system ignores case, another name may have answered.
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        // A folder may let a person enter it and not list it. The names are then taken as they are.
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => return Ok(found),
        Err(error) => return Err(failure(&error)),
    };
    let mut confirmed = [None; N];
    for entry in entries {
        let on_disk = entry.map_err(|error| failure(&error))?.file_name();
        for ((confirmed, found), name) in confirmed.iter_mut().zip(found).zip(names) {
            if on_disk == name {
                *confirmed = found;
            }
        }
        if confirmed == found {
            break;
        }
    }
    Ok(confirmed)
}

/// An entry that [`list`] found, and what it is itself: a link is not followed.
pub(crate) struct Listed {
    pub(crate) name: OsString,
    pub(crate) kind: ListedKind,
}

/// What an entry is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListedKind {
    File,
    Folder,
    /// A symbolic link, or on Windows a junction.
    Link,
    /// A pipe, a device or anything else.
    Other,
}

/// Every entry of `folder`. When one of them can't be given, none is, because it could be a
/// `.gitignore` file.
pub(crate) fn list(folder: &Path) -> Result<Vec<Listed>, ReadFailure> {
    let mut listed = Vec::new();
    for entry in fs::read_dir(folder).map_err(|error| failure(&error))? {
        let entry = entry.map_err(|error| failure(&error))?;
        let kind = match entry.file_type() {
            Ok(kind) if kind.is_symlink() => ListedKind::Link,
            Ok(kind) if kind.is_dir() => ListedKind::Folder,
            Ok(kind) if kind.is_file() => ListedKind::File,
            Ok(_) => ListedKind::Other,
            // It was removed since.
            Err(error) if is_absent(&error) => continue,
            Err(error) => return Err(failure(&error)),
        };
        listed.push(Listed {
            name: entry.file_name(),
            kind,
        });
    }
    Ok(listed)
}

/// The names of the entries of `folder`, or `None` when the system lets no one list it who may still
/// enter it.
pub(crate) fn names(folder: &Path) -> Result<Option<HashSet<OsString>>, ReadFailure> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::PermissionDenied => return Ok(None),
        Err(error) => return Err(failure(&error)),
    };
    let names: io::Result<_> = entries.map(|entry| Ok(entry?.file_name())).collect();
    names.map(Some).map_err(|error| failure(&error))
}

/// Whether the system answers to `path`, which may be spelled in another way than on the disk. A link
/// is there whether or not it leads to something.
pub(crate) fn is_there(path: &Path) -> Result<bool, ReadFailure> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        // Nothing has a name that the system does not allow, such as one that is too long.
        Err(error) if is_absent(&error) || error.kind() == io::ErrorKind::InvalidFilename => {
            Ok(false)
        }
        Err(error) => Err(failure(&error)),
    }
}

/// Whether the entries of `folder` can be asked about.
pub(crate) fn can_be_entered(folder: &Path) -> bool {
    fs::symlink_metadata(folder.join(".")).is_ok()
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
    if is_absent(error) {
        return ReadFailure::NotFound;
    }
    match error.kind() {
        io::ErrorKind::PermissionDenied => ReadFailure::PermissionDenied,
        _ if is_in_use(error) => ReadFailure::InUse,
        _ => ReadFailure::Other,
    }
}

/// Whether the system says that nothing is there. Below a file there is nothing either.
fn is_absent(error: &io::Error) -> bool {
    if cfg!(windows) {
        // The standard library may also give the kind "not found" when a network share can't be
        // reached. So the numbers in the Windows documentation are used: `ERROR_FILE_NOT_FOUND`,
        // `ERROR_PATH_NOT_FOUND` and `ERROR_DIRECTORY`.
        return matches!(error.raw_os_error(), Some(2 | 3 | 267));
    }
    matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

/// Whether Windows says that another program holds the file. The standard library has no kind for
/// these, so their numbers in the Windows documentation are used: `ERROR_SHARING_VIOLATION` and
/// `ERROR_LOCK_VIOLATION`.
fn is_in_use(error: &io::Error) -> bool {
    cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33))
}
