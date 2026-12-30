//! One form for a path.
//!
//! A path is text here. Nothing asks the file system about it, so a link in a path is never replaced
//! by where it leads, and a path where nothing is has the same form as one where something is.

use std::ffi::OsStr;
use std::path::{Component, MAIN_SEPARATOR_STR, Path, PathBuf, Prefix};

use ferrocup_config::{Kind, TextPath};

/// A path from the top of the file system down, with no `.` and no `..` in it.
///
/// Two of them are equal when their texts are. Both can still lead to one file, through a link or
/// where the file system ignores case.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FilePath(PathBuf);

/// Why a text is no path that Ferrocup takes. It follows from the text alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathError {
    /// The text is empty.
    Empty,
    /// The path names a drive and no root, such as `C:src`, which Windows takes to start from a
    /// folder that it keeps for each drive.
    DriveWithoutRoot,
    /// The path is relative, and there is no current folder to join it to.
    Relative,
}

impl FilePath {
    /// The path that `given` names. A relative one starts from `current`.
    ///
    /// A `..` drops the name before it, also where that is a link. At the top it is dropped alone.
    ///
    /// # Errors
    ///
    /// Each [`PathError`] says when.
    pub fn new(given: &Path, current: Option<&Self>) -> Result<Self, PathError> {
        if given.as_os_str().is_empty() {
            return Err(PathError::Empty);
        }
        if let Some(Component::Prefix(prefix)) = given.components().next()
            && matches!(prefix.kind(), Prefix::Disk(_))
            && !given.has_root()
        {
            return Err(PathError::DriveWithoutRoot);
        }
        if given.is_absolute() {
            return Ok(Self::without_dots(given));
        }
        // On Windows, a path with a root and no drive takes the drive of the current folder.
        let current = current.ok_or(PathError::Relative)?;
        Ok(Self::without_dots(&current.0.join(given)))
    }

    /// A path that is [above](Self::folders) another.
    pub(crate) fn from_ancestor(path: &Path) -> Self {
        Self(path.to_path_buf())
    }

    /// The folders that say something about this path, from the deepest up: the ones above it, and
    /// first the path itself when it is a folder.
    pub(crate) fn folders(&self, kind: Kind) -> impl Iterator<Item = &Path> {
        self.0.ancestors().skip(usize::from(kind == Kind::File))
    }

    /// The path of an entry that was listed in this folder.
    pub(crate) fn entry(&self, name: &OsStr) -> Self {
        let mut path = self.0.clone();
        push_name(&mut path, name);
        Self(path)
    }

    fn without_dots(absolute: &Path) -> Self {
        let mut path = PathBuf::new();
        for component in absolute.components() {
            match component {
                Component::CurDir => {}
                Component::ParentDir => {
                    if matches!(path.components().next_back(), Some(Component::Normal(_))) {
                        path.pop();
                    }
                }
                Component::Prefix(prefix) => match prefix.kind() {
                    Prefix::Disk(letter) => path.push(drive("", letter)),
                    Prefix::VerbatimDisk(letter) => path.push(drive(r"\\?\", letter)),
                    _ => path.push(component),
                },
                Component::RootDir => path.push(component),
                Component::Normal(name) => push_name(&mut path, name),
            }
        }
        Self(path)
    }

    /// The path as the standard library takes it.
    pub fn as_path(&self) -> &Path {
        &self.0
    }

    /// The path as it is shown to a person: below `current` it starts from there, and otherwise it is
    /// shown in full. `current` itself is `.`. The names have a `/` between them on every platform.
    ///
    /// On Windows, one that starts from `current` with a name such as `D:x` has a `./` before it, because
    /// it would name a drive without.
    pub fn shown(&self, current: Option<&Self>) -> String {
        let below = current.and_then(|current| self.0.strip_prefix(&current.0).ok());
        let mut shown = String::new();
        let mut follows_name = false;
        for component in below.unwrap_or(&self.0).components() {
            let text = component.as_os_str().to_string_lossy();
            match component {
                Component::RootDir => shown.push('/'),
                Component::Prefix(_) => shown.push_str(&text.replace('\\', "/")),
                Component::Normal(_) | Component::CurDir | Component::ParentDir => {
                    if follows_name {
                        shown.push('/');
                    }
                    shown.push_str(&text);
                    follows_name = true;
                }
            }
        }
        if shown.is_empty() {
            shown.push('.');
        }
        let first = Path::new(&shown).components().next();
        if below.is_some() && matches!(first, Some(Component::Prefix(_))) {
            shown.insert_str(0, "./");
        }
        shown
    }

    /// The path as patterns are matched against it: its names from the top of the file system down.
    /// On Windows that is the top of its drive.
    ///
    /// Each part of a name that is not Unicode is U+FFFD in it.
    pub fn matched(&self) -> TextPath {
        let names: Vec<String> = self
            .0
            .components()
            .filter(|component| matches!(component, Component::Normal(_)))
            // Some forms of a Windows path take a `/` as a character of a name. No file has one.
            .map(|name| name.as_os_str().to_string_lossy().replace('/', "\u{FFFD}"))
            .collect();
        // No name is empty, `.` or `..`, so this is always a path.
        TextPath::new(names.join("/")).unwrap_or(TextPath::TOP)
    }

    /// The folder at or above this path whose [matched](Self::matched) form is `folder`, or `None`
    /// when there is none.
    ///
    /// The facts of a path name folders in that form. This gives one back in the form that can be
    /// shown.
    pub fn at_or_above(&self, folder: &TextPath) -> Option<Self> {
        self.0
            .ancestors()
            .map(|above| Self(above.to_path_buf()))
            .find(|above| above.matched() == *folder)
    }

    /// The path of `name` in this folder.
    #[must_use]
    pub fn join(&self, name: &str) -> Self {
        Self::without_dots(&self.0.join(name))
    }
}

/// Adds one name to the end of `path`.
///
/// [`PathBuf::push`] reads what it is given as a path of its own. On Windows a name such as `D:x`
/// is then a drive and a folder on it, and takes the place of everything before it. Here it stays a
/// name, and the system says what it makes of it.
fn push_name(path: &mut PathBuf, name: &OsStr) {
    // A path that ends with a root has its separator. Any other gets one: a name, and on Windows
    // the start of a path in the form that begins `\\?\`, which can have no root after it.
    let separator = MAIN_SEPARATOR_STR.as_bytes();
    let has_separator = path.as_os_str().as_encoded_bytes().ends_with(separator);
    let text = path.as_mut_os_string();
    if !has_separator && !text.is_empty() {
        text.push(MAIN_SEPARATOR_STR);
    }
    text.push(name);
}

/// The start of a path on a drive, with its letter in upper case, so that a drive has one spelling.
fn drive(before: &str, letter: u8) -> String {
    format!("{before}{}:", char::from(letter.to_ascii_uppercase()))
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn an_entry_follows_a_separator_whatever_the_folder_ends_with() {
        for (folder, expected) in [
            (r"C:\", r"C:\A.java"),
            (r"C:\a", r"C:\a\A.java"),
            (r"\\server\share", r"\\server\share\A.java"),
            (r"\\?\C:\", r"\\?\C:\A.java"),
            // The start of such a path can be all of it, with no root.
            (r"\\?\C:", r"\\?\C:\A.java"),
            (r"\\?\UNC\server\share", r"\\?\UNC\server\share\A.java"),
        ] {
            let entry = FilePath::new(Path::new(folder), None)
                .unwrap()
                .entry(OsStr::new("A.java"));
            assert_eq!(entry.as_path().as_os_str(), expected, "{folder}");
        }
    }
}
