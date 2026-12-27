//! The files of a release: their names and their hashes.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest as _, Sha256};

/// The targets that a release has a build for, by the names Rust has for them.
pub(crate) const TARGETS: [&str; 8] = [
    "aarch64-apple-darwin",
    "aarch64-pc-windows-msvc",
    "aarch64-unknown-linux-gnu",
    "aarch64-unknown-linux-musl",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl",
];

/// What the name of a program ends with on the system of `target`.
pub(crate) fn exe(target: &str) -> &'static str {
    if target.ends_with("-windows-msvc") {
        ".exe"
    } else {
        ""
    }
}

/// The name of the binary for `target`.
pub(crate) fn binary(target: &str) -> String {
    format!("ferr-{target}{}", exe(target))
}

/// The name of the signature of the binary for `target`.
pub(crate) fn signature(target: &str) -> String {
    format!("ferr-{target}.sig")
}

/// The name of the archive for `target`, which is for a person.
pub(crate) fn archive(version: &str, target: &str) -> String {
    let form = if exe(target).is_empty() {
        "tar.gz"
    } else {
        "zip"
    };
    format!("ferr-{version}-{target}.{form}")
}

/// The name of the package of the VS Code extension.
pub(crate) fn package(version: &str) -> String {
    format!("ferrocup-{version}.vsix")
}

/// Everything that the jobs of the Build stage hand on, by the name of the output that has its hash.
pub(crate) fn of_builds() -> impl Iterator<Item = (String, String)> {
    TARGETS
        .iter()
        .map(|target| (format!("sha256-{target}"), binary(target)))
}

/// The hash of each file that the jobs of the Build stage handed on, by the name of the file. `outputs`
/// is the outputs of those jobs, as a JSON object.
pub(crate) fn hashes_of_builds(outputs: &str) -> Result<BTreeMap<String, String>, String> {
    let outputs: serde_json::Value = serde_json::from_str(outputs)
        .map_err(|error| format!("the hashes of the builds: {error}"))?;
    of_builds()
        .map(|(output, name)| {
            let hash = outputs.get(&output).and_then(serde_json::Value::as_str);
            let hash = hash.ok_or_else(|| format!("no job gave the hash {output}"))?;
            Ok((name, hash.to_owned()))
        })
        .collect()
}

/// Asks that `folder` holds exactly the files that the jobs of the Build stage handed on, each with the
/// hash that its own job gave.
pub(crate) fn check_builds(folder: &Path, outputs: &str) -> Result<(), String> {
    let hashes = hashes_of_builds(outputs)?;
    for (name, hash) in &hashes {
        if sha256(&read(&folder.join(name))?) != *hash {
            return Err(format!("{name} is not the file that its job made"));
        }
    }
    let failed = |error| format!("cannot read {}: {error}", folder.display());
    for entry in fs::read_dir(folder).map_err(failed)? {
        let name = entry
            .map_err(failed)?
            .file_name()
            .to_string_lossy()
            .into_owned();
        if !hashes.contains_key(&name) {
            return Err(format!("{name} is not a file that a build hands on"));
        }
    }
    Ok(())
}

/// The path of the build for `target` in `folder`, which has to have the hash that its job gave.
/// `outputs` is as for [`hashes_of_builds`].
pub(crate) fn build(target: &str, folder: &Path, outputs: &str) -> Result<PathBuf, String> {
    let name = binary(target);
    let hashes = hashes_of_builds(outputs)?;
    let hash = hashes
        .get(&name)
        .ok_or_else(|| format!("{target:?} is not a target of a release"))?;
    let path = folder.join(&name);
    if sha256(&read(&path)?) != *hash {
        return Err(format!("{name} is not the file that its job made"));
    }
    Ok(path)
}

pub(crate) fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
}

/// Lets everyone read a file and its owner write it, and everyone run it when it is a program.
#[cfg(unix)]
pub(crate) fn permit(file: &Path, program: bool) -> std::io::Result<()> {
    let mode = if program { 0o755 } else { 0o644 };
    let permissions = <fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(mode);
    fs::set_permissions(file, permissions)
}

/// Windows runs every program that a person may read.
#[cfg(not(unix))]
pub(crate) fn permit(file: &Path, _program: bool) -> std::io::Result<()> {
    fs::metadata(file).map(|_| ())
}

/// The SHA-256 of `bytes`, in small hexadecimal digits.
pub(crate) fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            // Writing to a string never fails.
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

#[cfg(test)]
mod tests {
    use expect_test::expect_file;
    use serde_json::json;

    use super::*;
    use crate::testing::Folder;

    /// The tests of the VS Code extension read this file: it asks for a release's files by these names.
    /// To write it again, run the test with `UPDATE_EXPECT=1`.
    #[test]
    fn the_names_for_a_checker_are_up_to_date() {
        let version = "1.2.0";
        let files: Vec<_> = TARGETS
            .iter()
            .map(|target| {
                json!({
                    "target": target,
                    "binary": binary(target),
                    "signature": signature(target),
                    "archive": archive(version, target),
                })
            })
            .collect();
        let text = serde_json::to_string_pretty(&json!({"version": version, "files": files}));
        expect_file!["../names.json"].assert_eq(&format!("{}\n", text.unwrap()));
    }

    /// The packaging script names the file by the manifest.
    #[test]
    fn the_name_of_the_package_is_the_one_of_the_manifest() {
        let manifest = include_str!("../../../../editors/vscode/package.json");
        let manifest: serde_json::Value = serde_json::from_str(manifest).unwrap();
        let name = manifest.get("name").and_then(serde_json::Value::as_str);
        assert_eq!(
            Some(package("1.2.0")),
            name.map(|name| format!("{name}-1.2.0.vsix"))
        );
    }

    #[test]
    fn only_the_files_that_the_jobs_made_are_taken() {
        let folder = Folder::new();
        let mut hashes = serde_json::Map::new();
        for (output, name) in of_builds() {
            folder.file(&name, &name);
            hashes.insert(output, json!(sha256(name.as_bytes())));
        }
        let check = |hashes: &serde_json::Map<_, _>| {
            check_builds(
                folder.path(),
                &serde_json::Value::Object(hashes.clone()).to_string(),
            )
        };
        assert_eq!(check(&hashes), Ok(()));
        for (output, name) in of_builds() {
            let mut without = hashes.clone();
            without.remove(&output);
            assert!(
                check(&without)
                    .unwrap_err()
                    .contains("no job gave the hash")
            );
            // A job of the matrix that gave nothing.
            without.insert(output, json!(""));
            assert!(check(&without).unwrap_err().contains("is not the file"));
            folder.file(&name, "another");
            assert!(check(&hashes).unwrap_err().contains("is not the file"));
            folder.remove(&name);
            assert!(check(&hashes).unwrap_err().contains("cannot read"));
            folder.file(&name, &name);
        }
        folder.file("ferr-another", "");
        assert!(
            check(&hashes)
                .unwrap_err()
                .contains("ferr-another is not a file")
        );
        assert!(check_builds(folder.path(), "").is_err());
    }

    #[test]
    fn the_targets_are_the_ones_of_the_signing_tool() {
        assert_eq!(TARGETS, ferrocup_tool_sign::TARGETS);
    }

    #[test]
    fn only_the_binary_of_a_windows_target_has_an_ending() {
        for target in TARGETS {
            let windows = target.contains("windows");
            let name = format!("ferr-{target}{}", if windows { ".exe" } else { "" });
            assert_eq!(binary(target), name);
        }
    }

    /// The hash of `abc`, from FIPS 180-2, appendix B.1.
    #[test]
    fn a_hash_is_sha_256() {
        assert_eq!(
            sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
