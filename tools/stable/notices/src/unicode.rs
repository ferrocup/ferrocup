//! Unicode's data, which is not a crate: the tables of the characters of a Java name are made from
//! it.

use std::fs;
use std::path::Path;

use crate::list::{Entry, text};

/// The text that the data files came under, in their folder.
const LICENSE: &str = "license.txt";

/// The entry of Unicode's data files. `data` has a folder for each version of Unicode, and the
/// license beside them.
pub(crate) fn entry(data: &Path) -> Result<Entry, String> {
    let failed = |error| format!("cannot read {}: {error}", data.display());
    let mut versions = Vec::new();
    for entry in fs::read_dir(data).map_err(failed)? {
        let name = entry.map_err(failed)?.file_name();
        let name = name.to_string_lossy();
        // A system may leave a hidden file of its own.
        if name == LICENSE || name.starts_with('.') {
            continue;
        }
        let version: Option<Vec<u32>> = name.split('.').map(|part| part.parse().ok()).collect();
        let version = version
            .filter(|parts| parts.len() == 3)
            .ok_or_else(|| format!("{}: `{name}` is not a Unicode version", data.display()))?;
        versions.push((version, name.into_owned()));
    }
    versions.sort();
    let versions: Vec<_> = versions.into_iter().map(|(_, name)| name).collect();
    if versions.is_empty() {
        return Err(format!("{} holds no version of Unicode", data.display()));
    }
    let license = fs::read_to_string(data.join(LICENSE)).map_err(failed)?;
    if license.trim().is_empty() {
        return Err(format!("{}/{LICENSE} is empty", data.display()));
    }
    Ok(Entry {
        name: format!("Unicode Character Database {}", versions.join(", ")),
        license: "Unicode-3.0".to_owned(),
        texts: vec![(LICENSE.to_owned(), text(&license))],
    })
}

#[cfg(test)]
mod tests {
    use std::{env, process};

    use super::*;

    #[test]
    fn the_entry_names_each_version_in_order_and_holds_the_license() {
        let data = env::temp_dir().join(format!("ferrocup-notices-{}-unicode", process::id()));
        for version in ["9.0.0", "10.0.0"] {
            fs::create_dir_all(data.join(version)).unwrap();
        }
        assert!(entry(&data).is_err());
        fs::write(data.join(LICENSE), "text\r\n").unwrap();
        let read = entry(&data).unwrap();
        assert_eq!(read.name, "Unicode Character Database 9.0.0, 10.0.0");
        assert_eq!(read.texts, [(LICENSE.to_owned(), "text\n".to_owned())]);
        fs::create_dir(data.join("latest")).unwrap();
        assert!(
            entry(&data)
                .unwrap_err()
                .contains("`latest` is not a Unicode version")
        );
        // A folder left behind is in the place for temporary files.
        let _ = fs::remove_dir_all(&data);
    }
}
