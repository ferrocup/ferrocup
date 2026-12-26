//! Which crates can format, and what the engine can reach, as the manifests of the crates say it.
#![expect(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    reason = "the test reads the manifests, and one that can't be read fails it"
)]

use std::fs;
use std::path::Path;

use toml::de::DeTable;

/// The crates that `manifest` names outside its tests: in `dependencies` and `build-dependencies`,
/// also those for one platform.
fn dependencies(manifest: &DeTable<'_>) -> Vec<String> {
    let mut names = Vec::new();
    for (key, value) in manifest {
        let Some(table) = value.get_ref().as_table() else {
            continue;
        };
        match key.get_ref().as_ref() {
            "dependencies" | "build-dependencies" => {
                for (name, how) in table {
                    names.push(name.get_ref().to_string());
                    // A crate can be given another name.
                    let package = how.get_ref().get("package");
                    names.extend(package.and_then(|name| Some(name.as_ref().as_str()?.to_owned())));
                }
            }
            "target" => {
                for platform in table.values() {
                    names.extend(
                        platform
                            .get_ref()
                            .as_table()
                            .iter()
                            .flat_map(|it| dependencies(it)),
                    );
                }
            }
            _ => {}
        }
    }
    names
}

fn manifest(text: &str) -> Vec<String> {
    dependencies(DeTable::parse(text).unwrap().get_ref())
}

/// Every way to format goes through the engine, so no two can give different results. And the engine
/// can't read a file, so its result depends on what it is given alone.
#[test]
fn only_the_engine_names_the_parser_and_the_formatter_and_it_does_not_name_the_workspace() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut can_format = Vec::new();
    for folder in fs::read_dir(crates).unwrap() {
        let folder = folder.unwrap().path();
        let Ok(text) = fs::read_to_string(folder.join("Cargo.toml")) else {
            continue;
        };
        let name = folder.file_name().unwrap().to_str().unwrap().to_owned();
        let names = manifest(&text);
        let has = |wanted: &str| names.iter().any(|name| name == wanted);
        if name == "ferrocup_engine" {
            assert!(!has("ferrocup_workspace"));
        }
        if has("ferrocup_java_parser") || has("ferrocup_java_format") {
            can_format.push(name);
        }
    }
    assert_eq!(can_format, ["ferrocup_engine"]);
}

#[test]
fn a_dependency_is_found_however_it_is_written() {
    let text = "[package]\nname = \"a\"\n\
        [dependencies]\nb.workspace = true\nc = { package = \"d\", path = \"d\" }\n\
        [build-dependencies]\ne = \"1\"\n\
        [target.'cfg(unix)'.dependencies]\nf = \"1\"\n\
        [dev-dependencies]\ng = \"1\"\n";
    let mut names = manifest(text);
    names.sort();
    assert_eq!(names, ["b", "c", "d", "e", "f"]);
}
