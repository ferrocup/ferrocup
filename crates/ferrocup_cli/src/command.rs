//! The commands of `ferr`.

use std::ffi::OsStr;
use std::io::Read;

use crate::arguments::Arguments;
use crate::{Exit, Failures, Output, config, fmt, licenses, lsp};

/// A command of `ferr`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Config,
    Fmt,
    Licenses,
    Lsp,
}

impl Command {
    /// Every command, in the order that the help lists them.
    pub(crate) const ALL: [Self; 4] = [Self::Config, Self::Fmt, Self::Licenses, Self::Lsp];

    /// The name that a person types.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Config => "config",
            Self::Fmt => "fmt",
            Self::Licenses => "licenses",
            Self::Lsp => "lsp",
        }
    }

    /// What it does, in one line of the help of `ferr`.
    pub(crate) const fn about(self) -> &'static str {
        match self {
            Self::Config => "Show the settings for a path, and what leaves it out",
            Self::Fmt => "Format Java files",
            Self::Licenses => "Print the licenses of Ferrocup and of what it is built from",
            Self::Lsp => "Run the language server, which an editor starts",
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
        mut input: impl Read + Send + 'static,
        output: &mut Output<'_>,
        failures: &Failures,
    ) -> Exit {
        match self {
            Self::Config => config::run(arguments, output, failures),
            Self::Fmt => fmt::run(arguments, &mut input, output, failures),
            Self::Licenses => licenses::run(arguments, output, failures),
            Self::Lsp => lsp::run(arguments, input, output, failures),
        }
    }
}
