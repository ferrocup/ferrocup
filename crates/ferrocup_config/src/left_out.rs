//! What leaves a path out.

use std::sync::LazyLock;

use crate::keys::Key;
use crate::patterns::{Entry, PatternList, find_match};
use crate::read::default_list;
use crate::settings::Settings;
use crate::text_path::{Kind, TextPath};

/// What leaves a path out. When neither field is set, nothing does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LeftOut {
    /// The `.gitignore` file and the line that ignore the path.
    pub by_gitignore: Option<GitignoreHit>,
    /// What in the configuration leaves the path out.
    pub by_configuration: Option<ConfigurationHit>,
}

/// The line of a `.gitignore` file that ignores a path, or a folder above it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitignoreHit {
    /// The folder that holds the file.
    pub folder: TextPath,
    /// The number of the line, from 1.
    pub line: usize,
    /// The line as [`Entry::text`] gives it.
    pub pattern: String,
}

/// What in the configuration leaves a path out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigurationHit {
    /// This entry of `exclude` matches the path, or a folder above it.
    Exclude(Entry),
    /// No entry of `include` matches the path, so it is not a Java file.
    Include,
}

/// Says what leaves `path` out.
///
/// `settings` is the folder of the `ferrocup.toml` that applies to the path and what that file sets.
/// It is `None` when the path has no settings. The default of `include` is then asked in place of the
/// file's own, of the last name of the path alone, and nothing is excluded.
///
/// `gitignores` is each `.gitignore` file that applies with the folder it is in, from the highest
/// folder down. Which ones apply is for the caller to say: one that is above the root of the path does
/// not, and would be matched all the same.
///
/// `include` is asked only about a file. A folder that it does not match may hold files that it does.
pub fn left_out(
    settings: Option<(&TextPath, &Settings)>,
    path: &TextPath,
    kind: Kind,
    gitignores: &[(&TextPath, &PatternList)],
) -> LeftOut {
    LeftOut {
        by_gitignore: by_gitignore(path, kind, gitignores),
        by_configuration: by_configuration(settings, path, kind),
    }
}

fn by_gitignore(
    path: &TextPath,
    kind: Kind,
    gitignores: &[(&TextPath, &PatternList)],
) -> Option<GitignoreHit> {
    let found = find_match(gitignores, path, kind)?;
    let (folder, list) = gitignores.get(found.list)?;
    Some(GitignoreHit {
        folder: (*folder).clone(),
        line: found.entry + 1,
        pattern: list.entries().get(found.entry)?.text().to_owned(),
    })
}

fn by_configuration(
    settings: Option<(&TextPath, &Settings)>,
    path: &TextPath,
    kind: Kind,
) -> Option<ConfigurationHit> {
    // A person wrote the entry of `exclude` for this path, so it is named before `include`.
    if let Some((folder, settings)) = settings {
        let exclude = settings.exclude().value();
        if let Some(found) = find_match(&[(folder, exclude)], path, kind) {
            let entry = exclude.entries().get(found.entry)?;
            return Some(ConfigurationHit::Exclude(entry.clone()));
        }
    }
    if kind == Kind::Folder {
        return None;
    }
    let is_included = if let Some((folder, settings)) = settings {
        find_match(&[(folder, settings.include().value())], path, kind).is_some()
    } else {
        // With no folder to start from, a folder above the path named `x.java` has no say. The answer
        // would otherwise depend on the folder that the caller's paths are relative to.
        let name = TextPath::new(path.as_str().rsplit('/').next()?)?;
        find_match(&[(&TextPath::TOP, &DEFAULT_INCLUDE)], &name, kind).is_some()
    };
    (!is_included).then_some(ConfigurationHit::Include)
}

/// The default of `include`.
static DEFAULT_INCLUDE: LazyLock<PatternList> =
    LazyLock::new(|| default_list(Key::Include).value().clone());
