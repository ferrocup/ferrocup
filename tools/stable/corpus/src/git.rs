//! Fetches one commit of a project with `git`, and says which files it holds.

use std::fmt::Display;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::list::Project;

/// The attributes file of the fetched repository, which is stronger than the project's own. git then
/// writes each file with the bytes that the commit has.
const ATTRIBUTES: &str = "* -text -eol -filter -ident -working-tree-encoding\n";

/// Settings that are stronger than those of the machine and of the person who runs the tool.
const SETTINGS: [&str; 6] = [
    // Nothing answers for a password, so git fails where one is asked for.
    "credential.helper=",
    "core.askPass=",
    // Nothing of the machine runs in the repository, and nothing goes on after the command.
    "core.hooksPath=",
    "core.fsmonitor=false",
    "maintenance.auto=false",
    "submodule.recurse=false",
];

/// Fetches the project's commit into `folder`, unless the folder holds it already. Gives whether it
/// was fetched.
///
/// # Errors
///
/// When the folder is there and holds anything else, or when git fails. The tool removes nothing, so
/// what a failed run leaves is for a person to delete.
pub(crate) fn fetch(project: &Project<'_>, folder: &Path) -> Result<bool, String> {
    match fs::create_dir(folder) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            return match holds(project, folder) {
                Ok(()) => Ok(false),
                Err(reason) => Err(format!(
                    "{} does not hold the commit as it was fetched: {reason}. Delete the folder, and \
                     run this again.",
                    folder.display()
                )),
            };
        }
        Err(error) => return Err(format!("cannot make {}: {error}", folder.display())),
    }
    // With no template there are no hooks and no `info` folder.
    run(git(folder).args(["init", "--quiet", "--template="]))?;
    let info = folder.join(".git/info");
    fs::create_dir_all(&info)
        .and_then(|()| fs::write(info.join("attributes"), ATTRIBUTES))
        .map_err(|error| format!("cannot write {}/attributes: {error}", info.display()))?;
    run(git(folder)
        .args(["fetch", "--quiet", "--depth", "1", "--no-tags", "--"])
        .args([project.repository, project.commit]))?;
    run(git(folder).args(["checkout", "--quiet", "--detach", project.commit]))?;
    holds(project, folder)?;
    Ok(true)
}

/// Checks that the folder's repository is at the project's commit, and its files are as it has them.
fn holds(project: &Project<'_>, folder: &Path) -> Result<(), String> {
    if run(git(folder).args(["rev-parse", "HEAD"]))?.trim_end() != project.commit {
        return Err("it is at another commit".to_owned());
    }
    // Another attributes file could have given the files other bytes.
    let attributes = fs::read_to_string(folder.join(".git/info/attributes"));
    if !attributes.is_ok_and(|attributes| attributes == ATTRIBUTES) {
        return Err("its attributes file is not this tool's".to_owned());
    }
    let status = ["status", "--porcelain", "--untracked-files=all"];
    if !run(git(folder).args(status))?.is_empty() {
        return Err("its files have changed".to_owned());
    }
    Ok(())
}

/// The path of each Java file of the commit that `folder` holds, in the order of their bytes. A
/// symbolic link is none.
pub(crate) fn java_files(folder: &Path) -> Result<Vec<String>, String> {
    let listed = run(git(folder).args(["ls-files", "--stage", "-z"]))?;
    let mut paths = Vec::new();
    for entry in listed.split_terminator('\0') {
        let (mode, path) = entry
            .split_once('\t')
            .ok_or_else(|| format!("`git ls-files` gives an entry in another form: {entry:?}"))?;
        // The mode of a file starts with 100, and that of a symbolic link with 120.
        if mode.starts_with("100") && path.as_bytes().ends_with(b".java") {
            if path.contains(['\n', '\r']) {
                return Err(format!("{path:?} cannot be a line of a list"));
            }
            paths.push(path.to_owned());
        }
    }
    paths.sort_unstable();
    Ok(paths)
}

/// git in the repository of `folder`. The folder is named, because git would otherwise look for a
/// repository above it, and find Ferrocup's own.
fn git(folder: &Path) -> Command {
    let mut git = Command::new("git");
    git.current_dir(folder)
        .arg("--git-dir")
        .arg(folder.join(".git"))
        .arg("--work-tree")
        .arg(folder)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env_remove("GIT_ASKPASS")
        .env_remove("SSH_ASKPASS")
        // A hook of git's that runs this tool sets these, and each names a part of another repository.
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_OBJECT_DIRECTORY")
        .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_NAMESPACE");
    for setting in SETTINGS {
        git.args(["-c", setting]);
    }
    git
}

/// Runs a command to its end and gives what it prints.
fn run(command: &mut Command) -> Result<String, String> {
    let failed = |error: &dyn Display| format!("git failed: {error}");
    let output = command
        .stdin(Stdio::null())
        .output()
        .map_err(|error| failed(&error))?;
    if !output.status.success() {
        return Err(failed(&String::from_utf8_lossy(&output.stderr).trim_end()));
    }
    String::from_utf8(output.stdout).map_err(|_| "git gives a path that is not UTF-8".to_owned())
}

/// These run git, so the default tests skip them, and `just corpus` runs them.
#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::{env, process};

    use super::*;

    /// An empty folder that is removed when this is dropped.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = env::temp_dir().join(format!("ferrocup-corpus-{}-{name}", process::id()));
            fs::create_dir(&path).unwrap();
            // Not in its canonical form, which git does not take on Windows.
            Self(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            // A folder left behind is in the place for temporary files.
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Makes a repository with two commits of these files, and gives the hash of the first.
    fn repository(folder: &Path, files: &[(&str, &str)]) -> String {
        run(git(folder).args(["init", "--quiet", "--template="])).unwrap();
        for (path, text) in files {
            let path = folder.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let commit = |message: &str| {
            run(git(folder)
                .args(["-c", "user.name=a", "-c", "user.email=a@example.com"])
                .args(["-c", "commit.gpgSign=false"])
                .args(["commit", "--quiet", "--allow-empty", "--message", message]))
            .unwrap();
        };
        run(git(folder).args(["-c", "core.autocrlf=false", "add", "--all"])).unwrap();
        commit("first");
        let first = run(git(folder).args(["rev-parse", "HEAD"])).unwrap();
        commit("second");
        first.trim_end().to_owned()
    }

    fn project<'a>(repository: &'a Path, commit: &'a str) -> Project<'a> {
        Project {
            name: "a",
            repository: repository.to_str().unwrap(),
            release: "1",
            commit,
        }
    }

    #[test]
    #[ignore = "runs git"]
    fn a_commit_is_fetched_once_without_its_history() {
        let from = Folder::new("once-from");
        let to = Folder::new("once-to");
        let files = [
            ("b/B.java", "class B {}"),
            ("d.java/x.txt", ""),
            ("b.java", ""),
            ("C.java", ""),
        ];
        let first = repository(&from.0, &files);
        let project = project(&from.0, &first);
        let folder = to.0.join("a");
        assert_eq!(fetch(&project, &folder), Ok(true));
        assert_eq!(
            fs::read_to_string(folder.join("b/B.java")).unwrap(),
            "class B {}"
        );
        assert_eq!(
            java_files(&folder).unwrap(),
            ["C.java", "b.java", "b/B.java"]
        );
        let count = run(git(&folder).args(["rev-list", "--count", "--all", "HEAD"])).unwrap();
        assert_eq!(count, "1\n");

        // The second time there is nothing to fetch from.
        fs::remove_dir_all(&from.0).unwrap();
        assert_eq!(fetch(&project, &folder), Ok(false));
    }

    #[test]
    #[ignore = "runs git"]
    fn every_byte_is_kept_whatever_the_project_asks_for() {
        let from = Folder::new("bytes-from");
        let to = Folder::new("bytes-to");
        let text = "class A { // $Id$\r\n}\n";
        let attributes = "*.java text eol=crlf ident\nW.java working-tree-encoding=UTF-16\n";
        // Stored first, so that the attributes do not change what the commit has.
        let raw = [("A.java", text), ("W.java", text)];
        repository(&from.0, &raw);
        fs::write(from.0.join(".gitattributes"), attributes).unwrap();
        run(git(&from.0).args(["add", ".gitattributes"])).unwrap();
        run(git(&from.0)
            .args(["-c", "user.name=a", "-c", "user.email=a@example.com"])
            .args(["-c", "commit.gpgSign=false"])
            .args(["commit", "--quiet", "--message", "third"]))
        .unwrap();
        let commit = run(git(&from.0).args(["rev-parse", "HEAD"])).unwrap();
        let folder = to.0.join("a");
        assert_eq!(
            fetch(&project(&from.0, commit.trim_end()), &folder),
            Ok(true)
        );
        for name in ["A.java", "W.java"] {
            assert_eq!(
                fs::read_to_string(folder.join(name)).unwrap(),
                text,
                "{name}"
            );
        }
    }

    #[test]
    #[ignore = "runs git"]
    fn a_folder_in_another_state_stops_the_tool_and_stays_as_it_is() {
        let from = Folder::new("state-from");
        let to = Folder::new("state-to");
        let first = repository(&from.0, &[("A.java", "class A {}")]);
        let project_at = project(&from.0, &first);
        let refused = |project: &Project<'_>, folder: &Path, reason: &str| {
            let message = fetch(project, folder).unwrap_err();
            let shown = folder.display().to_string();
            assert!(
                message.starts_with(&shown) && message.contains(reason),
                "{message}"
            );
        };

        let empty = to.0.join("empty");
        fs::create_dir(&empty).unwrap();
        refused(&project_at, &empty, "git failed");
        assert_eq!(fs::read_dir(&empty).unwrap().count(), 0);

        let folder = to.0.join("a");
        assert_eq!(fetch(&project_at, &folder), Ok(true));
        let other = "0123456789abcdef0123456789abcdef01234567";
        refused(&project(&from.0, other), &folder, "another commit");
        fs::write(folder.join("B.java"), "class B {}").unwrap();
        refused(&project_at, &folder, "have changed");
        fs::remove_file(folder.join("B.java")).unwrap();
        assert_eq!(fetch(&project_at, &folder), Ok(false));
        fs::write(folder.join("A.java"), "class C {}").unwrap();
        refused(&project_at, &folder, "have changed");
        assert_eq!(
            fs::read_to_string(folder.join("A.java")).unwrap(),
            "class C {}"
        );
        fs::write(folder.join("A.java"), "class A {}").unwrap();
        fs::write(folder.join(".git/info/attributes"), "").unwrap();
        refused(&project_at, &folder, "attributes file");
    }

    #[test]
    #[ignore = "runs git"]
    fn a_repository_that_is_not_there_is_an_error() {
        let to = Folder::new("gone-to");
        let commit = "0123456789abcdef0123456789abcdef01234567";
        let gone = to.0.join("gone");
        let error = fetch(&project(&gone, commit), &to.0.join("a")).unwrap_err();
        assert!(error.starts_with("git failed: "), "{error}");
    }

    #[cfg(unix)]
    #[test]
    #[ignore = "runs git"]
    fn a_symbolic_link_is_no_file_of_the_corpus() {
        let from = Folder::new("link-from");
        std::os::unix::fs::symlink("A.java", from.0.join("L.java")).unwrap();
        repository(&from.0, &[("A.java", "")]);
        assert_eq!(java_files(&from.0).unwrap(), ["A.java"]);
    }
}
