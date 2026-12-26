//! A project in a folder of its own, and the built `ferr` run in it.

use std::fmt::Write;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use expect_test::Expect;
use ferrocup_config::FERROCUP_VERSION;

/// A file that is formatted already, in every layout that the style may have.
pub(crate) const FORMATTED: &str = "class A {}\n";

/// The same file with other line endings.
pub(crate) const CRLF: &str = "class A {}\r\n";

/// The same file with an empty line at its start, which the style takes away.
pub(crate) const NOT_FORMATTED: &str = "\nclass A {}\n";

/// A `ferrocup.toml` that sets the two required keys and then `more`.
pub(crate) fn toml(more: &str) -> String {
    format!("java-version = 17\nferrocup-version = \"{FERROCUP_VERSION}\"\n{more}")
}

/// A folder that is removed when this is dropped.
pub(crate) struct Project {
    pub(crate) folder: PathBuf,
}

/// What a run came to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Ran {
    pub(crate) exit: i32,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

impl Project {
    /// A folder with nothing in it but a `.git`, so that no `.gitignore` file above it is read.
    pub(crate) fn without_settings() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "fmt-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        fs::create_dir_all(folder.join(".git")).unwrap();
        Self { folder }
    }

    /// The same with a `ferrocup.toml` that sets the required keys, and with these files.
    pub(crate) fn new(files: &[(&str, &str)]) -> Self {
        let project = Self::without_settings();
        project.file("ferrocup.toml", toml(""));
        for (path, text) in files {
            project.file(path, text);
        }
        project
    }

    /// Writes a file, and makes the folders above it.
    pub(crate) fn file(&self, path: &str, bytes: impl AsRef<[u8]>) {
        let path = self.folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    pub(crate) fn text(&self, path: &str) -> String {
        String::from_utf8(fs::read(self.folder.join(path)).unwrap()).unwrap()
    }

    /// Makes `link` a symbolic link to `target`, a path from the folder of the link.
    pub(crate) fn link(&self, link: &str, target: &str) {
        let link = self.folder.join(link);
        #[cfg(unix)]
        std::os::unix::fs::symlink(target, link).unwrap();
        #[cfg(windows)]
        if link.parent().unwrap().join(target).is_dir() {
            std::os::windows::fs::symlink_dir(target.replace('/', "\\"), link).unwrap();
        } else {
            std::os::windows::fs::symlink_file(target.replace('/', "\\"), link).unwrap();
        }
    }

    /// `ferr fmt` with these arguments, in the folder of the project.
    pub(crate) fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_ferr"));
        command
            .arg("fmt")
            .args(arguments)
            .current_dir(&self.folder)
            .env_remove("NO_COLOR")
            .stdin(Stdio::null());
        command
    }

    /// What a run printed, without what differs between two folders or two versions.
    pub(crate) fn ran(&self, output: std::process::Output) -> Ran {
        let folder = self.folder.to_str().unwrap().replace('\\', "/");
        let text = |bytes| {
            String::from_utf8(bytes)
                .unwrap()
                .replace(&folder, "FOLDER")
                .replace(FERROCUP_VERSION, "VERSION")
        };
        Ran {
            exit: output.status.code().unwrap(),
            stdout: text(output.stdout),
            stderr: text(output.stderr),
        }
    }

    /// Runs `ferr fmt`.
    pub(crate) fn run(&self, arguments: &[&str]) -> Ran {
        self.ran(self.command(arguments).output().unwrap())
    }

    /// Runs `ferr fmt`, and compares what it printed and what every file of the project holds then.
    /// The `ferrocup.toml` files are left out.
    #[track_caller]
    pub(crate) fn check(&self, arguments: &[&str], expected: &Expect) {
        let ran = self.run(arguments);
        expected.assert_eq(&format!("{ran}{}", self.files()));
    }

    /// Every file of the project but the `ferrocup.toml` files, with its text on one line.
    pub(crate) fn files(&self) -> String {
        let mut files = Vec::new();
        let mut folders = vec![self.folder.clone()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_symlink() {
                    continue;
                }
                if path.is_dir() {
                    folders.push(path);
                } else if !path.ends_with("ferrocup.toml") {
                    let name = path.strip_prefix(&self.folder).unwrap();
                    let name = name.to_str().unwrap().replace('\\', "/");
                    files.push((name, fs::read(path).unwrap()));
                }
            }
        }
        files.sort();
        let mut text = "--- files\n".to_owned();
        for (name, bytes) in files {
            writeln!(text, "{name} = \"{}\"", bytes.escape_ascii()).unwrap();
        }
        text
    }
}

impl std::fmt::Display for Ran {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "exit code: {}\n--- standard output\n{}--- standard error\n{}",
            self.exit, self.stdout, self.stderr
        )
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        // A test that failed must show its own failure, and not one of this.
        drop(fs::remove_dir_all(&self.folder));
    }
}
