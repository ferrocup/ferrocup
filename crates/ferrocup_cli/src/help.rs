//! The help texts. Each lists only what this build can do.

use std::fmt::Write;

use crate::command::Command;

/// What `ferr`, `ferr --help` and `ferr -h` print.
pub(crate) fn ferr() -> String {
    let widest = Command::ALL.map(|command| command.name().len());
    let width = widest.into_iter().max().unwrap_or_default();
    let mut commands = String::new();
    for command in Command::ALL {
        // Writing to a `String` never fails.
        let _ = writeln!(commands, "  {:width$}  {}", command.name(), command.about());
    }
    format!(
        "\
Ferrocup formats and lints Java code.

Usage: ferr [COMMAND]

Commands:
{commands}
Options:
  -h, --help     Print this help
      --version  Print the version
"
    )
}

/// What `ferr config --help` prints.
pub(crate) const CONFIG: &str = "\
Shows the settings for a path as TOML, and what leaves the path out.

Usage: ferr config [PATH]

Arguments:
  [PATH]  A file or a folder, which need not exist [default: the current folder]

Options:
  -h, --help  Print this help
";

/// What `ferr fmt --help` prints.
pub(crate) const FMT: &str = "\
Formats Java files in place.

Usage: ferr fmt [--check] [--no-gitignore] [--threads <N>] [PATH]...
       ferr fmt [--check] [--no-gitignore] [--threads <N>] --lines <FIRST>:<LAST> <FILE>
       ferr fmt [--check] [--no-gitignore] [--threads <N>] [--lines <FIRST>:<LAST>]
                --stdin-filepath <PATH>

Arguments:
  [PATH]...  Files, and folders to look for Java files in [default: the current folder]

Options:
      --check         Write no file, and list each file that would change
      --lines <FIRST>:<LAST>
                      Format only these lines of one file, with the rest of each statement or
                      declaration that they touch. The first line of a file is 1
      --no-gitignore  Also format files that a `.gitignore` file ignores
      --threads <N>   Use this many threads, or as many as the system can run at once with `0`
                      [default: 0]
      --stdin-filepath <PATH>
                      Format the text of standard input, and write it to standard output. The path
                      says which settings apply, and nothing needs to be there
  -h, --help          Print this help
";

/// What `ferr licenses --help` prints.
pub(crate) const LICENSES: &str = "\
Prints the licenses Ferrocup is offered under, and the license notices of the other projects that
this build of `ferr` is built from.

Usage: ferr licenses

Options:
  -h, --help  Print this help
";

/// What `ferr lsp --help` prints.
pub(crate) const LSP: &str = "\
Runs the language server on standard input and standard output. An editor starts it.

Usage: ferr lsp [--stdio]

Options:
      --stdio  Changes nothing: it is taken because many editors pass it
  -h, --help   Print this help
";
