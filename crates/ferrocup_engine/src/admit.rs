//! Whether a path is read.

use ferrocup_config::{ConfigurationHit, PathFacts, Settings};

use crate::reported::Reported;

/// What is done with a path, before its text is looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Admission<'a> {
    /// The path is left out. Its text is not read, and nothing is said about it.
    Skip(Skipped),
    /// The path has no settings. Its text is not read, and it is reported.
    Report(Reported),
    /// The text is read, and is formatted with these settings.
    Read(&'a Settings),
}

/// What leaves a path out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skipped {
    /// A `.gitignore` file ignores it.
    Ignored,
    /// `include` does not take it, so it is not a Java file.
    NotIncluded,
    /// `exclude` matches it. `include` may not take it either.
    Excluded,
}

/// Decides what is done with the path that `facts` are about.
///
/// The order of the questions decides what a person is told. A path that is ignored, or that is no
/// Java file, is left out before its settings are asked for, so nothing is said of it when its
/// `ferrocup.toml` is missing or broken.
pub fn admit<'a>(facts: &PathFacts<'a>) -> Admission<'a> {
    let by_configuration = facts.left_out.by_configuration.as_ref();
    if facts.left_out.by_gitignore.is_some() {
        return Admission::Skip(Skipped::Ignored);
    }
    if let Some(ConfigurationHit::Include) = by_configuration {
        return Admission::Skip(Skipped::NotIncluded);
    }
    match facts.settings {
        Err(reason) => Admission::Report(Reported::no_settings(reason)),
        Ok(_) if by_configuration.is_some() => Admission::Skip(Skipped::Excluded),
        Ok(settings) => Admission::Read(settings),
    }
}
