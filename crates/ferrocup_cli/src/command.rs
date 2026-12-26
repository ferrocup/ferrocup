//! The commands of `ferr`.

use std::ffi::OsStr;
use std::io::Read;

use crate::arguments::Arguments;
use crate::{Exit, Failures, Output, config, fmt};

/// A command of `ferr`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Config,
    Fmt,
}

impl Command {
    /// Every command, in the order that the help lists them.
    pub(crate) const ALL: [Self; 2] = [Self::Config, Self::Fmt];

    /// The name that a person types.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Config => "config",
            Self::Fmt => "fmt",
        }
    }

    /// What it does, in one line of the help of `ferr`.
    pub(crate) const fn about(self) -> &'static str {
        match self {
            Self::Config => "Show the settings for a path, and what leaves it out",
            Self::Fmt => "Format Java files",
        }
    }

    /// The command with this name.
    pub(crate) fn named(name: &OsStr) -> Option<Self> {
        Self::ALL.into_iter().find(|command| command.name() == name)
    }

    /// Runs it. `arguments` are placed after its name.
    pub(crate) fn run(
        self,
        arguments: Arguments,
        input: &mut dyn Read,
        output: &mut Output<'_>,
        failures: &Failures,
    ) -> Exit {
        match self {
            Self::Config => config::run(arguments, output, failures),
            Self::Fmt => fmt::run(arguments, input, output, failures),
        }
    }
}
