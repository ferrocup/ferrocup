//! A project in a folder of its own, whose files are named by their addresses.

#![expect(
    clippy::disallowed_methods,
    reason = "a project is files on the disk, and it is for tests alone"
)]

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The lines of a `ferrocup.toml` that every one needs, and then `more`.
pub(crate) fn toml(more: &str) -> String {
    let version = env!("CARGO_PKG_VERSION");
    format!("java-version = 17\nferrocup-version = \"{version}\"\n{more}")
}

/// A folder that is removed when this is dropped.
pub(crate) struct Project {
    folder: PathBuf,
}

impl Project {
    /// A folder with nothing in it but a `.git`, so that no `.gitignore` file above it is read.
    pub(crate) fn without_settings() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        // The space and the letter outside ASCII are escaped in an address.
        let name = format!("sessions é {}-{number}", std::process::id());
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        fs::create_dir_all(folder.join(".git")).unwrap();
        Self { folder }
    }

    /// The same with a `ferrocup.toml` that sets the required keys and then `more`.
    pub(crate) fn new(more: &str) -> Self {
        let project = Self::without_settings();
        project.file("ferrocup.toml", &toml(more));
        project
    }

    /// Writes a file, and makes the folders above it.
    pub(crate) fn file(&self, path: &str, text: &str) {
        let path = self.folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Makes a link to `target`.
    #[cfg(unix)]
    pub(crate) fn link(&self, path: &str, target: &str) {
        std::os::unix::fs::symlink(target, self.folder.join(path)).unwrap();
    }

    /// The address of a file in the folder, as an editor writes it. Nothing needs to be there.
    pub(crate) fn uri(&self, path: &str) -> String {
        let path = format!("{}/{path}", self.shown());
        let mut uri = "file://".to_owned();
        if !path.starts_with('/') {
            uri.push('/');
        }
        for byte in path.bytes() {
            if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
                uri.push(byte.into());
            } else {
                write!(uri, "%{byte:02X}").unwrap();
            }
        }
        uri
    }

    /// The folder as a message shows it.
    pub(crate) fn shown(&self) -> String {
        self.folder.to_str().unwrap().replace('\\', "/")
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        // A test that failed must show its own failure, and not one of this.
        drop(fs::remove_dir_all(&self.folder));
    }
}
