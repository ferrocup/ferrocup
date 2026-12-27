//! The files of a release, brought together, and the list of their checksums: the end of the Verify
//! stage.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::files::{self, TARGETS};
use crate::version;

/// The name of the list.
const SUMS: &str = "SHA256SUMS";

/// Copies every file of a release from `made` to `folder`, which must not be there, and writes the list
/// of their checksums beside them. `builds` is the outputs of the jobs that built, as a JSON object, and
/// `sums` is what `sha256sum` printed for the other files in the jobs that made them. It gives the line
/// that makes the hash of the list an output of a job.
pub(crate) fn release(
    version: &str,
    builds: &str,
    sums: &str,
    made: &Path,
    folder: &Path,
) -> Result<Vec<String>, String> {
    if !version::is_version(version) {
        return Err(format!("{version:?} is not three numbers"));
    }
    let mut hashes = files::hashes_of_builds(builds)?;
    for line in sums.lines().filter(|line| !line.is_empty()) {
        let (hash, name) = line
            .split_once("  ")
            .ok_or_else(|| format!("{line:?} is not a hash and a name"))?;
        if hashes.insert(name.to_owned(), hash.to_owned()).is_some() {
            return Err(format!("two jobs gave a hash for {name}"));
        }
    }
    let mut list = String::new();
    let mut contents = BTreeMap::new();
    for name in names(version) {
        let hash = hashes
            .get(&name)
            .ok_or_else(|| format!("no job gave a hash for {name}"))?;
        let bytes = files::read(&made.join(&name))?;
        if files::sha256(&bytes) != *hash {
            return Err(format!("{name} is not the file that its job made"));
        }
        let _ = writeln!(list, "{hash}  {name}");
        contents.insert(name, bytes);
    }
    let sums = format!("sha256={}", files::sha256(list.as_bytes()));
    contents.insert(SUMS.to_owned(), list.into_bytes());
    fs::create_dir(folder).map_err(|error| format!("cannot make {}: {error}", folder.display()))?;
    for (name, bytes) in contents {
        fs::write(folder.join(&name), bytes)
            .map_err(|error| format!("cannot write {name}: {error}"))?;
    }
    Ok(vec![sums])
}

/// The names of the files of a release but for the list of checksums, in order.
fn names(version: &str) -> Vec<String> {
    let mut names: Vec<String> = TARGETS
        .iter()
        .flat_map(|target| {
            [
                files::binary(target),
                files::signature(target),
                files::archive(version, target),
            ]
        })
        .collect();
    names.push(files::package(version));
    names.sort_unstable();
    names
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::testing::Folder;

    /// What the jobs made and said for a release.
    struct Made {
        folder: Folder,
        builds: serde_json::Map<String, serde_json::Value>,
        sums: String,
    }

    impl Made {
        fn new() -> Self {
            let folder = Folder::new();
            let mut builds = serde_json::Map::new();
            for (output, name) in files::of_builds() {
                folder.file(&name, &name);
                builds.insert(output, json!(files::sha256(name.as_bytes())));
            }
            let mut sums = String::from("\n");
            for name in names("1.2.0") {
                if !folder.path().join(&name).exists() {
                    folder.file(&name, &name);
                    let _ = writeln!(sums, "{}  {name}", files::sha256(name.as_bytes()));
                }
            }
            Self {
                folder,
                builds,
                sums,
            }
        }

        fn release(&self, folder: &Path) -> Result<Vec<String>, String> {
            let builds = serde_json::Value::Object(self.builds.clone()).to_string();
            release("1.2.0", &builds, &self.sums, self.folder.path(), folder)
        }

        fn refused(&self) -> String {
            let out = Folder::new();
            let folder = out.path().join("release");
            let error = self.release(&folder).unwrap_err();
            assert!(!folder.exists());
            error
        }
    }

    #[test]
    fn a_release_is_its_files_and_the_list_of_their_checksums() {
        let made = Made::new();
        // One that a job hands on and that is no file of a release.
        made.folder.file("another", "");
        let out = Folder::new();
        let folder = out.path().join("release");
        let output = made.release(&folder).unwrap();
        let list = fs::read_to_string(folder.join(SUMS)).unwrap();
        assert_eq!(
            output,
            [format!("sha256={}", files::sha256(list.as_bytes()))]
        );
        let mut listed = Vec::new();
        for line in list.lines() {
            let (hash, name) = line.split_once("  ").unwrap();
            assert_eq!(files::sha256(&fs::read(folder.join(name)).unwrap()), hash);
            listed.push(name.to_owned());
        }
        assert_eq!(listed, names("1.2.0"));
        assert_eq!(listed.len(), 3 * TARGETS.len() + 1);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), listed.len() + 1);
        assert!(made.release(&folder).is_err());
    }

    #[test]
    fn a_file_that_is_missing_or_not_the_one_made_is_refused() {
        let made = Made::new();
        for name in names("1.2.0") {
            made.folder.file(&name, "another");
            assert_eq!(
                made.refused(),
                format!("{name} is not the file that its job made")
            );
            made.folder.remove(&name);
            assert!(made.refused().contains("cannot read"));
            made.folder.file(&name, &name);
        }
    }

    #[test]
    fn a_hash_that_is_missing_or_there_twice_is_refused() {
        let mut made = Made::new();
        let sums = made.sums.clone();
        let line = sums.lines().nth(1).unwrap();
        made.sums = sums.replace(line, "");
        assert!(made.refused().contains("no job gave a hash for"));
        made.sums = format!("{sums}{line}\n");
        assert!(made.refused().contains("two jobs gave a hash for"));
        made.sums = format!("{sums}{}  {}\n", "0".repeat(64), files::binary(TARGETS[0]));
        assert!(made.refused().contains("two jobs gave a hash for"));
        made.sums = format!("{sums}hash name\n");
        assert!(made.refused().contains("is not a hash and a name"));
        made.sums = sums;
        made.builds.remove(&format!("sha256-{}", TARGETS[0]));
        assert!(made.refused().contains("no job gave the hash"));
    }
}
