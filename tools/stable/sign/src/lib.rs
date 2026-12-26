//! Makes Ferrocup's release keys, and signs each build of a release.
//!
//! A tool that downloads a build of `ferr` checks its signature before it runs it. This is the other
//! half. The signature is ECDSA on P-384 with SHA-384, in DER, over the line `ferr <version> <target>`,
//! a line feed, and the bytes of the build. The line keeps a build from passing as one of another
//! version or another target, so [`sign`] refuses a version or a target that no release has. The
//! design document is `docs/design/release.md`, "The signing tool".
//!
//! No error here holds any part of a key, because an error ends up in the log of a release.

use std::fmt;

use p384::ecdsa::signature::{Signer as _, Verifier as _};
use p384::ecdsa::{DerSignature, SigningKey, VerifyingKey};
use p384::elliptic_curve::Generate as _;
use p384::elliptic_curve::zeroize::Zeroizing;
use p384::pkcs8::{DecodePrivateKey as _, EncodePrivateKey as _, EncodePublicKey as _, LineEnding};

/// The targets that a release has a build for, by the names Rust has for them.
pub const TARGETS: [&str; 8] = [
    "aarch64-apple-darwin",
    "aarch64-pc-windows-msvc",
    "aarch64-unknown-linux-gnu",
    "aarch64-unknown-linux-musl",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl",
];

/// Why no key was made, or why a build was not signed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignError {
    /// The version is not three numbers.
    Version,
    /// The target is not one of [`TARGETS`].
    Target,
    /// The binary has no bytes.
    EmptyBinary,
    /// The text is not a P-384 private key in the form that `keygen` writes.
    PrivateKey,
    /// The system gave no random numbers.
    Random,
    /// The new key could not be written in its form.
    Encode,
    /// Signing failed, or the signature did not check against the key's public half.
    Signature,
}

impl fmt::Display for SignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // What was given is not shown: with its arguments in the wrong places, it could be a key.
            Self::Version => f.write_str(
                "the version is not three numbers without a leading zero, such as `1.2.0`",
            ),
            Self::Target => write!(
                f,
                "the target is not one of a release. The targets are {}",
                TARGETS.join(", ")
            ),
            Self::EmptyBinary => f.write_str("the binary is empty"),
            Self::PrivateKey => f.write_str(
                "the private key is not a P-384 key in PKCS#8 and PEM, as `keygen` writes it",
            ),
            Self::Random => f.write_str("the system gave no random numbers to make a key from"),
            Self::Encode => f.write_str("the new key could not be written in its form"),
            Self::Signature => f.write_str("the signature could not be made, or did not check"),
        }
    }
}

impl std::error::Error for SignError {}

/// A new key pair, each half in PEM.
///
/// It has no `Debug`, so that the private half is never printed by accident.
pub struct KeyPair {
    /// The private key, as PKCS#8. Its memory is cleared when it is dropped.
    pub private: Zeroizing<String>,
    /// The public key, as X.509 `SubjectPublicKeyInfo`, which the runtime of an editor reads.
    pub public: String,
}

/// Makes a key pair from the system's random numbers.
///
/// # Errors
///
/// The system gives no random numbers, or the new key can't be written in its form.
pub fn generate() -> Result<KeyPair, SignError> {
    let key = SigningKey::try_generate().map_err(|_| SignError::Random)?;
    let private = key
        .to_pkcs8_pem(LineEnding::LF)
        .map_err(|_| SignError::Encode)?;
    let public = key
        .verifying_key()
        .to_public_key_pem(LineEnding::LF)
        .map_err(|_| SignError::Encode)?;
    Ok(KeyPair { private, public })
}

/// Signs `binary` as Ferrocup `version` for `target`, and gives the signature in DER.
///
/// The number that a signature needs is chosen as RFC 6979, section 3.2, says. So the same key and
/// input always give the same bytes.
///
/// # Errors
///
/// The version, the target, the binary or the key can't be used, or the signature did not check.
pub fn sign(
    private_key_pem: &str,
    version: &str,
    target: &str,
    binary: &[u8],
) -> Result<Vec<u8>, SignError> {
    if !is_version(version) {
        return Err(SignError::Version);
    }
    if !TARGETS.contains(&target) {
        return Err(SignError::Target);
    }
    if binary.is_empty() {
        return Err(SignError::EmptyBinary);
    }
    let key =
        SigningKey::from_pkcs8_pem(private_key_pem.trim()).map_err(|_| SignError::PrivateKey)?;
    let message = signed_message(version, target, binary);
    let signature: DerSignature = key.try_sign(&message).map_err(|_| SignError::Signature)?;
    checked(key.verifying_key(), &message, &signature)
}

/// The bytes of a signature that is one of `message`. A fault while signing can give the key away, so
/// no signature leaves [`sign`] without this check.
fn checked(
    key: &VerifyingKey,
    message: &[u8],
    signature: &DerSignature,
) -> Result<Vec<u8>, SignError> {
    key.verify(message, signature)
        .map_err(|_| SignError::Signature)?;
    Ok(signature.as_bytes().to_vec())
}

/// The bytes a signature is over.
fn signed_message(version: &str, target: &str, binary: &[u8]) -> Vec<u8> {
    let mut message = format!("ferr {version} {target}\n").into_bytes();
    message.extend_from_slice(binary);
    message
}

/// Whether `text` is three decimal numbers with no leading zero, such as `1.2.0`.
fn is_version(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|part| {
            !part.is_empty()
                && part.bytes().all(|b| b.is_ascii_digit())
                && (*part == "0" || !part.starts_with('0'))
        })
}

#[cfg(test)]
mod tests {
    use expect_test::expect_file;
    use p384::ecdsa::Signature;

    use super::*;

    const TARGET: &str = "x86_64-unknown-linux-musl";

    fn bytes(hex: &str) -> Vec<u8> {
        let digits: Vec<_> = hex
            .chars()
            .map(|digit| digit.to_digit(16).unwrap())
            .collect();
        let (pairs, _) = digits.as_chunks::<2>();
        pairs
            .iter()
            .map(|pair| u8::try_from(pair[0] * 16 + pair[1]).unwrap())
            .collect()
    }

    fn hex(bytes: &[u8]) -> String {
        bytes
            .iter()
            .fold(String::new(), |hex, byte| format!("{hex}{byte:02x}"))
    }

    /// The example key that RFC 6979, appendix A.2.6, publishes. It is for tests alone.
    fn example_key() -> SigningKey {
        SigningKey::from_slice(&bytes(
            "6B9D3DAD2E1B8C1C05B19875B6659F4DE23C3B667BF297BA9AA47740787137D8\
             96D5724E4C70A825F872C9EA60D2EDF5",
        ))
        .unwrap()
    }

    /// The signatures with SHA-384 are the ones of the same appendix.
    #[test]
    fn signatures_are_the_ones_rfc_6979_gives() {
        let key = example_key();
        for (message, r, s) in [
            (
                "sample",
                "94EDBB92A5ECB8AAD4736E56C691916B3F88140666CE9FA73D64C4EA95AD133C\
                 81A648152E44ACF96E36DD1E80FABE46",
                "99EF4AEB15F178CEA1FE40DB2603138F130E740A19624526203B6351D0A3A94F\
                 A329C145786E679E7B82C71A38628AC8",
            ),
            (
                "test",
                "8203B63D3C853E8D77227FB377BCF7B7B772E97892A80F36AB775D509D7A5FEB\
                 0542A7F0812998DA8F1DD3CA3CF023DB",
                "DDD0760448D42D8A43AF45AF836FCE4DE8BE06B485E9B61B827C2F13173923E0\
                 6A739F040649A667BF3B828246BAA5A5",
            ),
        ] {
            let signature: Signature = key.sign(message.as_bytes());
            assert_eq!(
                signature.to_bytes()[..],
                bytes(&format!("{r}{s}")),
                "{message}"
            );
        }
    }

    #[test]
    fn the_signed_bytes_are_the_line_then_the_binary() {
        assert_eq!(
            signed_message("1.2.0", "aarch64-apple-darwin", &[0, 0xff]),
            b"ferr 1.2.0 aarch64-apple-darwin\n\x00\xff"
        );
    }

    #[test]
    fn one_input_always_gives_one_signature() {
        let pair = generate().unwrap();
        let first = sign(&pair.private, "1.2.0", TARGET, b"binary").unwrap();
        let again = sign(&pair.private, "1.2.0", TARGET, b"binary").unwrap();
        assert_eq!(again, first);
        let other = sign(&pair.private, "1.2.1", TARGET, b"binary").unwrap();
        assert_ne!(other, first);
        // A secret pasted without its last line feed, or with more of them, is the same key.
        for pasted in [
            pair.private.trim().to_owned(),
            format!("\n{}\n\n", *pair.private),
        ] {
            assert_eq!(sign(&pasted, "1.2.0", TARGET, b"binary").unwrap(), first);
        }
    }

    #[test]
    fn a_signature_that_does_not_check_goes_nowhere() {
        let key = example_key();
        let signature: DerSignature = key.sign(b"sample");
        let checked = |message| checked(key.verifying_key(), message, &signature);
        assert_eq!(checked(b"sample"), Ok(signature.as_bytes().to_vec()));
        assert_eq!(checked(b"test"), Err(SignError::Signature));
    }

    #[test]
    fn every_key_pair_is_new() {
        assert_ne!(generate().unwrap().public, generate().unwrap().public);
    }

    #[test]
    fn only_three_plain_numbers_are_a_version() {
        for good in ["0.1.0", "1.2.0", "10.20.30"] {
            assert!(is_version(good), "{good}");
        }
        for bad in [
            "",
            "1.2",
            "1.2.3.4",
            "v1.2.0",
            "1.2.0 ",
            "1.02.0",
            "1.2.0-rc1",
            "1..0",
            "1.2.0\n",
            "+1.2.0",
        ] {
            assert!(!is_version(bad), "{bad:?}");
        }
    }

    #[test]
    fn what_no_release_has_is_refused() {
        let pair = generate().unwrap();
        let key = pair.private.as_str();
        assert_eq!(
            sign(key, "v1.2.0", TARGET, b"binary"),
            Err(SignError::Version)
        );
        assert_eq!(
            sign(key, "1.2.0", "x86_64-linux", b"binary"),
            Err(SignError::Target)
        );
        assert_eq!(sign(key, "1.2.0", TARGET, b""), Err(SignError::EmptyBinary));
        let cut_off = key.replace("-----END PRIVATE KEY-----", "");
        for not_a_key in ["", "key", &pair.public, &cut_off] {
            assert_eq!(
                sign(not_a_key, "1.2.0", TARGET, b"binary"),
                Err(SignError::PrivateKey)
            );
        }
    }

    /// A checker's tests read this file: one signature for each target, by the example key. To write
    /// it again, run the test with `UPDATE_EXPECT=1`.
    #[test]
    fn the_vectors_for_a_checker_are_up_to_date() {
        let key = example_key();
        let private = key.to_pkcs8_pem(LineEnding::LF).unwrap();
        let public = key.verifying_key().to_public_key_pem(LineEnding::LF);
        let mut cases = Vec::new();
        for (number, target) in (0_u8..).zip(TARGETS) {
            // Bytes that are not text, and among them a line feed.
            let binary = [0x7F, b'\n', 0xFF, 0, number];
            let version = format!("1.{number}.20");
            let signature = sign(&private, &version, target, &binary).unwrap();
            cases.push(format!(
                "    {{\n      \"version\": \"{version}\",\n      \"target\": \"{target}\",\n      \
                 \"binary\": \"{}\",\n      \"signature\": \"{}\"\n    }}",
                hex(&binary),
                hex(&signature)
            ));
        }
        let text = format!(
            "{{\n  \"publicKey\": \"{}\",\n  \"cases\": [\n{}\n  ]\n}}\n",
            public.unwrap().replace('\n', "\\n"),
            cases.join(",\n")
        );
        expect_file!["../vectors.json"].assert_eq(&text);
    }
}
