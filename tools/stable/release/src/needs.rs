//! What a build needs of the system it runs on: a part of the Check stage.
//!
//! A program of the runner's prints what a build holds, and this module reads that. Output that is not
//! understood is refused, so that a program that changes its form can't make a check pass.

use std::path::Path;
use std::process::Command;

use crate::files;

/// The newest version of glibc that a build may ask for, which is the one of the oldest systems that it
/// runs on.
const GLIBC: [u32; 2] = [2, 28];
/// The libraries that a glibc build may need: glibc's own, its loaders, and the unwinder.
const LIBRARIES: [&str; 9] = [
    "ld-linux-aarch64.so.1",
    "ld-linux-x86-64.so.2",
    "libc.so.6",
    "libdl.so.2",
    "libgcc_s.so.1",
    "libm.so.6",
    "libpthread.so.0",
    "librt.so.1",
    "libutil.so.1",
];
/// The loader that starts each glibc build. The VS Code extension takes a glibc build only on a system
/// that has started it with the same one.
const LOADERS: [(&str, &str); 2] = [
    ("aarch64-unknown-linux-gnu", "/lib/ld-linux-aarch64.so.1"),
    ("x86_64-unknown-linux-gnu", "/lib64/ld-linux-x86-64.so.2"),
];

/// Checks the builds for `targets` in `folder`, each of which has to be the one that its job made.
/// `outputs` is the outputs of those jobs, as a JSON object. It gives everything that is wrong.
pub(crate) fn check(folder: &Path, targets: &[&str], outputs: &str) -> Result<Vec<String>, String> {
    let mut problems = Vec::new();
    for target in targets {
        let build = files::build(target, folder, outputs)?;
        let found = match loader(target) {
            Some(loader) => {
                let options = ["--wide", "--program-headers", "--dynamic", "--version-info"];
                of_glibc(loader, &printed("readelf", &options, &build)?)
            }
            None => return Err(format!("there is no check of the build for {target}")),
        };
        problems.extend(
            found
                .into_iter()
                .map(|problem| format!("{target}: {problem}")),
        );
    }
    Ok(problems)
}

/// The loader that the build for `target` has to name, if it is a glibc build.
fn loader(target: &str) -> Option<&'static str> {
    let (_, loader) = LOADERS.iter().find(|(name, _)| *name == target)?;
    Some(loader)
}

/// What `program` prints about a build.
fn printed(program: &str, options: &[&str], build: &Path) -> Result<String, String> {
    let output = Command::new(program)
        .args(options)
        .arg(build)
        // The words that are searched for are the English ones.
        .env("LC_ALL", "C")
        .output()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    if output.status.success() {
        String::from_utf8(output.stdout).map_err(|_| {
            format!(
                "what {program} printed for {} is not UTF-8",
                build.display()
            )
        })
    } else {
        Err(format!(
            "{program} failed for {}: {}",
            build.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// What is wrong with a glibc build, by what `readelf` printed. The build has to name `loader`.
fn of_glibc(loader: &str, printed: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let loaders: Vec<&str> = between(printed, "[Requesting program interpreter: ", "]").collect();
    if loaders != [loader] {
        problems.push(format!(
            "it asks to be started by {loaders:?}, and not by {loader}"
        ));
    }
    let mut libraries = between(printed, "Shared library: [", "]").peekable();
    if libraries.peek().is_none() {
        problems.push("readelf named no library that it needs".to_owned());
    }
    for library in libraries.filter(|library| !LIBRARIES.contains(library)) {
        problems.push(format!(
            "it needs {library}, which is not on the list of what a build may need"
        ));
    }
    let mut versions: Vec<&str> = between(printed, " Name: GLIBC_", " ").collect();
    versions.sort_unstable();
    versions.dedup();
    if versions.is_empty() {
        problems.push("readelf named no version of glibc that it needs".to_owned());
    }
    for version in versions {
        let numbers: Result<Vec<u32>, _> = version.split('.').map(str::parse).collect();
        if numbers.map_or(true, |numbers| numbers > GLIBC.to_vec()) {
            let [major, minor] = GLIBC;
            problems.push(format!(
                "it needs GLIBC_{version}, and has to run with glibc {major}.{minor}"
            ));
        }
    }
    problems
}

/// What each line of `text` has between `start` and the next `end`, or the end of the line.
fn between<'a>(text: &'a str, start: &'a str, end: &'a str) -> impl Iterator<Item = &'a str> {
    text.lines()
        .filter_map(move |line| line.split_once(start)?.1.split(end).next())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::testing::Folder;

    /// What was printed for a real build of each target, in the form of GNU `readelf`. It is LLVM's
    /// program of that name that wrote it, so a run of GNU's own has still to confirm the form.
    const PRINTED: [&str; 2] = [
        include_str!("../outputs/aarch64-unknown-linux-gnu.txt"),
        include_str!("../outputs/x86_64-unknown-linux-gnu.txt"),
    ];

    /// What is wrong with the first build once `from` is `to` in what was printed for it.
    fn changed(from: &str, to: &str) -> Vec<String> {
        assert!(PRINTED[0].contains(from), "{from}");
        of_glibc(LOADERS[0].1, &PRINTED[0].replace(from, to))
    }

    #[test]
    fn a_build_for_glibc_2_28_passes() {
        for ((_, loader), printed) in LOADERS.iter().zip(PRINTED) {
            assert_eq!(of_glibc(loader, printed), [""; 0]);
        }
    }

    #[test]
    fn a_newer_glibc_is_refused() {
        for version in [
            "2.28.1",
            "2.29",
            "2.100",
            "3.0",
            "PRIVATE",
            "ABI_DT_RELR",
            "",
        ] {
            assert_eq!(
                changed("Name: GLIBC_2.18 ", &format!("Name: GLIBC_{version} ")),
                [format!(
                    "it needs GLIBC_{version}, and has to run with glibc 2.28"
                )]
            );
        }
        for version in ["2.2.5", "2.3", "2.28", "1.99"] {
            let problems = changed("Name: GLIBC_2.18 ", &format!("Name: GLIBC_{version} "));
            assert_eq!(problems, [""; 0], "{version}");
        }
    }

    #[test]
    fn a_library_outside_the_list_is_refused() {
        for library in ["libssl.so.3", "libc.musl-aarch64.so.1", "libc.so", ""] {
            assert_eq!(
                changed("[libdl.so.2]", &format!("[{library}]")),
                [format!(
                    "it needs {library}, which is not on the list of what a build may need"
                )]
            );
        }
    }

    #[test]
    fn another_loader_is_refused() {
        for (from, to) in [
            (LOADERS[0].1, LOADERS[1].1),
            (LOADERS[0].1, "/lib/ld-musl-aarch64.so.1"),
            ("Requesting program interpreter", ""),
        ] {
            let problems = changed(from, to);
            assert_eq!(problems.len(), 1, "{problems:?}");
            assert!(problems[0].starts_with("it asks to be started by "));
        }
    }

    #[test]
    fn output_of_another_kind_is_refused() {
        for (from, problem) in [
            (
                "(NEEDED)       Shared library",
                "readelf named no library that it needs",
            ),
            (
                " Name: GLIBC_",
                "readelf named no version of glibc that it needs",
            ),
        ] {
            assert_eq!(changed(from, ""), [problem]);
        }
        assert_eq!(of_glibc(LOADERS[0].1, "").len(), 3);
    }

    #[test]
    fn the_extension_expects_the_same_loaders() {
        let extension = include_str!("../../../../editors/vscode/src/target.ts");
        for (target, loader) in LOADERS {
            assert!(
                extension.contains(&format!("\"{target}\": \"{loader}\"")),
                "{target}"
            );
        }
        assert_eq!(extension.matches("/ld-").count(), LOADERS.len());
    }

    #[test]
    fn only_the_build_that_its_job_made_is_checked() {
        let folder = Folder::new();
        let mut outputs = serde_json::Map::new();
        for (output, name) in files::of_builds() {
            folder.file(&name, &name);
            outputs.insert(output, json!(files::sha256(name.as_bytes())));
        }
        let check = |target| {
            let outputs = serde_json::Value::Object(outputs.clone()).to_string();
            check(folder.path(), &[target], &outputs).unwrap_err()
        };
        let [(target, _), _] = LOADERS;
        folder.file(&files::binary(target), "another");
        assert!(check(target).contains("is not the file that its job made"));
        assert!(check("aarch64-unknown-linux-musl").contains("there is no check"));
        assert!(check("another").contains("is not a target"));
    }
}
