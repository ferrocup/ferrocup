//! The cases: each an input written for Ferrocup, with what the reference formatter gives for it.
//!
//! A case is a file `<name>.java` in a folder for its area. Beside it is `<name>.reference.java`,
//! unless the formatter refuses the input.

use std::collections::BTreeMap;
use std::path::Path;
use std::{fs, io};

/// One case.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Case {
    pub(crate) input: String,
    pub(crate) reference: Option<String>,
}

/// The file that is a case's input or its reference file, from the folder of the cases.
pub(crate) fn file(name: &str, is_reference: bool) -> String {
    let ending = if is_reference { ".reference" } else { "" };
    format!("{name}{ending}.java")
}

/// The cases of every area, in the order of their names. A name is `<area>/<name>`.
///
/// A file that is no part of a case is an error, so that none is passed over.
pub(crate) fn read(folder: &Path) -> Result<BTreeMap<String, Case>, String> {
    let mut inputs = BTreeMap::new();
    let mut references = BTreeMap::new();
    for area in names(folder)? {
        for file in names(&folder.join(&area))? {
            let path = format!("{area}/{file}");
            let text = fs::read_to_string(folder.join(&path))
                .map_err(|error| format!("cannot read {path}: {error}"))?;
            let stem = file
                .strip_suffix(".java")
                .ok_or_else(|| format!("{path} is not a Java file"))?;
            let (stem, files) = match stem.strip_suffix(".reference") {
                Some(stem) => (stem, &mut references),
                None => (stem, &mut inputs),
            };
            let is_name =
                |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
            if stem.is_empty() || !stem.bytes().all(is_name) {
                return Err(format!(
                    "{path}: a case is named with lowercase letters, digits and hyphens"
                ));
            }
            files.insert(format!("{area}/{stem}"), text);
        }
    }
    let mut cases = BTreeMap::new();
    for (name, input) in inputs {
        let reference = references.remove(&name);
        cases.insert(name, Case { input, reference });
    }
    if let Some((name, _)) = references.first_key_value() {
        return Err(format!("{} has no input beside it", file(name, true)));
    }
    if cases.is_empty() {
        return Err("there is no case".to_owned());
    }
    Ok(cases)
}

/// The names in a folder, without the files that a system leaves there, which start with a dot.
fn names(folder: &Path) -> Result<Vec<String>, String> {
    let names = || -> io::Result<Vec<String>> {
        fs::read_dir(folder)?
            .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
            .filter(|name| !matches!(name, Ok(name) if name.starts_with('.')))
            .collect()
    };
    names().map_err(|error| format!("cannot read {}: {error}", folder.display()))
}

#[cfg(test)]
mod tests {
    use std::{env, process};

    use super::*;

    /// What `read` gives for a folder with these files, each with its path as its text.
    fn read_files(name: &str, files: &[&str]) -> Result<BTreeMap<String, Case>, String> {
        let folder = env::temp_dir().join(format!("ferrocup-cases-{}-{name}", process::id()));
        fs::create_dir(&folder).unwrap();
        for file in files {
            let path = folder.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, file).unwrap();
        }
        let cases = read(&folder);
        fs::remove_dir_all(&folder).unwrap();
        cases
    }

    #[test]
    fn a_case_is_an_input_and_perhaps_a_reference_file() {
        let files = ["b/x.java", "a/y-1.java", "a/y-1.reference.java", "a/.z"];
        let cases = read_files("good", &files).unwrap();
        let case = |input: &str, reference: Option<&str>| Case {
            input: input.to_owned(),
            reference: reference.map(str::to_owned),
        };
        let expected = [
            (
                "a/y-1".to_owned(),
                case("a/y-1.java", Some("a/y-1.reference.java")),
            ),
            ("b/x".to_owned(), case("b/x.java", None)),
        ];
        assert_eq!(cases, BTreeMap::from(expected));
    }

    #[test]
    fn a_file_that_is_no_part_of_a_case_is_an_error() {
        for (name, file, error) in [
            ("text", "a/x.txt", "a/x.txt is not a Java file"),
            (
                "alone",
                "a/x.reference.java",
                "a/x.reference.java has no input beside it",
            ),
            (
                "name",
                "a/x.other.java",
                "a/x.other.java: a case is named with lowercase letters, digits and hyphens",
            ),
        ] {
            assert_eq!(read_files(name, &["b/y.java", file]).unwrap_err(), error);
        }
        assert_eq!(read_files("none", &[]).unwrap_err(), "there is no case");
    }
}
