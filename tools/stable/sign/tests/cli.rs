//! The built tool, run as a release runs it. Each test makes its own key, in a new folder of its
//! own that goes when the test ends.
#![expect(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "tests start the tool and make the files that it reads, and one that can't be made fails the test"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

/// A new folder of one test's own, in Cargo's folder for tests' files.
struct Folder(PathBuf);

impl Folder {
    /// Fails if the folder is already there, so dropping it only ever deletes what the test made.
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "cli-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run(key: Option<&str>, arguments: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ferrocup_tool_sign"));
    command.args(arguments).env_remove("FERROCUP_SIGNING_KEY");
    if let Some(key) = key {
        command.env("FERROCUP_SIGNING_KEY", key);
    }
    command.output().unwrap()
}

/// Runs a command that must fail, and gives its message. Nothing may go to standard output.
fn refused(key: Option<&str>, arguments: &[&str]) -> String {
    let output = run(key, arguments);
    assert_eq!(output.status.code(), Some(2), "{arguments:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Makes a key pair, and gives the private key.
fn key(folder: &Folder) -> String {
    let files = [folder.path("key"), folder.path("key.pub")];
    let output = run(None, &["keygen", &files[0], &files[1]]);
    assert!(output.status.success());
    fs::read_to_string(&files[0]).unwrap()
}

#[test]
fn keygen_writes_both_halves_and_prints_neither() {
    let folder = Folder::new();
    let (private, public) = (folder.path("key"), folder.path("key.pub"));
    let output = run(None, &["keygen", &private, &public]);
    assert!(output.status.success());
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("private key: {private}\npublic key: {public}\n")
    );
    let private_text = fs::read_to_string(&private).unwrap();
    let public_text = fs::read_to_string(&public).unwrap();
    assert!(private_text.starts_with("-----BEGIN PRIVATE KEY-----\n"));
    assert!(public_text.starts_with("-----BEGIN PUBLIC KEY-----\n"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = fs::metadata(&private).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

#[test]
fn keygen_never_replaces_a_file() {
    let folder = Folder::new();
    let (private, public) = (folder.path("key"), folder.path("key.pub"));
    fs::write(&public, "public").unwrap();
    assert!(refused(None, &["keygen", &private, &public]).contains("already exists"));
    assert!(
        !Path::new(&private).exists(),
        "no private key is left alone"
    );
    assert_eq!(fs::read_to_string(&public).unwrap(), "public");

    let other = folder.path("other.pub");
    fs::write(&private, "private").unwrap();
    assert!(refused(None, &["keygen", &private, &other]).contains(&private));
    assert_eq!(fs::read_to_string(&private).unwrap(), "private");
    assert!(!Path::new(&other).exists());
}

#[test]
fn keygen_says_when_a_private_key_is_left_alone() {
    let folder = Folder::new();
    let private = folder.path("key");
    let message = refused(None, &["keygen", &private, &folder.path("none/key.pub")]);
    assert!(message.contains("delete it, and start again"), "{message}");
    assert!(Path::new(&private).exists());
}

#[test]
fn sign_writes_a_der_signature_and_never_replaces_one() {
    let folder = Folder::new();
    let key = key(&folder);
    let (binary, signature) = (folder.path("ferr"), folder.path("ferr.sig"));
    fs::write(&binary, b"\x7fELF").unwrap();
    let target = "x86_64-unknown-linux-musl";
    let arguments = ["sign", "1.2.0", target, &binary, &signature];
    assert!(run(Some(&key), &arguments).status.success());
    let made = fs::read(&signature).unwrap();
    assert_eq!(made.first(), Some(&0x30), "a DER sequence");
    assert!(refused(Some(&key), &arguments).contains("cannot write the signature file"));
    assert_eq!(fs::read(&signature).unwrap(), made);
}

/// Fails when a message holds 8 characters in a row of the private key.
#[track_caller]
fn holds_no_part_of_the_key(message: &str, key: &str) {
    let lines = key.lines().filter(|line| !line.starts_with('-'));
    let secret: Vec<char> = lines.flat_map(str::chars).collect();
    assert!(secret.len() > 200);
    for part in secret.windows(8) {
        let part: String = part.iter().collect();
        assert!(!message.contains(&part), "{message}");
    }
}

#[test]
fn a_refusal_writes_nothing_and_never_shows_the_key() {
    let folder = Folder::new();
    let key = key(&folder);
    let (binary, signature) = (folder.path("ferr"), folder.path("ferr.sig"));
    let (missing, empty) = (folder.path("none"), folder.path("empty"));
    fs::write(&binary, b"binary").unwrap();
    fs::write(&empty, b"").unwrap();
    let target = "aarch64-apple-darwin";
    // The key without its last line, as a bad paste leaves it.
    let damaged = key.replace("-----END PRIVATE KEY-----", "");
    let line = key.lines().nth(1).unwrap();
    for (key_given, version, target, binary, says) in [
        (None, "1.2.0", target, &binary, "FERROCUP_SIGNING_KEY"),
        (Some(&damaged), "1.2.0", target, &binary, "private key"),
        (Some(&key), "v1.2.0", target, &binary, "the version"),
        (Some(&key), "1.2.0", "linux", &binary, "the target"),
        (
            Some(&key),
            "1.2.0",
            target,
            &missing,
            "cannot read the binary",
        ),
        (Some(&key), "1.2.0", target, &empty, "the binary is empty"),
        // The key where something else belongs.
        (Some(&key), line, target, &binary, "the version"),
        (Some(&key), "1.2.0", line, &binary, "the target"),
        (
            Some(&key),
            "1.2.0",
            target,
            &line.to_owned(),
            "cannot read the binary",
        ),
    ] {
        let arguments = ["sign", version, target, binary, &signature];
        let message = refused(key_given.map(String::as_str), &arguments);
        assert!(message.contains(says), "{message}");
        holds_no_part_of_the_key(&message, &key);
        assert!(!Path::new(&signature).exists(), "{message}");
    }
    let no_folder = format!("{}/{line}", folder.path("none"));
    let arguments = ["sign", "1.2.0", target, &binary, &no_folder];
    holds_no_part_of_the_key(&refused(Some(&key), &arguments), &key);
}

#[cfg(unix)]
#[test]
fn a_key_that_is_not_text_is_never_shown() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt as _;

    let output = Command::new(env!("CARGO_BIN_EXE_ferrocup_tool_sign"))
        .args(["sign", "1.2.0", "aarch64-apple-darwin", "none", "none.sig"])
        .env("FERROCUP_SIGNING_KEY", OsStr::from_bytes(b"SECRET\xff"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(message.contains("FERROCUP_SIGNING_KEY"), "{message}");
    assert!(!message.contains("SECRET"));
}

#[test]
fn anything_else_prints_how_to_use_it() {
    for arguments in [
        &[][..],
        &["keygen"],
        &["sign", "1.2.0"],
        &["verify", "a", "b"],
    ] {
        assert!(
            refused(None, arguments).contains("usage: "),
            "{arguments:?}"
        );
    }
}
