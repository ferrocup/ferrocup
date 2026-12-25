//! Every call that touches the file system.
#![expect(
    clippy::disallowed_methods,
    reason = "this module alone, of all the code that ships, touches the file system"
)]

use std::io;

use ferrocup_config::ReadFailure;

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

/// The kind of an error of the system. Its own words are dropped, because they differ by platform and
/// by language.
fn failure(error: &io::Error) -> ReadFailure {
    match error.kind() {
        io::ErrorKind::NotFound => ReadFailure::NotFound,
        io::ErrorKind::PermissionDenied => ReadFailure::PermissionDenied,
        _ => ReadFailure::Other,
    }
}
