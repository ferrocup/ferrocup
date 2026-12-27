//! How a run ends: the exit codes.

use std::process::ExitCode;

/// How a run of `ferr` ended, which `main` returns as the exit code of the process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exit(u8);

impl Exit {
    /// The run did what it was asked.
    pub const SUCCESS: Self = Self(0);

    /// Ferrocup itself failed. Only the frame can make this one.
    pub(crate) const FAILED: Self = Self(101);

    /// The number of the exit code.
    pub const fn number(self) -> u8 {
        self.0
    }
}

impl From<Exit> for ExitCode {
    fn from(exit: Exit) -> Self {
        Self::from(exit.0)
    }
}

/// Declares the exit codes of a command, or of the frame, as one enum with the number of each. Every
/// such enum is made here, so that none can leave a code out of its test.
macro_rules! exit_codes {
    (
        $(#[$about_enum:meta])*
        $name:ident, tested by $test:ident {
            $($(#[$about_code:meta])* $code:ident = $number:literal,)+
        }
    ) => {
        $(#[$about_enum])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub(crate) enum $name {
            $($(#[$about_code])* $code = $number,)+
        }

        #[cfg(test)]
        impl $name {
            const NUMBERS: &[u8] = &[$($number),+];
        }

        impl From<$name> for Exit {
            fn from(exit: $name) -> Self {
                Self(exit as u8)
            }
        }

        #[cfg(test)]
        #[test]
        fn $test() {
            tests::check_numbers($name::NUMBERS);
        }
    };
}

exit_codes! {
    /// The exit codes of a run that names no command, besides success. The table in
    /// `docs/product.md`, "Exit codes", gives the number of each.
    FrameExit, tested by the_exit_codes_of_the_frame_are_numbered_from_1 {
        /// The arguments can't be used.
        ArgumentsRefused = 1,
        /// The help or the version could not be written.
        OutputNotWritten = 2,
    }
}

exit_codes! {
    /// The exit codes of `ferr config`, besides success. The same table gives the number of each, and
    /// `docs/design/ferr-config.md` says what each covers.
    ConfigExit, tested by the_exit_codes_of_config_are_numbered_from_1 {
        /// The arguments can't be used.
        ArgumentsRefused = 1,
        /// No settings apply to the path, the path can't be used, or a file or a folder that the answer
        /// needs could not be read.
        NoAnswer = 2,
        /// The answer or the help could not be written.
        OutputNotWritten = 3,
    }
}

exit_codes! {
    /// The exit codes of `ferr fmt`, besides success. The same table gives the number of each, and
    /// `docs/design/engine.md` says what each covers. The highest that applies to a run is given.
    FmtExit, tested by the_exit_codes_of_fmt_are_in_order {
        /// The arguments can't be used, so nothing was read.
        ArgumentsRefused = 1,
        /// A check found a file that would change.
        WouldChange = 2,
        /// A file or a folder was reported, standard input could not be read, or the run could not
        /// start.
        Reported = 3,
        /// The help, the list of a check or the text of standard input could not be written.
        OutputNotWritten = 4,
        /// A run that writes files was interrupted.
        Interrupted = 5,
    }
}

exit_codes! {
    /// The exit codes of `ferr licenses`, besides success. The same table gives the number of each.
    LicensesExit, tested by the_exit_codes_of_licenses_are_numbered_from_1 {
        /// The arguments can't be used.
        ArgumentsRefused = 1,
        /// The notices or the help could not be written.
        OutputNotWritten = 2,
    }
}

exit_codes! {
    /// The exit codes of `ferr lsp`, besides success, which is a server that was stopped after a
    /// `shutdown`. The same table gives the number of each, and `docs/design/language-server.md` says
    /// what each covers.
    LspExit, tested by the_exit_codes_of_lsp_are_numbered_from_1 {
        /// The server was stopped without a `shutdown`. The protocol gives this number.
        WithoutShutdown = 1,
        /// The arguments can't be used.
        ArgumentsRefused = 2,
        /// A message could not be read or written, or the help could not be written.
        StreamBroken = 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers go up from 1 or more, so none is 0, which means success, and none is used twice.
    /// None is 101 or more: 101 means that Ferrocup itself failed, from every command.
    pub(super) fn check_numbers(numbers: &[u8]) {
        assert!(numbers.is_sorted_by(|before, after| before < after));
        assert!(numbers.iter().all(|number| (1..101).contains(number)));
    }

    /// The user guide has a table for each command, with success, the command's own codes and 101.
    #[test]
    fn the_guide_has_every_exit_code() {
        let page = include_str!("../../../docs/guide/command-line.md");
        let commands = [
            ("ferr", FrameExit::NUMBERS),
            ("ferr fmt", FmtExit::NUMBERS),
            ("ferr config", ConfigExit::NUMBERS),
            ("ferr lsp", LspExit::NUMBERS),
            ("ferr licenses", LicensesExit::NUMBERS),
        ];
        let sections: Vec<(&str, Vec<u8>)> = page
            .split("\n### Exit codes of ")
            .skip(1)
            .map(|section| {
                let (command, rest) = section.split_once('\n').unwrap();
                let rows = rest
                    .lines()
                    .take_while(|line| !line.starts_with('#'))
                    .filter_map(|line| {
                        line.strip_prefix('|')?
                            .split('|')
                            .next()?
                            .trim()
                            .parse()
                            .ok()
                    });
                (command, rows.collect())
            })
            .collect();
        let expected = commands.map(|(command, numbers)| {
            let numbers = [&[Exit::SUCCESS.number()], numbers, &[Exit::FAILED.number()]];
            (command, numbers.concat())
        });
        assert_eq!(sections, expected);
    }

    #[test]
    fn success_is_0() {
        assert_eq!(Exit::SUCCESS.number(), 0);
    }
}
