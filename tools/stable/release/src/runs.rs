//! The twelve runs of the builds: the Run stage.
//!
//! A run is one build on one system, made by `tools/release-run/run.sh`. The jobs that make them check
//! what they get and say what they hand on through this module, and so do the jobs that take the runs.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::files::{self, TARGETS};

/// The run in a container that the build for `target` gets after the one on its own system.
pub(crate) fn in_a_container(target: &str) -> Option<String> {
    if target.ends_with("-linux-gnu") {
        Some(format!("{target}-almalinux"))
    } else if target.ends_with("-linux-musl") {
        Some(format!("{target}-alpine"))
    } else {
        None
    }
}

/// The name of every run: the target of its build, and more for one in a container.
pub(crate) fn names() -> impl Iterator<Item = String> {
    TARGETS
        .iter()
        .flat_map(|target| std::iter::once((*target).to_owned()).chain(in_a_container(target)))
}

/// The target of the build that a run is of, or nothing for a name that no run has.
pub(crate) fn target(run: &str) -> Option<&'static str> {
    TARGETS
        .into_iter()
        .find(|target| run == *target || in_a_container(target).as_deref() == Some(run))
}

/// What each of the twelve runs kept, by its name. `folder` has a folder for each, and `outputs` is the
/// outputs of the jobs that made them, as a JSON object. Each run has to have the hash that its own job
/// gave.
pub(crate) fn taken(folder: &Path, outputs: &str) -> Result<BTreeMap<String, Kept>, String> {
    let outputs: serde_json::Value = serde_json::from_str(outputs)
        .map_err(|error| format!("the hashes of the runs: {error}"))?;
    let mut runs = BTreeMap::new();
    for name in names() {
        let given = outputs
            .get(format!("run-{name}"))
            .and_then(serde_json::Value::as_str);
        let given = given.ok_or_else(|| format!("no job gave the hash of the run {name}"))?;
        let kept = kept(&folder.join(&name))?;
        if hash(&kept) != given {
            return Err(format!("the run {name} is not what its job kept"));
        }
        runs.insert(name, kept);
    }
    let failed = |error| format!("cannot read {}: {error}", folder.display());
    for entry in fs::read_dir(folder).map_err(failed)? {
        let name = entry.map_err(failed)?.file_name();
        if target(&name.to_string_lossy()).is_none() {
            return Err(format!("{} is not a run of a release", name.display()));
        }
    }
    Ok(runs)
}

/// Asks that `folder` holds the build for `target` with the hash that its job gave, and lets it be run,
/// because a file that a job hands on loses that permission. `outputs` is the outputs of the jobs that
/// built, as a JSON object. It gives the path of the build, with `/` for the shell.
pub(crate) fn runnable(target: &str, folder: &str, outputs: &str) -> Result<String, String> {
    let name = files::binary(target);
    let hashes = files::hashes_of_builds(outputs)?;
    let hash = hashes
        .get(&name)
        .ok_or_else(|| format!("{target:?} is not a target of a release"))?;
    let path = Path::new(folder).join(&name);
    if files::sha256(&files::read(&path)?) != *hash {
        return Err(format!("{name} is not the file that its job made"));
    }
    files::permit(&path, true)
        .map_err(|error| format!("cannot let {} be run: {error}", path.display()))?;
    Ok(format!("{folder}/{name}"))
}

/// The line that makes the hash of what a run kept, in `folder`, an output of a job.
pub(crate) fn output(run: &str, folder: &Path) -> Result<String, String> {
    if target(run).is_none() {
        return Err(format!("{run:?} is not a run of a release"));
    }
    Ok(format!("run-{run}={}", hash(&kept(folder)?)))
}

/// Where a run keeps what `ferr licenses` wrote to standard output.
pub(crate) const PRINTED_LICENSES: &str = "licenses.out";

/// The files that a run kept, by their paths in its folder, with `/` between the names.
pub(crate) type Kept = BTreeMap<String, Vec<u8>>;

/// Every file below `folder`. One that is empty is a mistake.
pub(crate) fn kept(folder: &Path) -> Result<Kept, String> {
    let mut kept = Kept::new();
    let mut folders = vec![(String::new(), folder.to_owned())];
    while let Some((shown, folder)) = folders.pop() {
        let failed = |error| format!("cannot read {}: {error}", folder.display());
        for entry in fs::read_dir(&folder).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let name = entry.file_name();
            let name = name
                .to_str()
                .ok_or_else(|| format!("{} is not UTF-8", entry.path().display()))?;
            let path = format!("{shown}{name}");
            if entry.file_type().map_err(failed)?.is_dir() {
                folders.push((format!("{path}/"), entry.path()));
            } else {
                kept.insert(path, files::read(&entry.path())?);
            }
        }
    }
    if kept.is_empty() {
        return Err(format!("{} holds no file", folder.display()));
    }
    Ok(kept)
}

/// The hash of all the files of a run with their paths.
fn hash(kept: &Kept) -> String {
    let mut list = String::new();
    for (path, bytes) in kept {
        // Writing to a string never fails.
        let _ = writeln!(list, "{}  {path}", files::sha256(bytes));
    }
    files::sha256(list.as_bytes())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::testing::Folder;

    #[test]
    fn there_are_twelve_runs() {
        let names: Vec<String> = names().collect();
        assert_eq!(names.len(), 12);
        for (target, more) in [
            ("aarch64-unknown-linux-gnu", "almalinux"),
            ("aarch64-unknown-linux-musl", "alpine"),
            ("x86_64-unknown-linux-gnu", "almalinux"),
            ("x86_64-unknown-linux-musl", "alpine"),
        ] {
            assert!(names.contains(&format!("{target}-{more}")));
        }
        for target in TARGETS {
            assert!(names.iter().any(|name| name == target));
        }
    }

    #[test]
    fn only_the_build_that_its_job_made_is_run() {
        let folder = Folder::new();
        let shown = folder.path().to_str().unwrap();
        let outputs: serde_json::Map<_, _> = files::of_builds()
            .map(|(output, name)| (output, json!(files::sha256(name.as_bytes()))))
            .collect();
        let outputs = serde_json::Value::Object(outputs).to_string();
        for target in TARGETS {
            let name = files::binary(target);
            assert!(
                runnable(target, shown, &outputs)
                    .unwrap_err()
                    .contains("cannot read")
            );
            folder.file(&name, "another");
            let error = runnable(target, shown, &outputs).unwrap_err();
            assert!(
                error.contains("is not the file that its job made"),
                "{error}"
            );
            folder.file(&name, &name);
            assert_eq!(
                runnable(target, shown, &outputs),
                Ok(format!("{shown}/{name}"))
            );
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                let mode = fs::metadata(folder.path().join(&name))
                    .unwrap()
                    .permissions()
                    .mode();
                assert_eq!(mode & 0o777, 0o755);
            }
        }
        assert!(
            runnable("another", shown, &outputs)
                .unwrap_err()
                .contains("not a target")
        );
        assert!(runnable(TARGETS[0], shown, "{}").is_err());
    }

    #[test]
    fn only_what_the_jobs_of_the_runs_kept_is_taken() {
        let folder = Folder::new();
        let mut outputs = serde_json::Map::new();
        for name in names() {
            folder.file(&format!("{name}/version.out"), &name);
            let line = output(&name, &folder.path().join(&name)).unwrap();
            let (output, hash) = line.split_once('=').unwrap();
            outputs.insert(output.to_owned(), json!(hash));
        }
        let taken = |outputs: &serde_json::Map<_, _>| {
            taken(
                folder.path(),
                &serde_json::Value::Object(outputs.clone()).to_string(),
            )
        };
        let runs = taken(&outputs).unwrap();
        assert!(
            runs.keys()
                .cloned()
                .eq(names().collect::<std::collections::BTreeSet<_>>())
        );
        for name in names() {
            assert_eq!(runs[&name]["version.out"], name.as_bytes());
            let mut without = outputs.clone();
            without.remove(&format!("run-{name}"));
            assert!(
                taken(&without)
                    .unwrap_err()
                    .contains("no job gave the hash")
            );
            folder.file(&format!("{name}/more"), "");
            let error = taken(&outputs).unwrap_err();
            assert!(
                error.contains(&format!("the run {name} is not what")),
                "{error}"
            );
            folder.remove(&format!("{name}/more"));
        }
        folder.file("another/version.out", "");
        assert!(
            taken(&outputs)
                .unwrap_err()
                .contains("another is not a run")
        );
    }

    #[test]
    fn the_hash_of_a_run_changes_with_each_file() {
        let run = TARGETS[0];
        let folder = Folder::new();
        assert!(
            output(run, folder.path())
                .unwrap_err()
                .contains("holds no file")
        );
        folder.file("version.out", "a");
        folder.file("files/java-8/.gitignore", "b");
        let first = output(run, folder.path()).unwrap();
        // The hash of the two lines that `sha256sum` prints for the files, worked out with it.
        let hash = "e4e5c0fe5dd4fda9f56804e3f877bd0844a30e3e9f513ff4966766f4c52fb2ba";
        assert_eq!(first, format!("run-{run}={hash}"));
        assert_eq!(output(run, folder.path()).as_ref(), Ok(&first));
        for (path, bytes) in [
            ("version.out", "b"),
            ("files/java-8/.gitignore", ""),
            ("more", ""),
        ] {
            let other = Folder::new();
            other.file("version.out", "a");
            other.file("files/java-8/.gitignore", "b");
            other.file(path, bytes);
            assert_ne!(output(run, other.path()).unwrap(), first, "{path}");
        }
        // The same bytes under another name.
        folder.remove("version.out");
        folder.file("version.err", "a");
        assert_ne!(output(run, folder.path()).unwrap(), first);
        assert!(
            output("another", folder.path())
                .unwrap_err()
                .contains("is not a run")
        );
    }
}
