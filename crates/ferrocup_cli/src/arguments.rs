//! The arguments of `ferr`.
//!
//! `lexopt` splits them into options and values. What each means, and what is said of a mistake, is
//! decided here. The rules are strict, because a rule can be loosened later without breaking a
//! script, and not the reverse.

use std::borrow::Cow;
use std::ffi::OsString;

use ferrocup_diagnostics::Diagnostic;
use lexopt::{Arg, Parser};

use crate::command::Command;

/// What a run is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Request {
    /// The help of `ferr` itself.
    Help,
    /// The version.
    Version,
    /// This command. The arguments after its name are not read yet.
    Command(Command),
}

/// Reads the arguments up to the name of a command. When they name none, it reads them all. The error
/// is the diagnostic for the first mistake.
pub(crate) fn read(arguments: &mut Arguments) -> Result<Request, Diagnostic> {
    let (request, option) = match arguments.next()? {
        None => return Ok(Request::Help),
        Some(Argument::Option(option)) => match option.as_str() {
            HELP_SHORT | HELP => (Request::Help, option),
            "--version" => (Request::Version, option),
            _ => return Err(arguments.unknown_option(&option)),
        },
        Some(Argument::Value(value)) => {
            let Some(command) = Command::named(&value) else {
                return Err(mistake(
                    format!("unknown command `{}`", value.to_string_lossy()),
                    "run `ferr --help` to see what `ferr` can do",
                ));
            };
            arguments.command = Some(command);
            return Ok(Request::Command(command));
        }
    };
    match arguments.next()? {
        None => Ok(request),
        Some(extra) => Err(mistake(
            format!("unexpected argument `{}` after `{option}`", extra.shown()),
            "`--help` and `--version` are each used alone",
        )),
    }
}

/// The option that asks for help.
const HELP: &str = "--help";

/// The same option in its short form.
const HELP_SHORT: &str = "-h";

/// The diagnostic for a mistake in the arguments, with what to do about it.
pub(crate) fn mistake(message: impl Into<String>, help: impl Into<String>) -> Diagnostic {
    Diagnostic::error(message).with_help(help)
}

/// One argument, or one of the short options that an argument such as `-ab` holds.
pub(crate) enum Argument {
    /// An option as it was typed, with its dashes. A part that is not valid Unicode is U+FFFD.
    Option(String),
    /// Anything else, as the operating system gave it.
    Value(OsString),
}

impl Argument {
    /// Whether this is the option that asks for help.
    pub(crate) fn is_help(&self) -> bool {
        matches!(self, Self::Option(option) if option == HELP || option == HELP_SHORT)
    }

    /// The argument as a message shows it.
    fn shown(&self) -> Cow<'_, str> {
        match self {
            Self::Option(option) => Cow::Borrowed(option),
            Self::Value(value) => value.to_string_lossy(),
        }
    }
}

/// The arguments that are not read yet.
pub(crate) struct Arguments {
    parser: Parser,
    /// The command they belong to, once its name has been read.
    command: Option<Command>,
    /// Whether a `--` has been read, after which every argument is a value.
    only_values: bool,
}

impl Arguments {
    /// `arguments` leave out the program's own name.
    pub(crate) fn new(arguments: impl IntoIterator<Item = OsString>) -> Self {
        Self {
            parser: Parser::from_args(arguments),
            command: None,
            only_values: false,
        }
    }

    /// The next argument, or `None` when there is none. A value given to the option before it, such
    /// as the `x` of `--help=x`, is a mistake, and so is a `--` that nothing follows.
    pub(crate) fn next(&mut self) -> Result<Option<Argument>, Diagnostic> {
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
                    self.see_the_options(),
                ));
            }
            // Its other errors are about values, which only `value_of` asks it for.
            Err(_) => {
                return Err(mistake(
                    "the arguments can't be read",
                    self.see_the_options(),
                ));
            }
        };
        Ok(Some(Argument::Option(option)))
    }

    /// The value of the option that [`next`](Self::next) gave last. The argument after it is taken
    /// whatever it looks like, so `--help` can be a value.
    pub(crate) fn value_of(&mut self, option: &str) -> Result<OsString, Diagnostic> {
        self.parser.value().map_err(|_| {
            mistake(
                format!("option `{option}` needs a value"),
                self.see_the_options(),
            )
        })
    }

    /// The mistake of an option that is given again, where one of the two would have to be ignored.
    pub(crate) fn repeated(&self, option: &str) -> Diagnostic {
        mistake(
            format!("option `{option}` is given more than once"),
            self.see_the_options(),
        )
    }

    /// The mistake of an option that `ferr`, or the command, does not have.
    pub(crate) fn unknown_option(&self, option: &str) -> Diagnostic {
        mistake(format!("unknown option `{option}`"), self.see_the_options())
    }

    /// The mistake of an argument too many for a command, or of a `--help` in the wrong place.
    pub(crate) fn unexpected(&self, argument: &Argument) -> Diagnostic {
        mistake(
            format!("unexpected argument `{}`", argument.shown()),
            self.see_the_options(),
        )
    }

    /// The help line for a mistake with an option or an argument.
    fn see_the_options(&self) -> String {
        match self.command {
            None => "run `ferr --help` to see the options".to_owned(),
            Some(command) => {
                let name = command.name();
                format!("run `ferr {name} --help` to see the options")
            }
        }
    }
}
