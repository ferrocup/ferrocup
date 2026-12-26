//! Asks Git what it ignores.

use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs, process};

use crate::cases::{Answer, Case};

/// Settings that a repository is given when it is made, or that depend on the machine. An option of
/// the command is stronger than any file.
const SETTINGS: [&str; 3] = [
    // Case counts, also on a file system that ignores it.
    "core.ignoreCase=false",
    // A name is compared as it is written.
    "core.precomposeUnicode=false",
    // No file of patterns but the `.gitignore` files.
    "core.excludesFile=",
];

/// The place that reads as an empty file.
const NOTHING: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };

/// An empty folder that is removed when this is dropped.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Result<Self, String> {
        let path = env::temp_dir().join(format!("ferrocup-git-ignore-{}-{name}", process::id()));
        fs::create_dir(&path)
            .map_err(|error| format!("cannot make the folder {}: {error}", path.display()))?;
        Ok(Self(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // A folder left behind is in the place for temporary files.
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Git, with every setting of the machine and of the person who runs it shut out.
pub(crate) struct Git {
    /// An empty folder that stands for the home folder.
    home: Folder,
}

impl Git {
    pub(crate) fn new() -> Result<Self, String> {
        let home = Folder::new("home")?;
        Ok(Self { home })
    }

    /// Git in `folder`, which reads no configuration but the repository's own.
    fn command(&self, folder: &Path) -> Command {
        let mut git = Command::new("git");
        // A variable such as `GIT_DIR` or `GIT_CONFIG_COUNT` would change what Git reads.
        for (name, _) in env::vars_os() {
            if name.to_string_lossy().to_uppercase().starts_with("GIT_") {
                git.env_remove(name);
            }
        }
        git.current_dir(folder)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_SYSTEM", NOTHING)
            .env("GIT_CONFIG_GLOBAL", NOTHING)
            .env("HOME", &self.home.0)
            .env("USERPROFILE", &self.home.0)
            .env("XDG_CONFIG_HOME", &self.home.0);
        for setting in SETTINGS {
            git.args(["-c", setting]);
        }
        git
    }

    /// The version, such as `2.54.0`, without what a vendor adds after it.
    pub(crate) fn version(&self) -> Result<String, String> {
        let output = run(self.command(&self.home.0).arg("--version"), "", &[0])?;
        let text = String::from_utf8_lossy(&output).into_owned();
        numbers(&text).ok_or_else(|| format!("Git gives no version: {text:?}"))
    }

    /// What Git says of each path of a case, in order.
    pub(crate) fn answers(&self, case: &Case) -> Result<Vec<Answer>, String> {
        let repository = Folder::new("repository")?;
        let root = &repository.0;
        // With no template there is no `.git/info/exclude`.
        run(
            self.command(root).args(["init", "--quiet", "--template="]),
            "",
            &[0],
        )?;
        for gitignore in &case.gitignores {
            write(&root.join(&gitignore.path), &gitignore.text())?;
        }
        let paths: Vec<String> = case.paths.iter().map(crate::cases::Asked::path).collect();
        for path in &paths {
            let place = root.join(path);
            if path.ends_with('/') {
                fs::create_dir_all(&place)
                    .map_err(|error| format!("cannot make {path:?}: {error}"))?;
            } else {
                write(&place, "")?;
            }
        }

        let ignored = self.check_ignore(root, &paths)?;
        let listed = self.list_ignored(root)?;
        for path in paths.iter().filter(|path| !path.ends_with('/')) {
            if ignored.contains_key(path) != listed.contains(path) {
                return Err(format!(
                    "`git check-ignore` and `git ls-files` disagree on {path:?}"
                ));
            }
        }
        Ok(paths
            .iter()
            .map(|path| match ignored.get(name(path)) {
                Some(by) => Answer::Ignored(by.clone()),
                None => Answer::Kept,
            })
            .collect())
    }

    /// Each of `paths` that is ignored, with the `.gitignore` file and the line that ignore it.
    fn check_ignore(
        &self,
        root: &Path,
        paths: &[String],
    ) -> Result<HashMap<String, String>, String> {
        // Given `a/`, Git also asks `a/.gitignore` and patterns such as `a/**`, which are about what is
        // in the folder. Given `a`, it looks at the disk and sees a folder.
        //
        // Git takes a `:` at the start of what it is given for a sign of its own, and then asks
        // about another name or refuses. Behind `./` a name is only a name.
        let mut input = String::new();
        for path in paths {
            input.push_str("./");
            input.push_str(name(path));
            input.push('\0');
        }
        let arguments = ["check-ignore", "--no-index", "--verbose", "-z", "--stdin"];
        // It gives 1 when nothing is ignored.
        let output = run(self.command(root).args(arguments), &input, &[0, 1])?;
        let fields = fields(output)?;
        let mut ignored = HashMap::new();
        for answer in fields.chunks(4) {
            let [file, line, pattern, path] = answer else {
                return Err("`git check-ignore` gives answers in another form".to_owned());
            };
            let Some(path) = path.strip_prefix("./") else {
                return Err(format!(
                    "`git check-ignore` answers for `{path}`, which was not asked"
                ));
            };
            // A line that takes a path back is given too.
            if !pattern.starts_with('!') {
                ignored.insert(path.to_owned(), format!("{file}:{line}"));
            }
        }
        Ok(ignored)
    }

    /// Every file that Git ignores when it looks for files.
    fn list_ignored(&self, root: &Path) -> Result<HashSet<String>, String> {
        let arguments = [
            "ls-files",
            "--others",
            "--ignored",
            "--exclude-per-directory=.gitignore",
            "-z",
        ];
        let output = run(self.command(root).args(arguments), "", &[0])?;
        Ok(fields(output)?.into_iter().collect())
    }
}

/// A path without the `/` that says it is a folder.
fn name(path: &str) -> &str {
    path.strip_suffix('/').unwrap_or(path)
}

/// The three numbers of a version in what `git --version` prints.
fn numbers(text: &str) -> Option<String> {
    let version = text
        .trim()
        .strip_prefix("git version ")?
        .split(' ')
        .next()?;
    let numbers: Vec<&str> = version
        .split('.')
        .take_while(|part| part.bytes().all(|byte| byte.is_ascii_digit()))
        .take(3)
        .collect();
    (numbers.len() == 3).then(|| numbers.join("."))
}

/// The parts of an output that each end with a zero byte.
fn fields(output: Vec<u8>) -> Result<Vec<String>, String> {
    let text = String::from_utf8(output).map_err(|_| "Git gives a path that is not UTF-8")?;
    Ok(text.split_terminator('\0').map(str::to_owned).collect())
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    let parent = path.parent().unwrap_or(path);
    fs::create_dir_all(parent)
        .and_then(|()| fs::write(path, text))
        .map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// Runs a command to its end and gives its output. It fails when the exit code is none of `codes`.
fn run(command: &mut Command, input: &str, codes: &[i32]) -> Result<Vec<u8>, String> {
    let shown = command
        .get_args()
        .map(OsStr::to_string_lossy)
        .collect::<Vec<_>>()
        .join(" ");
    let failed = |error: &dyn std::fmt::Display| format!("`git {shown}` failed: {error}");
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| failed(&error))?;
    if let Some(mut stdin) = child.stdin.take() {
        // The input of one case is small enough for a pipe to hold.
        stdin
            .write_all(input.as_bytes())
            .map_err(|error| failed(&error))?;
    }
    let output = child.wait_with_output().map_err(|error| failed(&error))?;
    if output
        .status
        .code()
        .is_some_and(|code| codes.contains(&code))
    {
        Ok(output.stdout)
    } else {
        Err(failed(&String::from_utf8_lossy(&output.stderr)))
    }
}

#[cfg(test)]
mod tests {
    use super::numbers;

    #[test]
    fn a_version_is_three_numbers() {
        for text in [
            "git version 2.54.0\n",
            "git version 2.54.0 (Apple Git-157)\n",
            "git version 2.54.0.windows.1\r\n",
        ] {
            assert_eq!(numbers(text).as_deref(), Some("2.54.0"), "{text:?}");
        }
        for text in ["", "git version 2.54\n", "git version 2.x.1\n", "2.54.0"] {
            assert_eq!(numbers(text), None, "{text:?}");
        }
    }
}
