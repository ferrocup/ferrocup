//! What was learned of each folder.

use std::collections::HashSet;
use std::ffi::OsString;
use std::hash::{BuildHasher, RandomState};
use std::path::Path;
use std::sync::OnceLock;

use ferrocup_config::{FactsError, NoSettings, PatternList, ReadFailure, Settings, TextPath};

use crate::disk::Entry;
use crate::path::FilePath;

/// What was learned of one folder. Each part is worked out once, when it is first asked for.
#[derive(Debug)]
pub(crate) struct Folder {
    pub(crate) path: FilePath,
    /// The path as patterns are matched against it.
    pub(crate) matched: TextPath,
    pub(crate) names: OnceLock<Result<Names, FactsError>>,
    /// What its `ferrocup.toml` sets, or why it sets nothing. It is asked for only when the folder
    /// holds one.
    pub(crate) settings: OnceLock<Result<Result<Settings, NoSettings>, FactsError>>,
    /// The lines of its `.gitignore` file, or `None` when that is a link. It is asked for only when
    /// the folder holds one.
    pub(crate) gitignore: OnceLock<Result<Option<PatternList>, FactsError>>,
    /// The names of all its entries, or `None` when it can't be listed. It is asked for only when a
    /// person names a path in the folder.
    pub(crate) entries: OnceLock<Result<Option<HashSet<OsString>>, ReadFailure>>,
}

/// Which of the names that Ferrocup looks for a folder holds.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Names {
    pub(crate) ferrocup_toml: Option<Entry>,
    /// Whether an entry is named `.git`. It is false when nobody asked.
    pub(crate) has_git: bool,
    /// The `.gitignore`. It is `None` when nobody asked.
    pub(crate) gitignore: Option<Entry>,
}

impl Folder {
    fn new(path: &Path) -> Self {
        let path = FilePath::from_ancestor(path);
        Self {
            matched: path.matched(),
            path,
            names: OnceLock::new(),
            settings: OnceLock::new(),
            gitignore: OnceLock::new(),
            entries: OnceLock::new(),
        }
    }
}

/// Every folder that was asked about.
///
/// It only grows, so a folder can be borrowed for as long as this lives while threads add others.
/// It is a tree: at each step down, the next bit of a path's hash says which way to go.
#[derive(Debug, Default)]
pub(crate) struct Folders {
    hasher: RandomState,
    top: OnceLock<Box<Node>>,
}

#[derive(Debug)]
struct Node {
    folder: Folder,
    zero: OnceLock<Box<Node>>,
    one: OnceLock<Box<Node>>,
}

impl Folders {
    /// The folder at `path`, which is a [`FilePath`] or a path above one.
    pub(crate) fn get(&self, path: &Path) -> &Folder {
        // The text is compared, and not the names in it one by one, which is slower. One path has
        // one text.
        let text = path.as_os_str();
        let mut bits = self.hasher.hash_one(text);
        let mut place = &self.top;
        loop {
            let node = place.get_or_init(|| {
                Box::new(Node {
                    folder: Folder::new(path),
                    zero: OnceLock::new(),
                    one: OnceLock::new(),
                })
            });
            if node.folder.path.as_path().as_os_str() == text {
                return &node.folder;
            }
            place = if bits & 1 == 0 { &node.zero } else { &node.one };
            bits >>= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn a_path_is_always_the_same_folder() {
        let folders = Folders::default();
        let paths: Vec<PathBuf> = (0..500).map(|n| PathBuf::from(format!("/a/{n}"))).collect();
        let found: Vec<&Folder> = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..4)
                .map(|_| {
                    scope.spawn(|| {
                        paths
                            .iter()
                            .map(|path| folders.get(path))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            threads
                .into_iter()
                .flat_map(|thread| thread.join().unwrap())
                .collect()
        });
        for (index, folder) in found.iter().enumerate() {
            let path = &paths[index % paths.len()];
            assert_eq!(folder.path.as_path(), path);
            assert!(std::ptr::eq(*folder, folders.get(path)));
        }
    }
}
