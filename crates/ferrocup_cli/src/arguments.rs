//! The arguments of `ferr`.
//!
//! `lexopt` splits them into options and values. What each means, and what is said of a mistake, is
//! decided here. The rules are strict, because a rule can be loosened later without breaking a
//! script, and not the reverse.

use std::ffi::OsString;

use ferrocup_diagnostics::Diagnostic;
use lexopt::{Arg, Parser};

/// What a run that names no command is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Request {
    /// The help.
    Help,
    /// The version.
    Version,
}

/// Reads the arguments, which leave out the program's own name. The error is the diagnostic for the
/// first mistake.
pub(crate) fn read(arguments: impl IntoIterator<Item = OsString>) -> Result<Request, Diagnostic> {
    let mut arguments = Arguments::new(arguments);
    let (request, option) = match arguments.next()? {
        None => return Ok(Request::Help),
        Some(Argument::Option(option)) => match option.as_str() {
            "-h" | "--help" => (Request::Help, option),
            "--version" => (Request::Version, option),
            _ => {
                return Err(mistake(
                    format!("unknown option `{option}`"),
                    SEE_THE_OPTIONS,
                ));
            }
        },
        Some(Argument::Value(value)) => {
            return Err(mistake(
                format!("unknown command `{}`", value.to_string_lossy()),
                "run `ferr --help` to see what `ferr` can do",
            ));
        }
    };
    match arguments.next()? {
        None => Ok(request),
        Some(extra) => {
            let extra = match extra {
                Argument::Option(option) => option,
                Argument::Value(value) => value.to_string_lossy().into_owned(),
            };
            Err(mistake(
                format!("unexpected argument `{extra}` after `{option}`"),
                "`--help` and `--version` are each used alone",
            ))
        }
    }
}

/// The help line for a mistake with an option of `ferr` itself.
const SEE_THE_OPTIONS: &str = "run `ferr --help` to see the options";

/// The diagnostic for a mistake in the arguments, with what to do about it.
fn mistake(message: impl Into<String>, help: &str) -> Diagnostic {
    Diagnostic::error(message).with_help(help)
}

/// One argument, or one of the short options that an argument such as `-ab` holds.
enum Argument {
    /// An option as it was typed, with its dashes. A part that is not valid Unicode is U+FFFD.
    Option(String),
    /// Anything else, as the operating system gave it.
    Value(OsString),
}

/// The arguments that are not read yet.
struct Arguments {
    parser: Parser,
    /// Whether a `--` has been read, after which every argument is a value.
    only_values: bool,
}

impl Arguments {
    fn new(arguments: impl IntoIterator<Item = OsString>) -> Self {
        Self {
            parser: Parser::from_args(arguments),
            only_values: false,
        }
    }

    /// The next argument, or `None` when there is none. A value given to the option before it, such
    /// as the `x` of `--help=x`, is a mistake, and so is a `--` that nothing follows.
    fn next(&mut self) -> Result<Option<Argument>, Diagnostic> {
        // `lexopt` does not tell a `--` at the end from the end itself, so it is looked for first.
        // In the middle of an argument such as `-ab` there are no raw arguments to look at.
        if !self.only_values
            && let Some(rest) = self.parser.try_raw_args()
            && let [first, after @ ..] = rest.as_slice()
            && first == "--"
        {
            if after.is_empty() {
                return Err(mistake("nothing follows `--`", "remove the `--`"));
            }
            self.only_values = true;
        }
        let option = match self.parser.next() {
            Ok(None) => return Ok(None),
            Ok(Some(Arg::Value(value))) => return Ok(Some(Argument::Value(value))),
            // `--=x`, an option with no name. Without its value it would read as `--`.
            Ok(Some(Arg::Long(""))) => {
                let value = self.parser.optional_value().unwrap_or_default();
                format!("--={}", value.to_string_lossy())
            }
            Ok(Some(Arg::Long(name))) => format!("--{name}"),
            // The last dash of `-h-`. With another dash it would read as `--`.
            Ok(Some(Arg::Short('-'))) => "-".to_owned(),
            Ok(Some(Arg::Short(name))) => format!("-{name}"),
            Err(lexopt::Error::UnexpectedValue { option, .. }) => {
                return Err(mistake(
                    format!("option `{option}` takes no value"),
                    SEE_THE_OPTIONS,
                ));
            }
            // Its other errors are about values, which nothing here asks it for.
            Err(_) => return Err(mistake("the arguments can't be read", SEE_THE_OPTIONS)),
        };
        Ok(Some(Argument::Option(option)))
    }
}
