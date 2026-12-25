//! A folder for one test.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use ferrocup_config::FERROCUP_VERSION;
use ferrocup_workspace::{FilePath, Workspace};

/// A `ferrocup.toml` for one version of Java, by which a test tells it from others.
pub(crate) fn toml(java_version: u8) -> String {
    format!("java-version = {java_version}\nferrocup-version = \"{FERROCUP_VERSION}\"\n")
}

/// A folder that is removed when this is dropped.
pub(crate) struct Temp {
    folder: PathBuf,
}

impl Temp {
    /// Makes an empty folder in the one that Cargo gives the tests.
    pub(crate) fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "disk-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        fs::create_dir_all(&folder).unwrap();
        Self { folder }
    }

    /// The path of `names`, which have a `/` between them, in the folder. It is the folder itself
    /// for an empty text.
    pub(crate) fn path(&self, names: &str) -> FilePath {
        let path = names
            .split('/')
            .filter(|name| !name.is_empty())
            .fold(self.folder.clone(), |path, name| path.join(name));
        FilePath::new(&path, None).unwrap()
    }

    /// Writes a file, and makes the folders above it.
    pub(crate) fn file(&self, names: &str, bytes: impl AsRef<[u8]>) -> FilePath {
        let path = self.path(names);
        fs::create_dir_all(path.as_path().parent().unwrap()).unwrap();
        fs::write(path.as_path(), bytes).unwrap();
        path
    }

    /// Makes a folder, and those above it.
    pub(crate) fn folder(&self, names: &str) -> FilePath {
        let path = self.path(names);
        fs::create_dir_all(path.as_path()).unwrap();
        path
    }

    /// Makes `link` a symbolic link to `target`, which is there or would be a file.
    pub(crate) fn link(&self, link: &str, target: &str) -> FilePath {
        let (link, target) = (self.path(link), self.path(target));
        #[cfg(unix)]
        std::os::unix::fs::symlink(target.as_path(), link.as_path()).unwrap();
        #[cfg(windows)]
        if target.as_path().is_dir() {
            std::os::windows::fs::symlink_dir(target.as_path(), link.as_path()).unwrap();
        } else {
            std::os::windows::fs::symlink_file(target.as_path(), link.as_path()).unwrap();
        }
        link
    }

    /// Makes a pipe that nothing writes to.
    #[cfg(unix)]
    pub(crate) fn pipe(&self, name: &str) -> FilePath {
        let path = self.path(name);
        let made = std::process::Command::new("mkfifo")
            .arg(path.as_path())
            .status();
        assert!(made.unwrap().success());
        path
    }

    /// A workspace whose current folder is this one, and that looks into no folder above it.
    pub(crate) fn workspace(&self) -> Workspace {
        Workspace::new(Some(self.path(""))).looking_no_higher_than(self.path(""))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        // A test that failed must show its own failure, and not one of this.
        drop(fs::remove_dir_all(&self.folder));
    }
}

/// A file that is read-only until this is dropped.
pub(crate) struct ReadOnly {
    path: PathBuf,
    before: fs::Permissions,
}

impl ReadOnly {
    /// Makes the file at `path` read-only. It is `None` when that holds nobody back, because the tests
    /// run as the superuser. There is then nothing to test.
    #[expect(
        clippy::print_stderr,
        reason = "whoever reads the output of the tests must see that one did nothing"
    )]
    pub(crate) fn new(path: &FilePath) -> Option<Self> {
        let path = path.as_path().to_path_buf();
        let before = fs::metadata(&path).unwrap().permissions();
        let mut permissions = before.clone();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions).unwrap();
        let read_only = Self { path, before };
        let is_held_back = fs::File::options()
            .write(true)
            .open(&read_only.path)
            .is_err();
        if !is_held_back {
            eprintln!("not tested: this user may write everything");
        }
        is_held_back.then_some(read_only)
    }
}

impl Drop for ReadOnly {
    fn drop(&mut self) {
        // On Windows a read-only file could not be removed.
        drop(fs::set_permissions(&self.path, self.before.clone()));
    }
}

/// Permissions taken from a file or a folder until this is dropped.
#[cfg(unix)]
pub(crate) struct Without {
    path: PathBuf,
    before: fs::Permissions,
}

#[cfg(unix)]
impl Without {
    /// Gives `path` the permissions `mode`. It is `None` when they hold nobody back, because the
    /// tests run as the superuser. There is then nothing to test.
    #[expect(
        clippy::print_stderr,
        reason = "whoever reads the output of the tests must see that one did nothing"
    )]
    pub(crate) fn permissions(path: &FilePath, mode: u32) -> Option<Self> {
        use std::os::unix::fs::PermissionsExt;
        let path = path.as_path().to_path_buf();
        let before = fs::metadata(&path).unwrap().permissions();
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        let without = Self { path, before };
        let is_held_back = if without.path.is_dir() {
            fs::read_dir(&without.path).is_err() || fs::metadata(without.path.join(".")).is_err()
        } else {
            fs::File::open(&without.path).is_err()
        };
        if !is_held_back {
            eprintln!("not tested: this user may read everything");
        }
        is_held_back.then_some(without)
    }
}

#[cfg(unix)]
impl Drop for Without {
    fn drop(&mut self) {
        drop(fs::set_permissions(&self.path, self.before.clone()));
    }
}
