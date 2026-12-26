//! The cases: each an input written for Ferrocup, with what the reference formatter gives for it.
//!
//! A case is a file `<name>.java` in a folder of cases. Beside it is `<name>.reference.java`, unless
//! the formatter refuses the input or has no flag for an option of the folder's `ferrocup.toml`.
//! `<name>.expected.java` is what Ferrocup gives where that is something else. It is Ferrocup's test
//! that reads it.

use std::collections::BTreeMap;
use std::path::Path;
use std::{fs, io};

use crate::folder::{flags, settings};

/// One case.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Case {
    pub(crate) input: String,
    pub(crate) reference: Option<String>,
}

/// The cases of a folder, which are run together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Folder {
    /// The flags that the formatter is run with.
    pub(crate) flags: Vec<String>,
    /// The cases in the order of their names. A name is `<folder>/<name>`.
    pub(crate) cases: BTreeMap<String, Case>,
}

/// The file that is a case's input or its reference file, from the folder of the cases.
pub(crate) fn file(name: &str, is_reference: bool) -> String {
    let ending = if is_reference { ".reference" } else { "" };
    format!("{name}{ending}.java")
}

/// The folders of cases that the formatter can be run on, in the order of their names, and the names
/// of those that it cannot, because it has no flag for an option.
///
/// A file that is no part of a case is an error, so that none is passed over.
pub(crate) fn read(folder: &Path) -> Result<(Vec<Folder>, Vec<String>), String> {
    let (mut folders, mut left_out) = (Vec::new(), Vec::new());
    for name in names(folder)? {
        let (options, cases) = read_folder(folder, &name)?;
        let in_file = |error| format!("{name}/{OPTIONS}: {error}");
        if let Some(flags) = flags(&settings(&options).map_err(in_file)?) {
            folders.push(Folder { flags, cases });
        } else if let Some((case, _)) = cases.iter().find(|(_, case)| case.reference.is_some()) {
            return Err(format!(
                "{} is for options that the formatter does not have",
                file(case, true)
            ));
        } else {
            left_out.push(name);
        }
    }
    if folders.is_empty() {
        return Err("there is no case".to_owned());
    }
    Ok((folders, left_out))
}

/// The file with the options of a folder.
const OPTIONS: &str = "ferrocup.toml";

/// The text of a folder's options, and its cases.
fn read_folder(root: &Path, folder: &str) -> Result<(String, BTreeMap<String, Case>), String> {
    let mut options = None;
    let mut inputs = BTreeMap::new();
    let mut references = BTreeMap::new();
    let mut expected = BTreeMap::new();
    for file in names(&root.join(folder))? {
        let path = format!("{folder}/{file}");
        let text = fs::read_to_string(root.join(&path))
            .map_err(|error| format!("cannot read {path}: {error}"))?;
        if file == OPTIONS {
            options = Some(text);
            continue;
        }
        let stem = file
            .strip_suffix(".java")
            .ok_or_else(|| format!("{path} is not a Java file"))?;
        let (stem, files) = if let Some(stem) = stem.strip_suffix(".reference") {
            (stem, &mut references)
        } else if let Some(stem) = stem.strip_suffix(".expected") {
            (stem, &mut expected)
        } else {
            (stem, &mut inputs)
        };
        let is_name = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
        if stem.is_empty() || !stem.bytes().all(is_name) {
            return Err(format!(
                "{path}: a case is named with lowercase letters, digits and hyphens"
            ));
        }
        files.insert(format!("{folder}/{stem}"), text);
    }
    if let Some(name) = references
        .keys()
        .chain(expected.keys())
        .find(|&name| !inputs.contains_key(name))
    {
        return Err(format!("{name}.java is not there, and a file beside it is"));
    }
    let options = options.ok_or_else(|| format!("{folder} has no {OPTIONS}"))?;
    if inputs.is_empty() {
        return Err(format!("{folder} has no case"));
    }
    let cases = inputs
        .into_iter()
        .map(|(name, input)| {
            let reference = references.remove(&name);
            (name, Case { input, reference })
        })
        .collect();
    Ok((options, cases))
}

/// The names in a folder in order, without the files that a system leaves there, which start with a dot.
fn names(folder: &Path) -> Result<Vec<String>, String> {
    let names = || -> io::Result<Vec<String>> {
        let mut names = fs::read_dir(folder)?
            .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
            .filter(|name| !matches!(name, Ok(name) if name.starts_with('.')))
            .collect::<io::Result<Vec<_>>>()?;
        names.sort();
        Ok(names)
    };
    names().map_err(|error| format!("cannot read {}: {error}", folder.display()))
}

#[cfg(test)]
mod tests {
    use std::{env, process};

    use super::*;

    /// What `read` gives for a folder with these files.
    fn read_files(
        name: &str,
        files: &[(&str, &str)],
    ) -> Result<(Vec<Folder>, Vec<String>), String> {
        let folder = env::temp_dir().join(format!("ferrocup-cases-{}-{name}", process::id()));
        fs::create_dir(&folder).unwrap();
        for (file, text) in files {
            let path = folder.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let cases = read(&folder);
        fs::remove_dir_all(&folder).unwrap();
        cases
    }

    const PLAIN: &str = "java-version = 27";
    const CR: &str = "java-version = 27\n[formatter]\nline-ending = \"cr\"";

    #[test]
    fn a_case_is_an_input_and_perhaps_a_reference_file() {
        let files = [
            ("b/ferrocup.toml", PLAIN),
            ("b/x.java", "1"),
            ("b/x.expected.java", "2"),
            ("a/ferrocup.toml", PLAIN),
            ("a/y-1.java", "3"),
            ("a/y-1.reference.java", "4"),
            ("a/.z", "5"),
            // The formatter has no flag for its options.
            ("c/ferrocup.toml", CR),
            ("c/x.java", "6"),
            ("c/x.expected.java", "7"),
        ];
        let folder = |name: &str, input: &str, reference: Option<&str>| {
            let case = Case {
                input: input.to_owned(),
                reference: reference.map(str::to_owned),
            };
            Folder {
                flags: vec!["--max-line-length=100".to_owned()],
                cases: BTreeMap::from([(name.to_owned(), case)]),
            }
        };
        let folders = vec![folder("a/y-1", "3", Some("4")), folder("b/x", "1", None)];
        let left_out = vec!["c".to_owned()];
        assert_eq!(read_files("good", &files).unwrap(), (folders, left_out));
    }

    #[test]
    fn a_file_that_is_no_part_of_a_case_is_an_error() {
        for (name, options, file, error) in [
            ("text", PLAIN, "a/x.txt", "a/x.txt is not a Java file"),
            (
                "alone",
                PLAIN,
                "a/x.reference.java",
                "a/x.java is not there, and a file beside it is",
            ),
            (
                "expected",
                PLAIN,
                "a/x.expected.java",
                "a/x.java is not there, and a file beside it is",
            ),
            (
                "name",
                PLAIN,
                "a/x.other.java",
                "a/x.other.java: a case is named with lowercase letters, digits and hyphens",
            ),
            (
                "no-flag",
                CR,
                "a/y.reference.java",
                "a/y.reference.java is for options that the formatter does not have",
            ),
            ("options", PLAIN, "b/x.java", "b has no ferrocup.toml"),
        ] {
            let files = [("a/ferrocup.toml", options), ("a/y.java", ""), (file, "")];
            assert_eq!(read_files(name, &files).unwrap_err(), error);
        }
        assert_eq!(read_files("none", &[]).unwrap_err(), "there is no case");
        let files = [("a/ferrocup.toml", PLAIN)];
        assert_eq!(read_files("empty", &files).unwrap_err(), "a has no case");
    }
}
