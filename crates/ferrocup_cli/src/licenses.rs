//! `ferr licenses`: the licenses of Ferrocup, and the notices of what this build is built from.
//!
//! The design document is `docs/design/license-notices.md`. Everything that is printed is in the
//! binary, because a copy of `ferr` often travels alone.

use ferrocup_diagnostics::{Diagnostic, Subject};

use crate::arguments::{Argument, Arguments};
use crate::exit::LicensesExit;
use crate::{Exit, Failures, Output, help, print, report};

/// Ferrocup's own part, which comes first.
const FERROCUP: &str = concat!(
    "Ferrocup\n",
    "license: MIT OR Apache-2.0, at your choice\n",
    "\n\n--- LICENSE-MIT\n",
    include_str!("../../../LICENSE-MIT"),
    "\n--- LICENSE-APACHE\n",
    include_str!("../../../LICENSE-APACHE"),
    "\n\n",
);

/// Declares `NOTICES`, the list for the target that `ferr` is compiled for. There is one for each
/// target of a release, and any other does not compile: no `ferr` may hold another project's code
/// without its notice.
macro_rules! lists {
    ($($target:literal: $cpu:literal $vendor:literal $system:literal $library:literal,)+) => {
        $(
            #[cfg(all(
                target_arch = $cpu,
                target_vendor = $vendor,
                target_os = $system,
                target_env = $library,
                target_abi = "",
                target_endian = "little",
                target_pointer_width = "64",
            ))]
            const NOTICES: &str = include_str!(concat!("../notices/", $target, ".txt"));
        )+

        #[cfg(not(any($(all(
            target_arch = $cpu,
            target_vendor = $vendor,
            target_os = $system,
            target_env = $library,
            target_abi = "",
            target_endian = "little",
            target_pointer_width = "64",
        )),+)))]
        const NOTICES: &str = {
            // The compiler gives code the parts of the target's name, and not the name.
            const PARTS: [&str; 15] = [
                "`ferr` can't be built for this target, because there is no list of license notices for it.\nThe target: CPU ",
                std::env::consts::ARCH,
                if cfg!(target_pointer_width = "64") { ", 64 bits" } else { ", not 64 bits" },
                if cfg!(target_endian = "little") { "" } else { ", big-endian" },
                ", vendor ",
                if cfg!(target_vendor = "unknown") { "unknown" } else { "" },
                if cfg!(target_vendor = "pc") { "pc" } else { "" },
                if cfg!(target_vendor = "apple") { "apple" } else { "" },
                if cfg!(any(target_vendor = "unknown", target_vendor = "pc", target_vendor = "apple")) {
                    ", system "
                } else {
                    "other than unknown, pc and apple, system "
                },
                std::env::consts::OS,
                if cfg!(target_env = "gnu") { ", library gnu" } else { "" },
                if cfg!(target_env = "musl") { ", library musl" } else { "" },
                if cfg!(target_env = "msvc") { ", library msvc" } else { "" },
                if cfg!(target_abi = "") { "" } else { ", a variant of its own" },
                concat!("\nThe targets with a list:", $("\n  ", $target),+),
            ];
            const JOINED: ([u8; 1024], usize) = {
                let mut joined = [0; 1024];
                let mut end = 0;
                let mut part = 0;
                while part < PARTS.len() {
                    let bytes = PARTS[part].as_bytes();
                    let mut at = 0;
                    while at < bytes.len() {
                        joined[end] = bytes[at];
                        end += 1;
                        at += 1;
                    }
                    part += 1;
                }
                (joined, end)
            };
            match str::from_utf8(JOINED.0.split_at(JOINED.1).0) {
                Ok(message) => panic!("{}", message),
                Err(_) => panic!("there is no list of license notices for this target"),
            }
        };
    };
}

lists! {
    "aarch64-apple-darwin": "aarch64" "apple" "macos" "",
    "aarch64-pc-windows-msvc": "aarch64" "pc" "windows" "msvc",
    "aarch64-unknown-linux-gnu": "aarch64" "unknown" "linux" "gnu",
    "aarch64-unknown-linux-musl": "aarch64" "unknown" "linux" "musl",
    "x86_64-apple-darwin": "x86_64" "apple" "macos" "",
    "x86_64-pc-windows-msvc": "x86_64" "pc" "windows" "msvc",
    "x86_64-unknown-linux-gnu": "x86_64" "unknown" "linux" "gnu",
    "x86_64-unknown-linux-musl": "x86_64" "unknown" "linux" "musl",
}

// The lists are of builds that use the system's glibc.
#[cfg(all(target_env = "gnu", target_feature = "crt-static"))]
compile_error!(
    "`ferr` can't be built with glibc linked in, because no list of license notices names glibc"
);

/// Runs the command.
pub(crate) fn run(mut arguments: Arguments, output: &mut Output<'_>, failures: &Failures) -> Exit {
    let not_written = LicensesExit::OutputNotWritten;
    match asks_for_help(&mut arguments) {
        Ok(true) => print(help::LICENSES, not_written, output, failures),
        Ok(false) => print(&[FERROCUP, NOTICES].concat(), not_written, output, failures),
        Err(mistake) => {
            report(Subject::Nothing, &[mistake], output, failures);
            LicensesExit::ArgumentsRefused.into()
        }
    }
}

/// Reads the arguments, which can only be the option that asks for help. The error is the diagnostic
/// for the first mistake.
fn asks_for_help(arguments: &mut Arguments) -> Result<bool, Diagnostic> {
    let Some(argument) = arguments.next()? else {
        return Ok(false);
    };
    if argument.is_help() {
        // It is used alone, as the one of `ferr` is.
        return match arguments.next()? {
            None => Ok(true),
            Some(extra) => Err(arguments.unexpected(&extra)),
        };
    }
    Err(match argument {
        Argument::Option(option) => arguments.unknown_option(&option),
        extra @ Argument::Value(_) => arguments.unexpected(&extra),
    })
}
