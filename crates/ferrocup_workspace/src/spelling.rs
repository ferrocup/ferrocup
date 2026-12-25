//! Whether a path is spelled as the disk spells it.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::path::Path;

use ferrocup_config::{FactsError, FactsErrorKind, Kind, ReadFailure};

use crate::disk;
use crate::path::FilePath;
use crate::workspace::Workspace;

impl Workspace {
    /// Checks each name of `path` below the folder `base` against the listing of its folder. Without
    /// `base`, only the last name is checked.
    ///
    /// Where the file system ignores case, the system opens `src` for `SRC`, and a pattern does not
    /// match it. A name that does not exist is taken as it is, and so is one in a folder that can't be
    /// listed.
    pub(crate) fn check_spelling(
        &self,
        path: &FilePath,
        base: Option<&Path>,
    ) -> Result<(), FactsError> {
        let Some(base) = base.or(path.as_path().parent()) else {
            return Ok(());
        };
        let mut below: Vec<&Path> = path
            .folders(Kind::Folder)
            .take_while(|above| *above != base)
            .collect();
        below.reverse();
        for path in below {
            let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
                continue;
            };
            let folder = self.folders.get(folder);
            let failed = |failure| self.error(&folder.path, FactsErrorKind::Folder(failure));
            let listed = folder
                .entries
                .get_or_init(|| disk::names(folder.path.as_path()));
            match listed {
                Ok(Some(names)) if names.contains(name) => continue,
                // The name, or the folder, may have been made since.
                Ok(Some(_)) | Err(ReadFailure::NotFound) => {}
                Ok(None) => continue,
                Err(failure) => return Err(failed(*failure)),
            }
            if !disk::is_there(path).map_err(failed)? {
                // Below here nothing exists.
                return Ok(());
            }
            let Some(names) = disk::names(folder.path.as_path()).map_err(failed)? else {
                continue;
            };
            if !names.contains(name) {
                let on_disk = on_disk(name, &names);
                let path = FilePath::from_ancestor(path);
                return Err(self.error(&path, FactsErrorKind::Spelling { on_disk }));
            }
        }
        Ok(())
    }
}

/// The one of `names` that differs from `name` only in case, or `None` when there is none or more
/// than one.
fn on_disk(name: &OsStr, names: &HashSet<OsString>) -> Option<String> {
    let lower = |name: &OsStr| name.to_string_lossy().to_lowercase();
    let wanted = lower(name);
    let mut same = names.iter().filter(|name| lower(name) == wanted);
    let only = same.next()?;
    same.next()
        .is_none()
        .then(|| only.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_on_the_disk_is_given_when_only_one_can_be_meant() {
        let names = ["src", "Src", "gen", "É", "generated"]
            .map(OsString::from)
            .into();
        let find = |name: &str| on_disk(OsStr::new(name), &names);
        assert_eq!(find("GEN").as_deref(), Some("gen"));
        assert_eq!(find("é").as_deref(), Some("É"));
        assert_eq!(find("SRC"), None);
        assert_eq!(find("other"), None);
    }
}
