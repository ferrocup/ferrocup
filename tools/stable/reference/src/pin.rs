//! The committed file that pins the reference formatter.

/// What `pin.txt` says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pin {
    /// The version, such as `2.0.0`.
    pub(crate) version: String,
    /// Where its file is downloaded from.
    pub(crate) address: String,
    /// The SHA-256 of the file, in lowercase hexadecimal digits.
    pub(crate) sha256: String,
    /// The Java version of the JDK that it is run on.
    pub(crate) java: u32,
}

/// Reads the text of the file: a line for each field, its name and then its value. An empty line and
/// a line that starts with `#` say nothing.
pub(crate) fn read(text: &str) -> Result<Pin, String> {
    let mut fields = [
        ("version", None),
        ("address", None),
        ("sha256", None),
        ("java", None),
    ];
    for (index, line) in text.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let number = index + 1;
        let (name, value) = line
            .split_once(' ')
            .ok_or_else(|| format!("line {number} is not a name and a value"))?;
        let (_, field) = fields
            .iter_mut()
            .find(|(known, _)| *known == name)
            .ok_or_else(|| format!("line {number}: `{name}` is not a field"))?;
        if field.replace(value).is_some() {
            return Err(format!("line {number}: `{name}` is there twice"));
        }
    }
    let [version, address, sha256, java] =
        fields.map(|(name, value)| value.ok_or_else(|| format!("there is no `{name}`")));
    let (version, address, sha256, java) = (version?, address?, sha256?, java?);

    // The version is part of the name of a file.
    let is_version = !version.is_empty()
        && version
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()));
    if !is_version {
        return Err(format!("`{version}` is not a version, such as 2.0.0"));
    }
    if !address.starts_with("https://") {
        return Err(format!("`{address}` does not start with https://"));
    }
    let is_digit = |byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
    if sha256.len() != 64 || !sha256.bytes().all(is_digit) {
        return Err(format!(
            "`{sha256}` is not a SHA-256, 64 lowercase hexadecimal digits"
        ));
    }
    let java = java
        .parse()
        .map_err(|_| format!("`{java}` is not a Java version, such as 27"))?;
    Ok(Pin {
        version: version.to_owned(),
        address: address.to_owned(),
        sha256: sha256.to_owned(),
        java,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_committed_pin_is_read() {
        let pin = read(include_str!("../pin.txt")).unwrap();
        assert!(pin.address.contains(&format!("/v{}/", pin.version)));
    }

    #[test]
    fn a_wrong_pin_is_refused() {
        let hash = "0".repeat(64);
        let good =
            format!("# a\n\nversion 1.2\naddress https://a.test/b\nsha256 {hash}\njava 27\n");
        assert_eq!(read(&good).unwrap().version, "1.2");
        for (from, to, error) in [
            ("version 1.2", "version", "line 3 is not a name and a value"),
            ("version 1.2", "size 3", "line 3: `size` is not a field"),
            ("version 1.2\n", "", "there is no `version`"),
            (
                "version 1.2",
                "version 1.2\nversion 1.2",
                "line 4: `version` is there twice",
            ),
            ("1.2", "../1", "`../1` is not a version, such as 2.0.0"),
            (
                "https:",
                "http:",
                "`http://a.test/b` does not start with https://",
            ),
            ("java 27", "java x", "`x` is not a Java version, such as 27"),
            (
                hash.as_str(),
                "ABC",
                "`ABC` is not a SHA-256, 64 lowercase hexadecimal digits",
            ),
        ] {
            assert_eq!(read(&good.replace(from, to)).unwrap_err(), error);
        }
    }
}
