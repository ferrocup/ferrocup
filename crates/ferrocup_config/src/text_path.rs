//! A path as text.

use std::fmt;

/// A path as the matching sees it: names with a `/` between them, on every platform.
///
/// No name is empty, `.` or `..`. The path of the folder that every other path is relative to has no
/// names.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextPath(String);

impl TextPath {
    /// The path with no names: the folder that every other path is relative to.
    pub const TOP: Self = Self(String::new());

    /// The path with this text, or `None` when a name in it is empty, `.` or `..`.
    pub fn new(text: impl Into<String>) -> Option<Self> {
        let text = text.into();
        let is_path =
            text.is_empty() || text.split('/').all(|name| !matches!(name, "" | "." | ".."));
        is_path.then_some(Self(text))
    }

    /// The text of the path. It is empty for a path with no names.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// What is left of this path below `folder`, or `None` when it is not below it. A path is not
    /// below itself.
    pub(crate) fn below(&self, folder: &Self) -> Option<&str> {
        let rest = self.0.strip_prefix(folder.0.as_str())?;
        let rest = if folder.0.is_empty() {
            rest
        } else {
            rest.strip_prefix('/')?
        };
        (!rest.is_empty()).then_some(rest)
    }
}

impl fmt::Display for TextPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a path is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Anything that is not a folder.
    File,
    /// A folder.
    Folder,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(text: &str) -> TextPath {
        TextPath::new(text).unwrap()
    }

    #[test]
    fn a_path_is_names_with_a_slash_between_them() {
        for text in ["", "a", "a/b c/.d", "a\\b", "...", "\n"] {
            assert_eq!(TextPath::new(text).unwrap().as_str(), text);
        }
        for text in ["/", "/a", "a/", "a//b", ".", "a/./b", "..", "a/.."] {
            assert_eq!(TextPath::new(text), None, "{text:?}");
        }
    }

    #[test]
    fn a_path_is_below_each_folder_above_it() {
        assert_eq!(path("a/b/c").below(&path("a")), Some("b/c"));
        assert_eq!(path("a/b/c").below(&path("")), Some("a/b/c"));
        assert_eq!(path("a").below(&path("a")), None);
        assert_eq!(path("").below(&path("")), None);
        assert_eq!(path("ab/c").below(&path("a")), None);
        assert_eq!(path("a").below(&path("a/b")), None);
    }
}
