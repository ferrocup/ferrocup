//! The crates of other projects that are built into what ships, and the license texts each ships.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path};

use serde_json::Value;

use crate::cargo;
use crate::list::{Entry, text};

/// How the name of a file with a license text starts, in any case.
const STARTS: [&str; 6] = [
    "license",
    "licence",
    "unlicense",
    "copying",
    "notice",
    "copyright",
];

/// The file in a folder of supplied texts that says where they came from.
const ORIGIN: &str = "origin.txt";

/// A crate's name and its version.
type Id = (String, String);

/// The entry of each crate that is built into `package`, one of Ferrocup's own, for `target`, in the
/// order of the list.
pub(crate) fn built_in(
    root: &Path,
    package: &str,
    target: &str,
    supplied: &Path,
) -> Result<Vec<Entry>, String> {
    // What is needed only to build or to test is not in the binary, and neither is a procedural
    // macro, whose code runs while Ferrocup is compiled.
    let tree = cargo::run(
        root,
        &[
            "tree",
            "--package",
            package,
            "--edges",
            "normal,no-proc-macro",
            "--target",
            target,
            "--prefix",
            "none",
            "--format",
            "{p}",
        ],
    )?;
    let metadata = cargo::run(
        root,
        &[
            "metadata",
            "--format-version",
            "1",
            "--filter-platform",
            target,
        ],
    )?;
    let metadata: Value =
        serde_json::from_str(&metadata).map_err(|error| format!("cargo metadata: {error}"))?;
    entries(&metadata, &in_tree(&tree)?, supplied)
}

/// The crates in what `cargo tree` prints. Each line is a name, a version with a `v` before it, and
/// sometimes more.
fn in_tree(tree: &str) -> Result<BTreeSet<Id>, String> {
    tree.lines()
        .filter(|line| !line.is_empty())
        .map(|line| {
            let mut words = line.split(' ');
            match (words.next(), words.next().and_then(|v| v.strip_prefix('v'))) {
                (Some(name), Some(version)) => Ok((name.to_owned(), version.to_owned())),
                _ => Err(format!("cargo tree: `{line}` does not name a crate")),
            }
        })
        .collect()
}

/// The entries of the crates that are `wanted`, from what `cargo metadata` gives.
fn entries(metadata: &Value, wanted: &BTreeSet<Id>, supplied: &Path) -> Result<Vec<Entry>, String> {
    let list = |key: &str| {
        metadata
            .get(key)
            .and_then(Value::as_array)
            .ok_or_else(|| format!("cargo metadata: no `{key}`"))
    };
    // Cargo makes a member of every crate that is reached by a path inside the root, so being a
    // member is not enough to be one of Ferrocup's own.
    let members = list("workspace_members")?;
    let own = metadata
        .get("workspace_root")
        .and_then(Value::as_str)
        .map(|root| Path::new(root).join("crates"))
        .ok_or("cargo metadata: no `workspace_root`")?;
    let mut missing = wanted.clone();
    let mut found = Vec::new();
    for package in list("packages")? {
        let field = |key: &str| {
            package
                .get(key)
                .and_then(Value::as_str)
                .ok_or_else(|| format!("cargo metadata: a package with no `{key}`"))
        };
        let id = (field("name")?.to_owned(), field("version")?.to_owned());
        if !wanted.contains(&id) {
            continue;
        }
        // Two crates can't share a name and a version here: only one would be listed.
        if !missing.remove(&id) {
            return Err(format!("two crates are {} {}", id.0, id.1));
        }
        let manifest = Path::new(field("manifest_path")?);
        if package.get("id").is_some_and(|id| members.contains(id)) && manifest.starts_with(&own) {
            continue;
        }
        let name = format!("{} {}", id.0, id.1);
        if package.get("source").is_none_or(Value::is_null) {
            return Err(format!(
                "{name} is built in from a path, and is not one of Ferrocup's own crates"
            ));
        }
        let folder = manifest
            .parent()
            .ok_or_else(|| format!("{name} has no folder"))?;
        let named = package.get("license_file").and_then(Value::as_str);
        let mut texts = texts(folder, named).map_err(|error| format!("{name}: {error}"))?;
        if texts.is_empty() {
            texts = supplied_texts(supplied, &id)?;
        }
        // They come on top, because one of them can be for a part of the crate only.
        texts.extend(deeper_texts(folder, named).map_err(|error| format!("{name}: {error}"))?);
        let license = package.get("license").and_then(Value::as_str);
        let license = license.unwrap_or("in the text below").to_owned();
        found.push((
            id,
            Entry {
                name,
                license,
                texts,
            },
        ));
    }
    if let Some((name, version)) = missing.first() {
        return Err(format!(
            "cargo tree lists {name} {version}, and cargo metadata does not"
        ));
    }
    found.sort_by(|(a, _), (b, _)| a.0.cmp(&b.0).then_with(|| by_version(&a.1, &b.1)));
    Ok(found.into_iter().map(|(_, entry)| entry).collect())
}

/// Orders versions by their numbers, so that 1.10.0 comes after 1.9.0. What is after the numbers
/// only has to have an order.
fn by_version(a: &str, b: &str) -> Ordering {
    let numbers = |version: &str| -> Vec<u64> {
        let end = version.find(['-', '+']).unwrap_or(version.len());
        let numbers = version.get(..end).unwrap_or_default();
        numbers.split('.').map_while(|n| n.parse().ok()).collect()
    };
    numbers(a).cmp(&numbers(b)).then_with(|| a.cmp(b))
}

/// The license texts at the root of a crate, by the names of their files. `named` is the
/// `license-file` of its manifest, which can be anywhere in the crate.
fn texts(folder: &Path, named: Option<&str>) -> Result<Vec<(String, String)>, String> {
    let mut files = BTreeSet::new();
    for name in names(folder)? {
        if is_of_a_license(&name) && folder.join(&name).is_file() {
            files.insert(name);
        }
    }
    if let Some(named) = named {
        files.insert(as_spelled(folder, named)?);
    }
    read(folder, files)
}

/// The license texts in the folders of a crate, by their paths. A file is one when its name or the
/// name of a folder it is in says so, unless it is Rust code: a module can have such a name.
fn deeper_texts(folder: &Path, named: Option<&str>) -> Result<Vec<(String, String)>, String> {
    let mut files = BTreeSet::new();
    // The folders still to be read, and whether what they hold is a license text by their names.
    let mut folders = vec![(String::new(), false)];
    while let Some((path, is_text)) = folders.pop() {
        for name in names(&folder.join(&path))? {
            let is_text = is_text || is_of_a_license(&name);
            let at_root = path.is_empty();
            let path = if at_root {
                name.clone()
            } else {
                format!("{path}/{name}")
            };
            if folder.join(&path).is_dir() {
                folders.push((path, is_text));
            } else if is_text && !at_root && Path::new(&name).extension() != Some("rs".as_ref()) {
                files.insert(path);
            }
        }
    }
    if let Some(named) = named {
        files.remove(&as_spelled(folder, named)?);
    }
    read(folder, files)
}

/// Whether the name of a file or a folder starts as that of a license text does.
fn is_of_a_license(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    STARTS.iter().any(|start| name.starts_with(start))
}

/// The texts of these files in a folder, each with its path.
fn read(folder: &Path, files: BTreeSet<String>) -> Result<Vec<(String, String)>, String> {
    files
        .into_iter()
        .map(|name| {
            let raw = fs::read(folder.join(&name))
                .map_err(|error| format!("cannot read `{name}`: {error}"))?;
            let raw = String::from_utf8(raw).map_err(|_| format!("`{name}` is not UTF-8"))?;
            if raw.trim().is_empty() {
                return Err(format!("`{name}` is empty"));
            }
            Ok((name, text(&raw)))
        })
        .collect()
}

/// The names in a folder.
fn names(folder: &Path) -> Result<Vec<String>, String> {
    let failed = |error| format!("cannot read {}: {error}", folder.display());
    fs::read_dir(folder)
        .map_err(failed)?
        .map(|entry| {
            entry
                .map_err(failed)?
                .file_name()
                .into_string()
                .map_err(|name| format!("`{}` is not a name in Unicode", name.to_string_lossy()))
        })
        .collect()
}

/// The path of a `license-file`, with `/` on every platform. Each part must be there as it is
/// spelled, so that a disk that ignores case gives the same answer as one that does not.
fn as_spelled(folder: &Path, named: &str) -> Result<String, String> {
    let mut parts = Vec::new();
    let mut at = folder.to_owned();
    for part in Path::new(named).components() {
        let part = match part {
            Component::CurDir => continue,
            Component::Normal(part) => part.to_str(),
            _ => None,
        };
        let is_there = |part: &&str| names(&at).is_ok_and(|names| names.iter().any(|n| n == part));
        let part = part
            .filter(is_there)
            .ok_or_else(|| format!("its `license-file`, `{named}`, is not in the crate"))?;
        at.push(part);
        parts.push(part);
    }
    Ok(parts.join("/"))
}

/// The texts that a person committed for a crate that ships none.
fn supplied_texts(supplied: &Path, (name, version): &Id) -> Result<Vec<(String, String)>, String> {
    let folder = supplied.join(format!("{name}-{version}"));
    let has_origin = fs::read_to_string(folder.join(ORIGIN)).is_ok_and(|origin| {
        // One line, which says where the texts came from.
        !origin.trim().is_empty() && origin.trim().lines().count() == 1
    });
    let mut found = Vec::new();
    if has_origin {
        let failed = |error| format!("{}: {error}", folder.display());
        found = texts(&folder, None).map_err(failed)?;
        found.extend(deeper_texts(&folder, None).map_err(failed)?);
    }
    if found.is_empty() {
        return Err(format!(
            "{name} {version} ships no license text. Find it in that project's repository at that \
             version, and commit it in tools/stable/notices/supplied/{name}-{version}/ under the \
             name it has there, with a line in {ORIGIN} that says where it came from"
        ));
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::{env, process};

    use serde_json::json;

    use super::*;

    /// A temporary folder of one test, which goes when the test ends.
    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Self {
            let path = env::temp_dir().join(format!("ferrocup-notices-{}-{test}", process::id()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        /// Writes a file, whose folder is made if it is not there.
        fn file(&self, path: &str, bytes: impl AsRef<[u8]>) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }

        /// What `cargo metadata` says of a crate from a registry, in this folder.
        fn package(&self, name: &str, version: &str) -> Value {
            let folder = self.0.join(format!("{name}-{version}"));
            fs::create_dir_all(&folder).unwrap();
            json!({
                "name": name,
                "version": version,
                "id": format!("registry#{name}@{version}"),
                "source": "registry",
                "license": "MIT",
                "license_file": null,
                "manifest_path": folder.join("Cargo.toml"),
            })
        }

        /// The entries of all of these crates.
        fn entries(&self, packages: &[Value]) -> Result<Vec<Entry>, String> {
            let metadata = json!({
                "workspace_members": ["own"],
                "workspace_root": self.0,
                "packages": packages,
            });
            let wanted = packages
                .iter()
                .map(|package| {
                    let field = |key: &str| package[key].as_str().unwrap().to_owned();
                    (field("name"), field("version"))
                })
                .collect();
            entries(&metadata, &wanted, &self.0.join("supplied"))
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            // A folder left behind is in the place for temporary files.
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn texts_of(entry: &Entry) -> Vec<(&str, &str)> {
        let texts = entry.texts.iter();
        texts
            .map(|(file, text)| (file.as_str(), text.as_str()))
            .collect()
    }

    #[test]
    fn every_license_text_a_crate_ships_is_copied() {
        let folder = Folder::new("ships");
        let mut package = folder.package("a", "1.0.0");
        package["license_file"] = json!("./docs/terms.txt");
        for file in [
            "LICENSE-MIT",
            "licence.md",
            "UNLICENSE",
            "Copying",
            "NOTICE",
            "COPYRIGHT",
            "docs/terms.txt",
        ] {
            folder.file(&format!("a-1.0.0/{file}"), format!("{file}\r\n\r\n"));
        }
        for other in ["README.md", "MY-LICENSE", "docs/MY-LICENSE"] {
            folder.file(&format!("a-1.0.0/{other}"), "other");
        }
        let entries = folder.entries(&[package]).unwrap();
        assert_eq!(
            texts_of(&entries[0]),
            [
                ("COPYRIGHT", "COPYRIGHT\n"),
                ("Copying", "Copying\n"),
                ("LICENSE-MIT", "LICENSE-MIT\n"),
                ("NOTICE", "NOTICE\n"),
                ("UNLICENSE", "UNLICENSE\n"),
                ("docs/terms.txt", "docs/terms.txt\n"),
                ("licence.md", "licence.md\n"),
            ]
        );
    }

    #[test]
    fn a_text_in_a_folder_of_a_crate_is_copied_after_the_ones_at_its_root() {
        let folder = Folder::new("deeper");
        let mut package = folder.package("a", "1.0.0");
        package["license_file"] = json!("docs/LICENSE");
        for file in [
            "LICENSE",
            "docs/LICENSE",
            "licenses/MIT",
            "licenses/other/BSD.txt",
            "src/tables/LICENSE-UNICODE",
        ] {
            folder.file(&format!("a-1.0.0/{file}"), file);
        }
        for code in ["src/license.rs", "src/notices/mod.rs", "src/tables/a.txt"] {
            folder.file(&format!("a-1.0.0/{code}"), "code");
        }
        let entries = folder.entries(&[package]).unwrap();
        let files: Vec<_> = texts_of(&entries[0])
            .iter()
            .map(|(file, _)| *file)
            .collect();
        assert_eq!(
            files,
            [
                "LICENSE",
                "docs/LICENSE",
                "licenses/MIT",
                "licenses/other/BSD.txt",
                "src/tables/LICENSE-UNICODE",
            ]
        );
    }

    #[test]
    fn a_text_in_a_folder_does_not_stand_for_the_one_that_a_crate_does_not_ship() {
        let folder = Folder::new("part");
        let package = [folder.package("a", "1.0.0")];
        folder.file("a-1.0.0/src/tables/LICENSE-UNICODE", "a part's");
        let error = folder.entries(&package).unwrap_err();
        assert!(
            error.starts_with("a 1.0.0 ships no license text"),
            "{error}"
        );
        // A person chose what is supplied, so there a text in a folder is enough.
        folder.file("supplied/a-1.0.0/licenses/MIT", "a's too");
        folder.file("supplied/a-1.0.0/origin.txt", "a's repository");
        assert!(folder.entries(&package).is_ok());
        folder.file("supplied/a-1.0.0/LICENSE", "a's");
        let entries = folder.entries(&package).unwrap();
        assert_eq!(
            texts_of(&entries[0]),
            [
                ("LICENSE", "a's\n"),
                ("licenses/MIT", "a's too\n"),
                ("src/tables/LICENSE-UNICODE", "a part's\n"),
            ]
        );
    }

    #[test]
    fn crates_are_in_the_order_of_their_names_and_the_numbers_of_their_versions() {
        let folder = Folder::new("order");
        let ids = [
            ("b", "1.10.0"),
            ("b", "1.9.0+x"),
            ("a-b", "2.0.0"),
            ("b", "1.9.0-x"),
            ("a", "3.0.0"),
        ];
        let packages: Vec<_> = ids
            .iter()
            .map(|(name, version)| {
                folder.file(&format!("{name}-{version}/LICENSE"), "text");
                folder.package(name, version)
            })
            .collect();
        let entries = folder.entries(&packages).unwrap();
        let names: Vec<_> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(
            names,
            ["a 3.0.0", "a-b 2.0.0", "b 1.9.0+x", "b 1.9.0-x", "b 1.10.0"]
        );
    }

    #[test]
    fn ferrocups_own_crates_are_left_out_and_no_other_crate_may_come_from_a_path() {
        let folder = Folder::new("own");
        let entries_of = |id: &str, at: &str| {
            let mut package = folder.package("own", "0.0.1");
            package["id"] = json!(id);
            package["source"] = Value::Null;
            package["manifest_path"] = json!(folder.0.join(at).join("Cargo.toml"));
            folder.entries(&[package])
        };
        assert_eq!(entries_of("own", "crates/own"), Ok(Vec::new()));
        // Cargo makes a member of a crate that was copied into the repository, as in the second.
        for (id, at) in [("other", "crates/own"), ("own", "vendor/own")] {
            let error = entries_of(id, at).unwrap_err();
            assert!(
                error.starts_with("own 0.0.1 is built in from a path"),
                "{error}"
            );
        }
    }

    #[test]
    fn a_target_has_only_the_crates_that_are_built_into_it() {
        let folder = Folder::new("built");
        folder.file(
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"3\"\n",
        );
        let of = |name: &str| format!("{name} = {{ path = \"../../other/{name}\" }}\n");
        folder.file(
            "crates/ferrocup_cli/Cargo.toml",
            format!(
                "[package]\nname = \"ferrocup_cli\"\nversion = \"0.0.1\"\nedition = \"2024\"\n\
                 [dependencies]\n{}[build-dependencies]\n{}[dev-dependencies]\n{}\
                 [target.'cfg(windows)'.dependencies]\n{}",
                of("macros"),
                of("build"),
                of("dev"),
                of("windows"),
            ),
        );
        folder.file("crates/ferrocup_cli/src/lib.rs", "");
        for name in ["macros", "build", "dev", "windows"] {
            let library = if name == "macros" {
                "[lib]\nproc-macro = true\n"
            } else {
                ""
            };
            folder.file(
                &format!("other/{name}/Cargo.toml"),
                format!("[package]\nname = \"{name}\"\nversion = \"1.0.0\"\nedition = \"2024\"\n{library}"),
            );
            folder.file(&format!("other/{name}/src/lib.rs"), "");
        }
        let locked = process::Command::new(env::var_os("CARGO").unwrap())
            .args(["generate-lockfile", "--offline"])
            .current_dir(&folder.0)
            .output()
            .unwrap();
        assert!(locked.status.success(), "{locked:?}");
        let of_target = |target| built_in(&folder.0, "ferrocup_cli", target, Path::new(""));
        assert_eq!(of_target("x86_64-unknown-linux-gnu"), Ok(Vec::new()));
        // A crate from a path stops the tool, and only where it is built in.
        let error = of_target("x86_64-pc-windows-msvc").unwrap_err();
        assert!(error.starts_with("windows 1.0.0 is built in"), "{error}");
    }

    #[test]
    fn a_crate_that_ships_no_text_stops_the_tool_until_one_is_supplied_for_its_version() {
        let folder = Folder::new("none");
        let package = [folder.package("a", "1.0.0")];
        let stops = || {
            let error = folder.entries(&package).unwrap_err();
            assert!(
                error.starts_with("a 1.0.0 ships no license text"),
                "{error}"
            );
        };
        stops();
        folder.file("supplied/a-1.0.1/LICENSE", "another version's");
        folder.file("supplied/a-1.0.1/origin.txt", "a's repository");
        stops();
        // The line that says where it came from is part of what is supplied.
        folder.file("supplied/a-1.0.0/LICENSE", "a's");
        stops();
        folder.file("supplied/a-1.0.0/origin.txt", "a's repository\n");
        let entries = folder.entries(&package).unwrap();
        assert_eq!(texts_of(&entries[0]), [("LICENSE", "a's\n")]);
    }

    #[test]
    fn a_text_that_is_not_utf_8_or_is_empty_stops_the_tool() {
        let folder = Folder::new("bad");
        let package = [folder.package("a", "1.0.0")];
        folder.file("a-1.0.0/LICENSE", b"\xff");
        assert_eq!(
            folder.entries(&package),
            Err("a 1.0.0: `LICENSE` is not UTF-8".to_owned())
        );
        folder.file("a-1.0.0/LICENSE", "\n");
        assert_eq!(
            folder.entries(&package),
            Err("a 1.0.0: `LICENSE` is empty".to_owned())
        );
    }

    #[test]
    fn a_license_file_must_be_in_the_crate_as_it_is_spelled() {
        let folder = Folder::new("spelled");
        folder.file("a-1.0.0/LICENSE", "text");
        folder.file("outside", "text");
        for named in ["license", "../outside", "none", "/outside"] {
            let mut package = folder.package("a", "1.0.0");
            package["license_file"] = json!(named);
            let error = folder.entries(&[package]).unwrap_err();
            assert!(error.ends_with("is not in the crate"), "{named}: {error}");
        }
    }

    #[test]
    fn a_crate_that_only_one_of_cargos_answers_has_stops_the_tool() {
        let wanted = in_tree("a v1.0.0\nb v2.0.0 (/a path)\na v1.0.0 (*)\n").unwrap();
        assert_eq!(wanted.len(), 2);
        let metadata = json!({"workspace_members": [], "workspace_root": "", "packages": []});
        let error = entries(&metadata, &wanted, Path::new("")).unwrap_err();
        assert!(error.contains("a 1.0.0"), "{error}");
        assert!(in_tree("a 1.0.0").is_err());
    }
}
