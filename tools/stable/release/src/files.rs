//! The files of a release: their names and their hashes.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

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

pub(crate) fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))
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
    use super::*;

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
