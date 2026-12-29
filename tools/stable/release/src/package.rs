//! The check of the VS Code extension's package, which a packaging tool made: the Pack stage.
//!
//! The package is a `.zip` file. The system's own `unzip` opens it. What ships is compared with the
//! repository that it was made from, where the code was built, so that a file that was added, left out or
//! changed on the way is found. Of the two lists that the packaging tool writes, only what the registries
//! read as the package's identity is checked.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::{Failure, Kind, files, ready, version};

/// The folder of the extension in the repository.
const EXTENSION: &str = "editors/vscode";
/// What the registries read of the package: its name, its publisher and its version.
const LISTING: &str = "extension.vsixmanifest";
const MANIFEST: &str = "extension/package.json";
/// The code that runs.
const CODE: &str = "extension/dist/extension.cjs";

/// How a `.zip` file ends: a record of 22 bytes, whose last two are the length of a comment.
const END: &[u8] = b"PK\x05\x06";
const END_LENGTH: usize = 22;

/// The files that a package has as the repository has them, each with its path there. The code is there
/// once it is built.
const COPIED: [(&str, &str); 6] = [
    (CODE, "editors/vscode/dist/extension.cjs"),
    ("extension/LICENSE-APACHE", "LICENSE-APACHE"),
    ("extension/LICENSE-MIT", "LICENSE-MIT"),
    ("extension/NOTICES.txt", "editors/vscode/NOTICES.txt"),
    (MANIFEST, "editors/vscode/package.json"),
    ("extension/readme.md", "editors/vscode/README.md"),
];

/// The other files, which the packaging tool writes.
const MADE: [&str; 2] = ["[Content_Types].xml", LISTING];

/// The files of a package, by their names.
type Contents = BTreeMap<String, Vec<u8>>;

/// Checks a package for `version`, made from the repository at `root`. It gives the lines to print.
pub(crate) fn check(
    kind: Kind,
    version: &str,
    root: &Path,
    package: &Path,
) -> Result<Vec<String>, Failure> {
    if !version::is_version(version) {
        return Err(format!("{version:?} is not three numbers").into());
    }
    check_contents(kind, version, root, &open(package)?)
}

/// Every file of a package. It is refused when the names are not the ones that ship.
fn open(package: &Path) -> Result<Contents, Failure> {
    // `unzip` takes a file with something after its end, and other programs refuse it.
    if !ends_whole(&files::read(package)?) {
        let problem = format!("{} does not end as a .zip file does", package.display());
        return Err(problem.into());
    }
    let list = unzip(&["-Z1"], package, None)?;
    let list = String::from_utf8_lossy(&list);
    let problems = names_problems(list.lines());
    if !problems.is_empty() {
        return Err(Failure::Refused(problems));
    }
    // Each name is one of the constants here from now on, and none is there twice.
    let mut contents = Contents::new();
    for name in list.lines() {
        let bytes = unzip(&["-p"], package, Some(name))?;
        contents.insert(name.to_owned(), bytes);
    }
    Ok(contents)
}

/// Whether the last thing in a file is the end of a `.zip` file without a comment.
fn ends_whole(package: &[u8]) -> bool {
    let end = package.len().checked_sub(END_LENGTH);
    let end = end.and_then(|start| package.get(start..));
    end.is_some_and(|end| end.starts_with(END) && end.ends_with(&[0, 0]))
}

fn unzip(options: &[&str], package: &Path, name: Option<&str>) -> Result<Vec<u8>, String> {
    // A name is a pattern to `unzip`, in which a bracket starts a set of characters.
    let name = name.map(|name| name.replace('[', "\\[").replace(']', "\\]"));
    let output = Command::new("unzip")
        .args(options)
        .arg(package)
        .args(name)
        // Each of these holds options.
        .env_remove("UNZIP")
        .env_remove("UNZIPOPT")
        .env_remove("ZIPINFO")
        .env_remove("ZIPINFOOPT")
        .output()
        .map_err(|error| format!("cannot run unzip: {error}"))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        let said = [output.stdout, output.stderr].concat();
        Err(format!(
            "unzip failed for {}: {}",
            package.display(),
            String::from_utf8_lossy(&said).trim()
        ))
    }
}

/// What is wrong with the names of the files.
fn names_problems<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut missing: Vec<&str> = COPIED.iter().map(|(name, _)| *name).chain(MADE).collect();
    let mut problems = Vec::new();
    for name in names {
        match missing.iter().position(|expected| *expected == name) {
            Some(index) => {
                missing.remove(index);
            }
            None => problems.push(format!("the package holds {name:?}, which does not ship")),
        }
    }
    let missing = missing
        .iter()
        .map(|name| format!("the package has no {name}"));
    problems.extend(missing);
    problems
}

fn check_contents(
    kind: Kind,
    version: &str,
    root: &Path,
    contents: &Contents,
) -> Result<Vec<String>, Failure> {
    let held = |name: &str| contents.get(name).map_or_default(Vec::as_slice);
    let mut problems = Vec::new();
    for (name, path) in COPIED {
        if files::read(&root.join(path))? != held(name) {
            problems.push(format!("{name} of the package is not {path}"));
        }
    }

    let manifest: Value = serde_json::from_slice(held(MANIFEST)).unwrap_or_default();
    let of = |member: &str| {
        manifest
            .get(member)
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    if of("version") != version {
        problems.push(format!(
            "the version of the package is {:?}, and not {version}",
            of("version")
        ));
    }
    let listing = String::from_utf8_lossy(held(LISTING));
    for (attribute, value) in [
        ("Id", of("name")),
        ("Publisher", of("publisher")),
        ("Version", version),
    ] {
        if value.is_empty() || identity(&listing, attribute) != Some(value) {
            problems.push(format!("{LISTING} of the package has another {attribute}"));
        }
    }
    // One package serves every platform, and no release is a prerelease.
    for mark in ["TargetPlatform", "Microsoft.VisualStudio.Code.PreRelease"] {
        if listing.contains(mark) {
            problems.push(format!("{LISTING} of the package has {mark}"));
        }
    }
    // The keys decide what a person's machine runs, and the build could have changed them.
    let code = String::from_utf8_lossy(held(CODE));
    if code.contains("PRIVATE KEY") {
        problems.push(format!("{CODE} of the package holds a private key"));
    }
    let keys = ready::whole_keys(&code);
    let source = files::read(&root.join(ready::KEYS))?;
    if keys != ready::whole_keys(&String::from_utf8_lossy(&source)) {
        problems.push(format!(
            "the keys in {CODE} of the package are not the ones of {}",
            ready::KEYS
        ));
    }
    if held(CODE).is_empty() {
        problems.push(format!("{CODE} of the package is empty"));
    }
    if !problems.is_empty() {
        return Err(Failure::Refused(problems));
    }

    // A dry run goes on without two keys, and lists that.
    let mut lines = Vec::new();
    match (ready::not_two(CODE, &keys), kind) {
        (Some(problem), Kind::Release) => return Err(problem.into()),
        (Some(problem), Kind::DryRun) => {
            lines.push(format!("a release would still need: {problem}"));
        }
        (None, _) => {}
    }
    lines.push(format!("the package of {EXTENSION} is whole"));
    Ok(lines)
}

/// The value of an attribute of the one `Identity` element. It is searched for as text, so a listing in
/// which that could find another value than an XML reader does has none.
fn identity<'a>(listing: &'a str, attribute: &str) -> Option<&'a str> {
    let (_, after) = listing.split_once("<Identity")?;
    if after.contains("<Identity") || listing.contains("<!--") {
        return None;
    }
    let (element, _) = after.split_once('>')?;
    if element.contains('\'') {
        return None;
    }
    // The space keeps `Id` from being found at the end of another name.
    let element = format!(" {element}");
    let start = element.find(&format!(" {attribute}=\""))? + attribute.len() + 2;
    let value = after.get(start..)?;
    value.split_once('"').map(|(value, _)| value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ready::tests::a_key;
    use crate::testing::Folder;

    const VERSION: &str = "1.2.0";

    /// A repository, and the files of a package that was made from it.
    struct Made {
        root: Folder,
        contents: Contents,
    }

    impl Made {
        fn new() -> Self {
            Self::with_keys(&[a_key('A'), a_key('B')])
        }

        fn with_keys(keys: &[String]) -> Self {
            let root = Folder::new();
            let mut contents = Contents::new();
            for (name, path) in COPIED.into_iter().filter(|(name, _)| *name != CODE) {
                let text = if name == MANIFEST {
                    r#"{"name": "cup", "publisher": "maker", "version": "1.2.0"}"#.to_owned()
                } else {
                    format!("{path}\n")
                };
                root.file(path, &text);
                contents.insert(name.to_owned(), text.into_bytes());
            }
            root.file(
                ready::KEYS,
                format!("const KEYS = [`{}`];", keys.join("`, `")),
            );
            // A bundler may write a line feed in either form, and the code looks for the first line.
            let code = format!(
                "x.startsWith(\"-----BEGIN PUBLIC KEY-----\"); keys = [\"{}\"];",
                keys.join("\", \"").replace('\n', "\\n")
            );
            contents.insert("[Content_Types].xml".to_owned(), b"<Types/>".to_vec());
            let mut made = Self { root, contents };
            made.code(&code);
            made.listing(r#"Language="en-US" Id="cup" Version="1.2.0" Publisher="maker""#);
            made
        }

        /// The code as it was built, and as it was packed.
        fn code(&mut self, text: &str) {
            self.root.file("editors/vscode/dist/extension.cjs", text);
            self.contents.insert(CODE.to_owned(), text.into());
        }

        fn listing(&mut self, attributes: &str) {
            let text = format!("<Metadata>\n<Identity {attributes} />\n</Metadata>");
            self.contents.insert(LISTING.to_owned(), text.into_bytes());
        }

        fn check(&self, kind: Kind) -> Result<Vec<String>, Failure> {
            check_contents(kind, VERSION, self.root.path(), &self.contents)
        }

        /// Neither kind of run takes the package, and each says so.
        fn refuses(&self, problem: &str) {
            for kind in [Kind::DryRun, Kind::Release] {
                let Err(Failure::Refused(problems)) = self.check(kind) else {
                    panic!("{problem}: it was taken");
                };
                let all = problems.join("\n");
                assert!(all.contains(problem), "{problem}: {all}");
            }
        }
    }

    #[test]
    fn a_package_of_the_commit_passes() {
        for kind in [Kind::DryRun, Kind::Release] {
            let lines = Made::new().check(kind).unwrap();
            assert_eq!(lines, ["the package of editors/vscode is whole"]);
        }
    }

    #[test]
    fn a_file_too_many_or_too_few_is_refused() {
        let all: Vec<&str> = COPIED.iter().map(|(name, _)| *name).chain(MADE).collect();
        assert_eq!(names_problems(all.iter().copied()), [""; 0]);
        for (index, name) in all.iter().enumerate() {
            let mut fewer = all.clone();
            fewer.remove(index);
            let missing = format!("the package has no {name}");
            assert_eq!(names_problems(fewer.into_iter()), [missing]);
            // The same name twice: which of the two would be unpacked is not known.
            let twice = names_problems(all.iter().copied().chain([*name]));
            assert_eq!(twice.len(), 1, "{twice:?}");
        }
        for name in [
            "extension/dist/extension.cjs.map",
            "extension/.env",
            "extension/src/keys.ts",
            "extension/../LICENSE-MIT",
            "",
        ] {
            let problems = names_problems(all.iter().copied().chain([name]));
            let expected = format!("the package holds {name:?}, which does not ship");
            assert_eq!(problems, [expected]);
        }
    }

    #[test]
    fn a_file_that_is_not_the_one_of_the_repository_is_refused() {
        for (name, path) in COPIED {
            let mut made = Made::new();
            made.contents.get_mut(name).unwrap().push(b' ');
            made.refuses(&format!("{name} of the package is not {path}"));
        }
    }

    #[test]
    fn a_package_for_one_platform_or_a_prerelease_is_refused() {
        let identity = r#"Id="cup" Version="1.2.0" Publisher="maker""#;
        let mut made = Made::new();
        made.listing(&format!(r#"{identity} TargetPlatform="linux-x64""#));
        made.refuses("has TargetPlatform");
        let property = r#"<Property Id="Microsoft.VisualStudio.Code.PreRelease" Value="true" />"#;
        made.listing(&format!("{identity} />{property}<Other"));
        made.refuses("has Microsoft.VisualStudio.Code.PreRelease");
    }

    #[test]
    fn another_version_name_or_publisher_is_refused() {
        let mut made = Made::new();
        for (attributes, problem) in [
            (
                r#"Id="cup" Version="1.2.1" Publisher="maker""#,
                "another Version",
            ),
            (
                r#"Id="cap" Version="1.2.0" Publisher="maker""#,
                "another Id",
            ),
            (
                r#"Id="cup" Version="1.2.0" Publisher="other""#,
                "another Publisher",
            ),
            (r#"Id="cup" Version="1.2.0""#, "another Publisher"),
            (
                r#"OtherId="cup" Version="1.2.0" Publisher="maker""#,
                "another Id",
            ),
            (
                r#"Id="cup" Version="1.2.0" Publisher="maker" /><Identity Id="cap""#,
                "another Id",
            ),
            // What an XML reader does not see, or takes for the value of another attribute.
            (
                r#"Id="cup" Version="1.2.0" Publisher="maker" /><!-- "#,
                "another Id",
            ),
            (
                r#"X=' Id="cup" ' Id="cap" Version="1.2.0" Publisher="maker""#,
                "another Id",
            ),
        ] {
            made.listing(attributes);
            made.refuses(problem);
        }
        // The commit and the package agree on another version than the one that is released.
        let mut made = Made::new();
        let text = r#"{"name": "cup", "publisher": "maker", "version": "1.1.0"}"#;
        made.root.file("editors/vscode/package.json", text);
        made.contents.insert(MANIFEST.to_owned(), text.into());
        made.refuses("the version of the package is \"1.1.0\", and not 1.2.0");
        // The commit and the package agree on no name.
        let mut made = Made::new();
        let text = r#"{"publisher": "maker", "version": "1.2.0"}"#;
        made.root.file("editors/vscode/package.json", text);
        made.contents.insert(MANIFEST.to_owned(), text.into());
        made.listing(r#"Id="" Version="1.2.0" Publisher="maker""#);
        made.refuses("another Id");
    }

    #[test]
    fn the_code_holds_the_keys_of_the_commit_and_no_private_one() {
        let [one, other, third] = ['A', 'B', 'C'].map(a_key);
        let mut made = Made::new();
        for keys in [
            String::new(),
            one.clone(),
            format!("{other}{one}"),
            format!("{one}{third}"),
            format!("{one}{other}{third}"),
        ] {
            made.code(&keys);
            made.refuses("the keys in extension/dist/extension.cjs of the package are not");
        }
        let code = format!("{one}{other}-----BEGIN PRIVATE KEY-----");
        made.code(&code);
        made.refuses("holds a private key");
        let mut made = Made::with_keys(&[]);
        made.code("");
        made.refuses("is empty");
    }

    #[test]
    fn only_a_dry_run_takes_a_package_without_two_keys() {
        for keys in [vec![], vec![a_key('A')], vec![a_key('A'), a_key('A')]] {
            let made = Made::with_keys(&keys);
            let problem = "extension/dist/extension.cjs does not hold two different public keys";
            assert_eq!(
                made.check(Kind::Release),
                Err(Failure::Refused(vec![problem.to_owned()]))
            );
            assert_eq!(
                made.check(Kind::DryRun).unwrap(),
                [
                    &format!("a release would still need: {problem}"),
                    "the package of editors/vscode is whole"
                ]
            );
        }
    }

    /// The runners for Windows have no `zip`, and only Linux checks a package of a release.
    #[cfg(unix)]
    mod with_zip {
        use super::*;

        /// Packs the files, and a file more when there is one.
        fn zip(made: &Made, more: Option<&str>) -> (Folder, std::path::PathBuf) {
            let folder = Folder::new();
            for (name, bytes) in &made.contents {
                folder.file(&format!("in/{name}"), bytes);
            }
            if let Some(name) = more {
                folder.file(&format!("in/{name}"), "more");
            }
            let package = folder.path().join("a package.vsix");
            let output = Command::new("zip")
                .args(["-q", "-r", "-D", "-X"])
                .arg(&package)
                .arg(".")
                .current_dir(folder.path().join("in"))
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            (folder, package)
        }

        #[test]
        fn a_package_is_opened_and_checked() {
            let made = Made::new();
            let (_folder, package) = zip(&made, None);
            assert_eq!(open(&package).unwrap(), made.contents);
            let root = made.root.path();
            assert!(check(Kind::Release, VERSION, root, &package).is_ok());
            assert!(check(Kind::Release, "1.2.1", root, &package).is_err());
            let error = check(Kind::Release, "1.2", root, &package).unwrap_err();
            let problem = "\"1.2\" is not three numbers".to_owned();
            assert_eq!(error, Failure::Refused(vec![problem]));
        }

        #[test]
        fn a_package_with_a_file_more_is_refused() {
            let (_folder, package) = zip(&Made::new(), Some("extension/more.txt"));
            let problem = "the package holds \"extension/more.txt\", which does not ship";
            assert_eq!(
                open(&package),
                Err(Failure::Refused(vec![problem.to_owned()]))
            );
        }

        #[test]
        fn what_is_no_whole_package_is_refused() {
            let (folder, package) = zip(&Made::new(), None);
            let whole = std::fs::read(&package).unwrap();
            folder.file("no.vsix", "no package");
            folder.file("more.vsix", [&whole[..], b"more"].concat());
            // The end alone, which names a list of files that is not there.
            folder.file("end.vsix", &whole[whole.len() - END_LENGTH..]);
            for (name, problem) in [
                ("missing.vsix", "missing.vsix"),
                ("no.vsix", "does not end as a .zip file does"),
                ("more.vsix", "does not end as a .zip file does"),
                ("end.vsix", "unzip failed for"),
            ] {
                let error = format!("{:?}", open(&folder.path().join(name)).unwrap_err());
                assert!(error.contains(problem), "{name}: {error}");
            }
        }
    }
}
