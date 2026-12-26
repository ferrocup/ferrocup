//! The archives of a release: the Pack stage.
//!
//! An archive is for a person. It holds the binary, with its permission to run, the two license files
//! and the notices of that very build, and no folder. The system's own `tar`, `gzip` and `zip` make it,
//! and the same input always gives the same bytes.

use std::fs::{self, File, FileTimes, Permissions};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime};

use crate::files::{self, TARGETS};
use crate::version;

/// The files of an archive after the binary, but for the last one, the notices.
const LICENSES: [&str; 2] = ["LICENSE-MIT", "LICENSE-APACHE"];
/// The name of the notices in an archive.
const NOTICES: &str = "NOTICES.txt";

/// Makes the archive of every target in `folder`, which must not be there, from the `builds`. Each file
/// in it has the time of `seconds` after the start of 1970. It gives a line for each archive, as
/// `sha256sum` prints it.
pub(crate) fn pack(
    version: &str,
    seconds: u64,
    root: &Path,
    builds: &Path,
    folder: &Path,
) -> Result<Vec<String>, String> {
    if !cfg!(target_os = "linux") {
        return Err(
            "the archives are made on Linux, whose `tar` has the options for it".to_owned(),
        );
    }
    if !version::is_version(version) {
        return Err(format!("{version:?} is not three numbers"));
    }
    fs::create_dir(folder)
        // `zip` runs in another folder, so the path has to be a whole one.
        .and_then(|()| fs::canonicalize(folder))
        .map_err(|error| format!("cannot make {}: {error}", folder.display()))
        .and_then(|folder| {
            let time = SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
            let make = |target: &&str| {
                let name = files::archive(version, target);
                let path = folder.join(&name);
                archive(&path, &contents(target, root, builds)?, time)?;
                Ok(format!("{}  {name}", files::sha256(&files::read(&path)?)))
            };
            TARGETS.iter().map(make).collect()
        })
}

/// The files of a target's archive, in their order: the name of each, and its bytes.
fn contents(target: &str, root: &Path, builds: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut contents = vec![(
        format!("ferr{}", files::exe(target)),
        files::read(&builds.join(files::binary(target)))?,
    )];
    let printed = files::read(&builds.join(files::notices(target)))?;
    let list = files::read(&root.join(format!("crates/ferrocup_cli/notices/{target}.txt")))?;
    let mut rest = printed.strip_suffix(list.as_slice());
    for name in LICENSES {
        let license = files::read(&root.join(name))?;
        rest = rest.and_then(|text| after(text, &license));
        contents.push((name.to_owned(), license));
    }
    if rest.is_none() {
        return Err(format!(
            "what the build for {target} printed is not the two licenses and then its list of notices"
        ));
    }
    contents.push((NOTICES.to_owned(), printed));
    Ok(contents)
}

/// What comes after the first `part` in `text`.
fn after<'a>(text: &'a [u8], part: &[u8]) -> Option<&'a [u8]> {
    let at = text
        .windows(part.len().max(1))
        .position(|window| window == part)?;
    text.get(at + part.len()..)
}

/// Makes one archive, a `.zip` or a `.tar.gz` by its name. The first file is the one that can be run.
fn archive(path: &Path, contents: &[(String, Vec<u8>)], time: SystemTime) -> Result<(), String> {
    // The files are here while the archive is made.
    let staged = path.with_added_extension("files");
    fs::create_dir(&staged)
        .map_err(|error| format!("cannot make {}: {error}", staged.display()))?;
    for (index, (name, bytes)) in contents.iter().enumerate() {
        let file = staged.join(name);
        fs::write(&file, bytes)
            .and_then(|()| permit(&file, index == 0))
            .and_then(|()| File::open(&file))
            .and_then(|file| file.set_times(FileTimes::new().set_accessed(time).set_modified(time)))
            .map_err(|error| format!("cannot write {}: {error}", file.display()))?;
    }
    let is_zip = path.extension().is_some_and(|form| form == "zip");
    let program = if is_zip { "zip" } else { "tar" };
    let options: &[&str] = if is_zip {
        // The extra fields hold the user and the time of the last access.
        &["-q", "-X"]
    } else {
        &[
            "--create",
            "--format=ustar",
            "--owner=0",
            "--group=0",
            "--numeric-owner",
            // Without the option, `gzip` may write the time of now.
            "--use-compress-program=gzip --no-name",
            "--file",
        ]
    };
    let mut command = Command::new(program);
    command
        .args(options)
        .arg(path)
        .args(contents.iter().map(|(name, _)| name))
        .current_dir(&staged)
        .env("TZ", "UTC");
    // Each of these holds options.
    for name in ["TAR_OPTIONS", "GZIP", "ZIP", "ZIPOPT"] {
        command.env_remove(name);
    }
    let output = command
        .output()
        .map_err(|error| format!("cannot run {program}: {error}"))?;
    if output.status.success() {
        fs::remove_dir_all(&staged)
            .map_err(|error| format!("cannot remove {}: {error}", staged.display()))
    } else {
        // `zip` says what is wrong on standard output.
        let said = [output.stdout, output.stderr].concat();
        Err(format!(
            "{program} failed for {}: {}",
            path.display(),
            String::from_utf8_lossy(&said).trim()
        ))
    }
}

/// Lets everyone read a file and its owner write it, and everyone run it when it is a program.
#[cfg(unix)]
fn permit(file: &Path, program: bool) -> std::io::Result<()> {
    let mode = if program { 0o755 } else { 0o644 };
    let permissions = <Permissions as std::os::unix::fs::PermissionsExt>::from_mode(mode);
    fs::set_permissions(file, permissions)
}

/// Only Linux makes an archive.
#[cfg(not(unix))]
fn permit(file: &Path, _program: bool) -> std::io::Result<()> {
    let permissions: Permissions = fs::metadata(file)?.permissions();
    fs::set_permissions(file, permissions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    /// A repository and the builds of a release.
    struct Made {
        root: Folder,
        builds: Folder,
    }

    impl Made {
        fn new() -> Self {
            let (root, builds) = (Folder::new(), Folder::new());
            root.file("LICENSE-MIT", "the MIT license\n");
            root.file("LICENSE-APACHE", "the Apache license\n");
            for target in TARGETS {
                let list = format!("notices for {target}\n");
                root.file(&format!("crates/ferrocup_cli/notices/{target}.txt"), &list);
                builds.file(&files::binary(target), binary(target));
                let printed = format!("Ferrocup\nthe MIT license\n\nthe Apache license\n\n{list}");
                builds.file(&files::notices(target), printed);
            }
            Self { root, builds }
        }

        fn contents(&self, target: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
            contents(target, self.root.path(), self.builds.path())
        }
    }

    fn binary(target: &str) -> String {
        format!("\0binary of {target}\r\n")
    }

    #[test]
    fn an_archive_holds_the_build_with_its_own_notices() {
        let made = Made::new();
        for target in TARGETS {
            let contents = made.contents(target).unwrap();
            let names: Vec<&str> = contents.iter().map(|(name, _)| name.as_str()).collect();
            let windows = target.contains("windows");
            let program = if windows { "ferr.exe" } else { "ferr" };
            assert_eq!(
                names,
                [program, "LICENSE-MIT", "LICENSE-APACHE", "NOTICES.txt"]
            );
            assert_eq!(contents[0].1, binary(target).as_bytes());
            assert!(
                contents[3]
                    .1
                    .ends_with(format!("for {target}\n").as_bytes())
            );
        }
    }

    #[test]
    fn notices_that_are_not_the_builds_own_are_refused() {
        let made = Made::new();
        let [one, other, ..] = TARGETS;
        for text in [
            format!("the MIT license\nthe Apache license\nnotices for {other}\n"),
            format!("the MIT license\nnotices for {one}\n"),
            format!("the Apache license\nthe MIT license\nnotices for {one}\n"),
            format!("the MIT license\nthe Apache license\nnotices for {one}\nmore\n"),
            String::new(),
        ] {
            made.builds.file(&files::notices(one), &text);
            let error = made.contents(one).unwrap_err();
            assert!(error.contains("is not the two licenses"), "{text}");
        }
    }

    #[cfg(target_os = "linux")]
    mod on_linux {
        use super::*;

        /// 2026-12-25 12:34:56 UTC.
        const SECONDS: u64 = 1_798_202_096;

        fn pack(made: &Made, folder: &Path) -> Result<Vec<String>, String> {
            let (root, builds) = (made.root.path(), made.builds.path());
            super::pack("1.2.0", SECONDS, root, builds, folder)
        }

        fn run(program: &str, option: &str, archive: &Path, more: &[&str]) -> Vec<u8> {
            let mut command = Command::new(program);
            command.arg(option).arg(archive).args(more).env("TZ", "UTC");
            let output = command.output().unwrap();
            assert!(output.status.success(), "{program}: {output:?}");
            output.stdout
        }

        #[test]
        fn the_same_input_gives_the_same_archives() {
            let out = Folder::new();
            let first = pack(&Made::new(), &out.path().join("first")).unwrap();
            // A `.zip` counts time in steps of two seconds.
            std::thread::sleep(Duration::from_millis(2100));
            let again = pack(&Made::new(), &out.path().join("again"));
            assert_eq!(again, Ok(first.clone()));
            for (line, target) in first.iter().zip(TARGETS) {
                let name = files::archive("1.2.0", target);
                let bytes = fs::read(out.path().join("first").join(&name)).unwrap();
                assert_eq!(*line, format!("{}  {name}", files::sha256(&bytes)));
            }
            let entries = fs::read_dir(out.path().join("first")).unwrap();
            assert_eq!(entries.count(), TARGETS.len());
            assert!(pack(&Made::new(), &out.path().join("first")).is_err());
        }

        #[test]
        fn an_archive_unpacks_to_what_went_in() {
            let made = Made::new();
            let out = Folder::new();
            let folder = out.path().join("out");
            pack(&made, &folder).unwrap();
            for target in TARGETS {
                let archive = folder.join(files::archive("1.2.0", target));
                let is_zip = target.contains("windows");
                let (list, owner, time) = if is_zip {
                    (run("unzip", "-Z", &archive, &[]), "", "26-Dec-25 12:34")
                } else {
                    let list = run("tar", "-tvzf", &archive, &["--full-time"]);
                    (list, " 0/0", "2026-12-25 12:34:56")
                };
                let list = String::from_utf8(list).unwrap();
                let entries: Vec<&str> = list.lines().filter(|l| l.starts_with('-')).collect();
                if is_zip {
                    // They would hold the user that packed.
                    let details = run("unzip", "-Zv", &archive, &[]);
                    let details = String::from_utf8(details).unwrap();
                    let extra = details
                        .lines()
                        .filter(|l| l.contains("length of extra field:"));
                    let extra: Vec<&str> = extra.filter(|l| !l.ends_with(" 0 bytes")).collect();
                    assert_eq!(extra, [""; 0], "{details}");
                    assert!(details.contains("length of extra field:"), "{details}");
                }
                let contents = made.contents(target).unwrap();
                assert_eq!(entries.len(), contents.len(), "{list}");
                for (index, (entry, (name, bytes))) in entries.iter().zip(&contents).enumerate() {
                    let permissions = if index == 0 {
                        "-rwxr-xr-x"
                    } else {
                        "-rw-r--r--"
                    };
                    assert!(
                        entry.starts_with(&format!("{permissions}{owner} ")),
                        "{list}"
                    );
                    assert!(entry.ends_with(&format!(" {name}")), "{list}");
                    assert!(entry.contains(time), "{list}");
                    let unpacked = if is_zip {
                        run("unzip", "-p", &archive, &[name])
                    } else {
                        run("tar", "-xOzf", &archive, &[name])
                    };
                    assert_eq!(unpacked, *bytes, "{name}");
                }
            }
        }
    }
}
