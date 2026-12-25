//! The path of the file that a document's address names.
//!
//! An editor names a document by a URI. RFC 8089 describes the `file` scheme: section 2 its form,
//! and appendix E the forms for a Windows drive (E.2) and a network share (E.3). RFC 3986, section
//! 2.1, describes percent escapes.

use std::path::PathBuf;

/// The absolute path that `uri` names, or `None` when it names no file of this machine.
///
/// Only the `file` scheme gives a path. The path is worked out from the text alone: nothing is
/// looked up, and no link is followed.
pub fn file_path(uri: &str) -> Option<PathBuf> {
    let platform = if cfg!(windows) {
        Platform::Windows
    } else {
        Platform::Unix
    };
    path_on(platform, uri).map(PathBuf::from)
}

/// Whose paths an address is turned into. It is a value, so that a test covers both on any machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Platform {
    Unix,
    Windows,
}

fn path_on(platform: Platform, uri: &str) -> Option<String> {
    let (scheme, rest) = uri.split_once(':')?;
    if !scheme.eq_ignore_ascii_case("file") || rest.contains(['?', '#']) {
        return None;
    }
    // `file://host/path` has an authority, and `file:/path` has none.
    let (host, path) = match rest.strip_prefix("//") {
        Some(rest) => rest.split_at_checked(rest.find('/')?)?,
        None => ("", rest),
    };
    let (host, path) = (decode(host)?, decode(path)?);
    if !path.starts_with('/') || path.contains('\0') {
        return None;
    }
    let is_here = host.is_empty() || host.eq_ignore_ascii_case("localhost");
    match platform {
        Platform::Unix => is_here.then_some(path),
        Platform::Windows if is_here => drive_path(&path),
        Platform::Windows => share_path(&host, &path),
    }
}

/// The path on a drive: `/C:/x` is `C:\x`. Without a drive the path would depend on the current
/// one, and `C:x` would depend on the current folder of the drive.
fn drive_path(path: &str) -> Option<String> {
    let path = path.strip_prefix('/')?.replace('/', "\\");
    let mut characters = path.chars();
    let is_absolute = characters.next()?.is_ascii_alphabetic()
        && characters.next() == Some(':')
        && characters.next() == Some('\\');
    is_absolute.then_some(path)
}

/// The path on a network share: `/share/x` on `host` is `\\host\share\x`.
fn share_path(host: &str, path: &str) -> Option<String> {
    // `\\?\` and `\\.\` start a path that is no share: it can name a device.
    let is_name = !matches!(host, "." | "?") && !host.contains(['/', '\\', ':', '\0']);
    let path = path.replace('/', "\\");
    let has_share = path
        .strip_prefix('\\')
        .is_some_and(|path| !path.is_empty() && !path.starts_with('\\'));
    (is_name && has_share).then(|| format!(r"\\{host}{path}"))
}

/// `text` with each percent escape decoded, or `None` when one is broken or the result is not
/// UTF-8.
fn decode(text: &str) -> Option<String> {
    let mut decoded = Vec::with_capacity(text.len());
    let mut bytes = text.bytes();
    while let Some(byte) = bytes.next() {
        decoded.push(if byte == b'%' {
            hex_digit(bytes.next()?)? * 16 + hex_digit(bytes.next()?)?
        } else {
            byte
        });
    }
    String::from_utf8(decoded).ok()
}

fn hex_digit(byte: u8) -> Option<u8> {
    let digit = char::from(byte).to_digit(16)?;
    u8::try_from(digit).ok()
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::path::Path;

    use proptest::prelude::*;

    use super::{Platform, file_path, path_on};

    fn unix(uri: &str) -> Option<String> {
        path_on(Platform::Unix, uri)
    }

    fn windows(uri: &str) -> Option<String> {
        path_on(Platform::Windows, uri)
    }

    #[test]
    fn an_address_that_is_no_file_has_no_path() {
        for uri in [
            "",
            "file",
            "file:",
            "file://",
            "file://localhost",
            "file:C:/A.java",
            "file:A.java",
            "untitled:Untitled-1",
            "untitled:/C:/A.java",
            "vscode-notebook-cell:/C:/A.java",
            "http://localhost/C:/A.java",
            "/C:/A.java",
            "file:///C:/A.java?query",
            "file:///C:/A.java#part",
            "file:///C:/A.java?",
            "file:///C:/A.java#",
        ] {
            assert_eq!(unix(uri), None, "{uri}");
            assert_eq!(windows(uri), None, "{uri}");
        }
    }

    #[test]
    fn a_broken_escape_gives_no_path() {
        for end in ["%", "%2", "%zz", "%+1", "%é", "%FF", "%C3", "%00", "\0"] {
            let uri = format!("file:///C:/A{end}");
            assert_eq!(unix(&uri), None, "{uri}");
            assert_eq!(windows(&uri), None, "{uri}");
        }
        assert_eq!(windows("file://ho%st/share/A.java"), None);
    }

    #[test]
    fn a_unix_path_is_the_address_with_its_escapes_decoded() {
        for (uri, path) in [
            ("file:///home/a/A.java", "/home/a/A.java"),
            ("FILE:///home/a/A.java", "/home/a/A.java"),
            ("file://localhost/home/A.java", "/home/A.java"),
            ("file://LocalHost/home/A.java", "/home/A.java"),
            ("file:/home/A.java", "/home/A.java"),
            ("file:///my%20code/Caf%C3%A9.java", "/my code/Café.java"),
            ("file:///my%20code/Caf%c3%a9.java", "/my code/Café.java"),
            ("file:///Café.java", "/Café.java"),
            ("file:///a%23b%3Fc%2525.java", "/a#b?c%25.java"),
            // A drive means nothing here, and a backslash is part of a name.
            ("file:///c%3A/x%5Cy.java", r"/c:/x\y.java"),
            // Nothing is worked out of the path.
            ("file:///a/../b//C.java", "/a/../b//C.java"),
        ] {
            assert_eq!(unix(uri).as_deref(), Some(path), "{uri}");
        }
        assert_eq!(unix("file://server/share/A.java"), None);
    }

    #[test]
    fn a_windows_path_starts_with_a_drive_or_names_a_share() {
        for (uri, path) in [
            ("file:///C:/x/A.java", r"C:\x\A.java"),
            ("file:///c%3A/x/A.java", r"c:\x\A.java"),
            ("file:/C:/x/A.java", r"C:\x\A.java"),
            ("file://localhost/C:/x/A.java", r"C:\x\A.java"),
            (
                "file:///C:/my%20code/Caf%C3%A9.java",
                r"C:\my code\Café.java",
            ),
            ("file:///C:%5Cx%5CA.java", r"C:\x\A.java"),
            ("file://server/share/x/A.java", r"\\server\share\x\A.java"),
            ("file://s%C3%A9rver/share/A.java", r"\\sérver\share\A.java"),
        ] {
            assert_eq!(windows(uri).as_deref(), Some(path), "{uri}");
        }
        for uri in [
            // With no drive, or with one and no folder, the path would depend on where the server
            // was started.
            "file:///x/A.java",
            "file:///C:",
            "file:///C:A.java",
            "file:///CC:/A.java",
            "file:///é:/A.java",
            "file:////server/share/A.java",
            // Not the name of a machine, or no share.
            "file://%3F/C:/A.java",
            "file://./pipe/a",
            "file://a%5Cb/share/A.java",
            "file://a%2Fb/share/A.java",
            "file://server:80/share/A.java",
            "file://server/",
            "file://server//A.java",
        ] {
            assert_eq!(windows(uri), None, "{uri}");
        }
    }

    #[test]
    fn the_path_is_one_of_this_machine() {
        let path = file_path("file:///C:/x/A.java");
        let expected = if cfg!(windows) {
            r"C:\x\A.java"
        } else {
            "/C:/x/A.java"
        };
        assert_eq!(path.as_deref(), Some(Path::new(expected)));
        assert!(path.is_some_and(|path| path.is_absolute()));
    }

    /// Writes a path as an address, with every byte escaped that `keep` does not keep.
    fn encode(path: &str, keep: impl Fn(u8) -> bool) -> String {
        path.bytes().fold(String::new(), |mut uri, byte| {
            if keep(byte) {
                uri.push(char::from(byte));
            } else {
                write!(uri, "%{byte:02X}").unwrap();
            }
            uri
        })
    }

    fn name() -> impl Strategy<Value = String> {
        let character = prop_oneof![
            any::<char>(),
            prop::sample::select(vec!['%', '#', '?', ' ', '+', ':', 'é', '😀', '.']),
        ];
        prop::collection::vec(character, 1..8).prop_map(|characters| {
            let is_part = |c: &char| !matches!(c, '/' | '\\' | '\0');
            let name: String = characters.iter().filter(|c| is_part(c)).collect();
            name + "x"
        })
    }

    proptest! {
        #![proptest_config(ProptestConfig {
            failure_persistence: None,
            ..ProptestConfig::default()
        })]

        #[test]
        fn a_path_written_as_an_address_comes_back(
            names in prop::collection::vec(name(), 1..5),
            escape_all in any::<bool>(),
        ) {
            let keep = |byte: u8| {
                byte == b'/' || (!escape_all && (byte.is_ascii_alphanumeric() || b"-._~".contains(&byte)))
            };
            let path = format!("/{}", names.join("/"));
            let uri = format!("file://{}", encode(&path, keep));
            prop_assert_eq!(unix(&uri), Some(path));

            let path = format!(r"D:\{}", names.join(r"\"));
            let uri = format!("file:///{}", encode(&path.replace('\\', "/"), keep));
            prop_assert_eq!(windows(&uri), Some(path));

            let uri = format!("file://server/{}", encode(&names.join("/"), keep));
            prop_assert_eq!(windows(&uri), Some(format!(r"\\server\{}", names.join(r"\"))));
        }

        #[test]
        fn no_address_makes_it_panic(uri in any::<String>(), rest in any::<String>()) {
            for uri in [uri, format!("file:{rest}"), format!("file://{rest}")] {
                let _ = (unix(&uri), windows(&uri));
            }
        }
    }
}
