//! The file of the reference formatter: where it is kept, and how it gets there.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{self, Command};
use std::{fs, io};

use sha2::{Digest as _, Sha256};

use crate::pin::Pin;

/// The folder it is kept in, from the root of the repository. Git ignores it.
const FOLDER: &str = "tools/stable/target/reference";

/// The path of the pinned file, from the root of the repository.
fn path(pin: &Pin) -> PathBuf {
    Path::new(FOLDER).join(format!("google-java-format-{}.jar", pin.version))
}

/// The path of the pinned file, whose hash is checked again, or an error when it is not there.
pub(crate) fn pinned(root: &Path, pin: &Pin) -> Result<PathBuf, String> {
    let place = root.join(path(pin));
    match fs::read(&place) {
        Ok(bytes) if sha256(&bytes) == pin.sha256 => {
            // The formatter is run in another folder. Java may not read the form of a path that
            // `canonicalize` gives on Windows.
            std::path::absolute(&place).map_err(|error| error.to_string())
        }
        _ => Err("the reference formatter is not here. Run `just fetch-reference`".to_owned()),
    }
}

/// Puts the pinned file in its place with `download`, which gives the bytes at an address. When the
/// file is there and has the pinned hash, nothing is downloaded. Bytes with another hash are never
/// written, and a file that has one is removed first, so that no failure leaves it there.
pub(crate) fn fetch(
    root: &Path,
    pin: &Pin,
    download: impl FnOnce(&str) -> Result<Vec<u8>, String>,
) -> Result<(), String> {
    let shown = path(pin);
    let shown = shown.display();
    let place = root.join(path(pin));
    match fs::read(&place) {
        Ok(bytes) if sha256(&bytes) == pin.sha256 => return Ok(()),
        Ok(_) => fs::remove_file(&place).map_err(|error| {
            format!("cannot remove {shown}, which is not the pinned file: {error}")
        })?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("cannot read {shown}: {error}")),
    }
    let bytes = download(&pin.address)?;
    let found = sha256(&bytes);
    if found != pin.sha256 {
        return Err(format!(
            "the file at {} has the SHA-256 {found}, and the pinned one is {}",
            pin.address, pin.sha256
        ));
    }
    // A run that is stopped leaves no half of a file in the place, and two runs at once do not write
    // into one file.
    let partial = place.with_extension(format!("{}.partial", process::id()));
    fs::create_dir_all(root.join(FOLDER))
        .and_then(|()| fs::write(&partial, bytes))
        .and_then(|()| fs::rename(&partial, &place))
        .map_err(|error| format!("cannot write {shown}: {error}"))
}

/// The bytes at an address, by `curl`, which follows a redirect to another `https` address only.
pub(crate) fn download(address: &str) -> Result<Vec<u8>, String> {
    let output = Command::new("curl")
        // First, so that it reads no `.curlrc` of the person who runs the tool.
        .arg("--disable")
        .args(["--fail", "--silent", "--show-error", "--location"])
        .args(["--proto", "=https", "--proto-redir", "=https"])
        // Give up on a server that does not answer, or that sends next to nothing for a minute.
        .args(["--connect-timeout", "30"])
        .args(["--speed-limit", "1000", "--speed-time", "60"])
        .arg(address)
        .output()
        .map_err(|error| format!("cannot run curl: {error}"))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(format!("cannot fetch {address}: {}", said.trim()));
    }
    Ok(output.stdout)
}

/// The SHA-256 of `bytes`, in lowercase hexadecimal digits.
pub(crate) fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut digits, byte| {
            // Writing to a string never fails.
            let _ = write!(digits, "{byte:02x}");
            digits
        })
}

#[cfg(test)]
mod tests {
    use std::env;

    use super::*;

    /// An empty folder that is removed when this is dropped.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = env::temp_dir().join(format!("ferrocup-jar-{}-{name}", process::id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// The pin of a file that holds `abc`. The hash is the first example of FIPS 180-2, appendix B.
    fn pin() -> Pin {
        Pin {
            version: "1.2".to_owned(),
            address: "https://a.test/b".to_owned(),
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".to_owned(),
            java: 27,
        }
    }

    #[test]
    fn a_file_with_the_pinned_hash_is_kept_and_not_fetched_again() {
        let root = Folder::new("kept");
        let from = |address: &str| {
            assert_eq!(address, "https://a.test/b");
            Ok(b"abc".to_vec())
        };
        fetch(&root.0, &pin(), from).unwrap();
        let folder = root.0.join(FOLDER);
        let kept: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(kept, ["google-java-format-1.2.jar"]);
        fetch(&root.0, &pin(), |_| Err("it was fetched again".to_owned())).unwrap();
        assert_eq!(fs::read(pinned(&root.0, &pin()).unwrap()).unwrap(), b"abc");
    }

    #[test]
    fn a_file_with_another_hash_is_refused_and_not_written() {
        let root = Folder::new("refused");
        let error = fetch(&root.0, &pin(), |_| Ok(b"abd".to_vec())).unwrap_err();
        assert!(error.starts_with("the file at https://a.test/b has the SHA-256 a52d159f"));
        assert!(!root.0.join("tools").exists());
    }

    #[test]
    fn a_file_that_was_changed_on_disk_is_fetched_again() {
        let root = Folder::new("changed");
        let place = root.0.join(path(&pin()));
        fs::create_dir_all(place.parent().unwrap()).unwrap();
        fs::write(&place, "abd").unwrap();
        pinned(&root.0, &pin()).unwrap_err();
        fetch(&root.0, &pin(), |_| Ok(b"abc".to_vec())).unwrap();
        assert_eq!(fs::read(&place).unwrap(), b"abc");
    }

    #[test]
    fn a_file_that_was_changed_on_disk_does_not_outlive_a_fetch_that_fails() {
        for (name, answer) in [
            ("offline", Err("offline".to_owned())),
            ("other", Ok(b"abe".to_vec())),
        ] {
            let root = Folder::new(name);
            let folder = root.0.join(FOLDER);
            fs::create_dir_all(&folder).unwrap();
            fs::write(root.0.join(path(&pin())), "abd").unwrap();
            fetch(&root.0, &pin(), |_| answer).unwrap_err();
            assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
        }
    }
}
