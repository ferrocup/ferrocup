//! The words for a path that a person gave and that can't be used.

use std::ffi::OsStr;

use ferrocup_config::ReadFailure;
use ferrocup_diagnostics::Diagnostic;
use ferrocup_workspace::PathError;

use crate::arguments::mistake;

/// The diagnostic for an argument that is no path. `current` says why there is no current folder,
/// when there is none.
pub(crate) fn refused(error: PathError, given: &OsStr, current: Option<ReadFailure>) -> Diagnostic {
    match error {
        PathError::Empty => mistake("the path is empty", "write `.` for the current folder"),
        PathError::DriveWithoutRoot => mistake(
            format!(
                "the path `{}` names a drive and no root",
                given.to_string_lossy()
            ),
            "write the path in full, with a `/` after the drive",
        ),
        PathError::Relative => {
            let why = current.unwrap_or(ReadFailure::Other).words("folder");
            mistake(
                format!("cannot use the current folder: {why}"),
                "write the path in full, or run `ferr` in another folder",
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_that_names_a_drive_and_no_root_is_a_mistake() {
        let diagnostic = refused(PathError::DriveWithoutRoot, "C:src".as_ref(), None);
        assert_eq!(
            diagnostic.message(),
            "the path `C:src` names a drive and no root"
        );
    }
}
