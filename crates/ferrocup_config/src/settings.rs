//! What a `ferrocup.toml` sets.

use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

/// Where the value of a setting comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    /// The file does not set it, so it is the default.
    Default,
    /// The file sets it.
    File {
        /// Where the key is.
        key: TextRange,
        /// Where the value is.
        value: TextRange,
    },
}

/// The value of one setting, and where it comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setting<T> {
    pub(crate) value: T,
    pub(crate) origin: Origin,
}

impl<T> Setting<T> {
    /// The value.
    pub fn value(&self) -> &T {
        &self.value
    }

    /// Where the value comes from.
    pub fn origin(&self) -> Origin {
        self.origin
    }
}

/// One entry of a list of patterns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub(crate) text: String,
    pub(crate) range: Option<TextRange>,
}

impl Entry {
    /// The pattern, in the syntax of a line of a `.gitignore` file.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Where the entry is written, or `None` for an entry of a default.
    pub fn range(&self) -> Option<TextRange> {
        self.range
    }
}

/// What a `ferrocup.toml` sets, with the default of each key that it does not set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub(crate) java_version: Setting<JavaVersion>,
    pub(crate) include: Setting<Vec<Entry>>,
    pub(crate) exclude: Setting<Vec<Entry>>,
    pub(crate) ferrocup_version: Setting<String>,
}

impl Settings {
    /// `java-version`: the Java version that the code is written for.
    pub fn java_version(&self) -> &Setting<JavaVersion> {
        &self.java_version
    }

    /// `include`: which files are Java files.
    pub fn include(&self) -> &Setting<Vec<Entry>> {
        &self.include
    }

    /// `exclude`: which of those files are left out.
    pub fn exclude(&self) -> &Setting<Vec<Entry>> {
        &self.exclude
    }

    /// `ferrocup-version`: the version of Ferrocup that the project uses, which is always the
    /// running one.
    pub fn ferrocup_version(&self) -> &Setting<String> {
        &self.ferrocup_version
    }
}
