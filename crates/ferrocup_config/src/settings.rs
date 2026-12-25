//! What a `ferrocup.toml` sets.

use ferrocup_java_version::JavaVersion;
use ferrocup_text::TextRange;

use crate::patterns::PatternList;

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

/// What a `ferrocup.toml` sets, with the default of each key that it does not set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub(crate) java_version: Setting<JavaVersion>,
    pub(crate) include: Setting<PatternList>,
    pub(crate) exclude: Setting<PatternList>,
    pub(crate) ferrocup_version: Setting<String>,
}

impl Settings {
    /// `java-version`: the Java version that the code is written for.
    pub fn java_version(&self) -> &Setting<JavaVersion> {
        &self.java_version
    }

    /// `include`: which files are Java files.
    pub fn include(&self) -> &Setting<PatternList> {
        &self.include
    }

    /// `exclude`: which of those files are left out.
    pub fn exclude(&self) -> &Setting<PatternList> {
        &self.exclude
    }

    /// `ferrocup-version`: the version of Ferrocup that the project uses, which is always the
    /// running one.
    pub fn ferrocup_version(&self) -> &Setting<String> {
        &self.ferrocup_version
    }
}
