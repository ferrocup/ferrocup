//! Lists the license notices of what each build of `ferr` is built from.
//!
//! There is one list for each target of a release, in `crates/ferrocup_cli/notices/`. It holds the
//! crates that are built into `ferr` for that target, what the Rust toolchain adds, and Unicode's
//! data. One more list, `playground/NOTICES.txt`, holds the same for the module of the playground.
//! The texts are copied, and never written from a license's name. The design document is
//! `docs/design/license-notices.md`.
//!
//! - With no option it writes the lists.
//! - With `--check` it writes nothing, and fails when a committed list differs from what it would
//!   write.
//!
//! It never uses the network: Cargo is run with `--offline`.
//!
//! What it reads beside it is `toolchain.txt`, the part about the toolchain, which is kept by hand,
//! and `supplied/`, the texts for a crate that ships none.
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::print_stderr,
    reason = "a tool that starts a program, reads and writes files of the repository, and says what went wrong"
)]

mod cargo;
mod crates;
mod list;
mod toolchain;
mod unicode;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::{env, fs, io};

/// The targets that a release has a build for, by the names Rust has for them.
const TARGETS: [&str; 8] = [
    "aarch64-apple-darwin",
    "aarch64-pc-windows-msvc",
    "aarch64-unknown-linux-gnu",
    "aarch64-unknown-linux-musl",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl",
];

/// The folder of the lists, from the root of the repository.
const LISTS: &str = "crates/ferrocup_cli/notices";
/// The target of the playground's module.
const MODULE_TARGET: &str = "wasm32-unknown-unknown";
/// The list of the playground's module.
const MODULE_LIST: &str = "playground/NOTICES.txt";
/// The file that pins the toolchain.
const PINNED: &str = "rust-toolchain.toml";
/// The part about the toolchain.
const TOOLCHAIN: &str = "tools/stable/notices/toolchain.txt";
/// The folder of the texts for crates that ship none.
const SUPPLIED: &str = "tools/stable/notices/supplied";
/// The folder of Unicode's data files.
const UNICODE: &str = "tools/stable/unicode/data";

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let work = match arguments.as_slice() {
        [] => write,
        [option] if option == "--check" => check,
        _ => {
            eprintln!("usage: ferrocup_tool_notices [--check]");
            return ExitCode::from(2);
        }
    };
    match root().and_then(|root| work(&root)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// The root of the repository, three folders above this package. Cargo says where the package is
/// each time it runs the tool.
fn root() -> Result<PathBuf, String> {
    env::var_os("CARGO_MANIFEST_DIR")
        .map(|package| Path::new(&package).join("../../.."))
        .ok_or_else(|| {
            "run this tool with `cargo run`, which says where the repository is".to_owned()
        })
}

fn write(root: &Path) -> Result<(), String> {
    let lists = lists(root)?;
    let folder = root.join(LISTS);
    fs::create_dir_all(&folder).map_err(|error| format!("cannot make {LISTS}: {error}"))?;
    for (name, text) in lists.of_targets {
        fs::write(folder.join(&name), text)
            .map_err(|error| format!("cannot write {LISTS}/{name}: {error}"))?;
    }
    fs::write(root.join(MODULE_LIST), lists.of_module)
        .map_err(|error| format!("cannot write {MODULE_LIST}: {error}"))?;
    no_others(&folder)
}

fn check(root: &Path) -> Result<(), String> {
    let lists = lists(root)?;
    check_lists(&root.join(LISTS), lists.of_targets)?;
    check_module(&root.join(MODULE_LIST), &lists.of_module)
}

/// Fails when `file` is not this list of the playground's module.
fn check_module(file: &Path, list: &str) -> Result<(), String> {
    match fs::read(file) {
        Ok(committed) if committed == list.as_bytes() => Ok(()),
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(format!("cannot read {MODULE_LIST}: {error}"))
        }
        _ => Err(format!(
            "out of date: {MODULE_LIST}. Run `just notices`, and read what it changes."
        )),
    }
}

/// Fails when what is in `folder` is not these lists, each a name and its text.
fn check_lists(folder: &Path, lists: Vec<(String, String)>) -> Result<(), String> {
    let mut stale = Vec::new();
    for (name, text) in lists {
        match fs::read(folder.join(&name)) {
            Ok(committed) if committed == text.as_bytes() => {}
            Ok(_) => stale.push(name),
            Err(error) if error.kind() == io::ErrorKind::NotFound => stale.push(name),
            Err(error) => return Err(format!("cannot read {LISTS}/{name}: {error}")),
        }
    }
    if !stale.is_empty() {
        return Err(format!(
            "out of date in {LISTS}: {}. Run `just notices`, and read what it changes.",
            stale.join(", ")
        ));
    }
    no_others(folder)
}

/// Fails when the folder of the lists holds anything that is not the list of a target, such as the
/// one of a target that is no longer released.
fn no_others(folder: &Path) -> Result<(), String> {
    let entries = fs::read_dir(folder).map_err(|error| format!("cannot read {LISTS}: {error}"))?;
    for entry in entries {
        let name = entry
            .map_err(|error| format!("cannot read {LISTS}: {error}"))?
            .file_name();
        let name = name.to_string_lossy();
        // A system may leave a hidden file of its own.
        if !name.starts_with('.') && !TARGETS.iter().any(|target| name == file_name(target)) {
            return Err(format!(
                "{LISTS}/{name} is not the list of a target: remove it"
            ));
        }
    }
    Ok(())
}

fn file_name(target: &str) -> String {
    format!("{target}.txt")
}

struct Lists {
    /// The name of the list of each target of a release, and its text.
    of_targets: Vec<(String, String)>,
    /// The text of the list of the playground's module.
    of_module: String,
}

fn lists(root: &Path) -> Result<Lists, String> {
    let known: Vec<_> = TARGETS.into_iter().chain([MODULE_TARGET]).collect();
    let toolchain = toolchain::read(&read(root, TOOLCHAIN)?, &read(root, PINNED)?, &known)
        .map_err(|error| format!("{TOOLCHAIN}: {error}"))?;
    let unicode = unicode::entry(&root.join(UNICODE))?;
    let list = |head: &str, package, target| {
        Ok::<_, String>(list::list(
            head,
            &crates::built_in(root, package, target, &root.join(SUPPLIED))?,
            &toolchain::of_target(&toolchain, target),
            &unicode,
        ))
    };
    let of_targets = TARGETS
        .iter()
        .map(|target| {
            let head = format!(
                "Notices for ferr on {target}\n\n\
                 Code or data of each project below is built into this ferr.\n"
            );
            Ok((file_name(target), list(&head, "ferrocup_cli", target)?))
        })
        .collect::<Result<_, String>>()?;
    let head = "Notices for the Ferrocup playground\n\n\
                Code or data of each project below is built into the module that formats Java in the\n\
                browser, or into the JavaScript that calls it.\n";
    Ok(Lists {
        of_targets,
        of_module: list(head, "ferrocup_wasm", MODULE_TARGET)?,
    })
}

fn read(root: &Path, path: &str) -> Result<String, String> {
    fs::read_to_string(root.join(path)).map_err(|error| format!("cannot read {path}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_of_the_module_that_is_stale_or_missing_fails_the_check() {
        let file = env::temp_dir().join(format!("ferrocup-notices-{}-module", std::process::id()));
        fs::write(&file, "text\n").unwrap();
        assert_eq!(check_module(&file, "text\n"), Ok(()));
        let stale = format!("out of date: {MODULE_LIST}.");
        assert!(
            check_module(&file, "other\n")
                .unwrap_err()
                .starts_with(&stale)
        );
        fs::remove_file(&file).unwrap();
        assert!(
            check_module(&file, "text\n")
                .unwrap_err()
                .starts_with(&stale)
        );
    }

    #[test]
    fn a_list_that_is_stale_or_missing_or_of_no_target_fails_the_check() {
        let folder = env::temp_dir().join(format!("ferrocup-notices-{}-check", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let lists = || -> Vec<_> {
            let names = TARGETS.iter().map(|target| file_name(target));
            names.map(|name| (name, "text\n".to_owned())).collect()
        };
        for (name, text) in lists() {
            fs::write(folder.join(name), text).unwrap();
        }
        let check = || check_lists(&folder, lists());
        assert_eq!(check(), Ok(()));

        let list = folder.join(file_name(TARGETS[3]));
        let stale = format!("out of date in {LISTS}: {}.", file_name(TARGETS[3]));
        fs::write(&list, "text\r\n").unwrap();
        assert!(check().unwrap_err().starts_with(&stale));
        fs::remove_file(&list).unwrap();
        assert!(check().unwrap_err().starts_with(&stale));
        fs::write(&list, "text\n").unwrap();

        fs::write(folder.join("sparc-sun-solaris.txt"), "text\n").unwrap();
        assert!(
            check()
                .unwrap_err()
                .contains("sparc-sun-solaris.txt is not the list")
        );
        // A folder left behind is in the place for temporary files.
        let _ = fs::remove_dir_all(&folder);
    }
}
