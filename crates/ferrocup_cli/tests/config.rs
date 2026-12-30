//! `ferr config`, run as a person runs it in a folder made for the test. The snapshots are the same
//! on every platform.
#![expect(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::needless_raw_string_hashes,
    reason = "tests start the binary and make the files that it reads, and expect-test writes every snapshot with hashes"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use expect_test::{Expect, expect};
use ferrocup_config::{FERROCUP_VERSION, Settings, read};
use ferrocup_text::SourceText;
use toml::de::DeTable;

/// What is printed for a `formatter` table that sets nothing. It stands whole here, and the
/// snapshots have [`OPTIONS_HIDDEN`] in its place.
const OPTIONS: &str = "\
[formatter]
indent-width = 2 # default
line-width = 100 # default
line-ending = \"lf\" # default
sort-imports = true # default
remove-unused-imports = true # default
reorder-modifiers = true # default
reflow-long-strings = true # default
format-doc-comments = true # default
remove-redundant-semicolons = true # default
remove-empty-annotation-parentheses = true # default
remove-lambda-parameter-parentheses = true # default
sort-module-directives = true # default
add-braces = true # default
uppercase-long-suffix = true # default
sort-doc-tags = true # default
off-marker = \"@formatter:off\" # default
on-marker = \"@formatter:on\" # default
";

const OPTIONS_HIDDEN: &str = "[formatter] (17 defaults)\n";

/// A folder that is removed when this is dropped.
struct Project {
    folder: PathBuf,
}

impl Project {
    /// A folder with nothing in it but a `.git`, so that no `.gitignore` file above it is read.
    fn without_settings() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "config-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        fs::create_dir_all(folder.join(".git")).unwrap();
        // `ferr` shows the current folder as the system gives it, and that is another path than
        // this one where a folder above it is a link. On Windows the form that the system gives is
        // one that no person writes, and is not asked for.
        #[cfg(unix)]
        let folder = fs::canonicalize(folder).unwrap();
        Self { folder }
    }

    /// The same with a `ferrocup.toml` that sets the two required keys and then `more`.
    fn new(more: &str) -> Self {
        let project = Self::without_settings();
        project.file("ferrocup.toml", &toml(more));
        project
    }

    /// Writes a file, and makes the folders above it.
    fn file(&self, path: &str, text: &str) {
        let path = self.folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn folder(&self, path: &str) {
        fs::create_dir_all(self.folder.join(path)).unwrap();
    }

    /// Makes `link` a symbolic link to the file `target`, a path from the folder of the link.
    fn link(&self, link: &str, target: &str) {
        let link = self.folder.join(link);
        #[cfg(unix)]
        std::os::unix::fs::symlink(target, link).unwrap();
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(target.replace('/', "\\"), link).unwrap();
    }

    /// Runs `ferr config` in the folder `from`, and gives its exit code and what it wrote to each
    /// stream, without what differs between two runs or two versions.
    fn run_in(&self, from: &str, arguments: &[&str]) -> (i32, String, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_ferr"))
            .arg("config")
            .args(arguments)
            .current_dir(self.folder.join(from))
            .env_remove("NO_COLOR")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = |bytes| String::from_utf8(bytes).unwrap();
        let (stdout, stderr) = (text(output.stdout), text(output.stderr));
        if output.status.success() {
            check_read_back(&stdout);
        } else {
            assert_eq!(stdout, "");
        }
        let folder = self.folder.to_str().unwrap().replace('\\', "/");
        let hide = |text: String| {
            text.replace(&folder, "FOLDER")
                .replace(FERROCUP_VERSION, "VERSION")
                .replace(OPTIONS, OPTIONS_HIDDEN)
        };
        (output.status.code().unwrap(), hide(stdout), hide(stderr))
    }

    #[track_caller]
    fn check_in(&self, from: &str, arguments: &[&str], expected: &Expect) {
        let (exit, stdout, stderr) = self.run_in(from, arguments);
        expected.assert_eq(&format!(
            "exit code: {exit}\n--- standard output\n{stdout}--- standard error\n{stderr}"
        ));
    }

    #[track_caller]
    fn check(&self, arguments: &[&str], expected: &Expect) {
        self.check_in("", arguments, expected);
    }

    /// The lines of the header for a path, after the first two, which name files.
    fn left_out(&self, path: &str) -> String {
        let (exit, stdout, _) = self.run_in("", &[path]);
        assert_eq!(exit, 0, "{path}");
        let lines = stdout.lines().skip(2).take_while(|line| !line.is_empty());
        lines.flat_map(|line| [line, "\n"]).collect()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        // A test that failed must show its own failure, and not one of this.
        drop(fs::remove_dir_all(&self.folder));
    }
}

fn toml(more: &str) -> String {
    format!("java-version = 17\nferrocup-version = \"{FERROCUP_VERSION}\"\n{more}")
}

/// The settings in a text, which must have no mistake.
fn settings(text: &str) -> Settings {
    let source = SourceText::from_string(text.to_owned()).unwrap();
    let file = read(&source);
    assert_eq!(file.problems(), []);
    file.settings().unwrap().clone()
}

/// Checks that an answer is a `ferrocup.toml` that sets what was printed, and that each line of its
/// header is TOML behind a `# `.
#[track_caller]
fn check_read_back(answer: &str) {
    let (header, body) = answer.split_once("\n\n").unwrap();
    // Every key is set now, so no value is marked as a default.
    let again = settings(answer).to_toml();
    assert_eq!(again, body.replace(" # default\n", "\n"));
    let mut names = Vec::new();
    for line in header.lines() {
        let line = line.strip_prefix("# ").unwrap();
        let table = DeTable::parse(line).unwrap();
        assert_eq!(table.get_ref().len(), 1);
        let (name, _) = table.get_ref().iter().next().unwrap();
        names.push(name.get_ref().to_string());
    }
    assert!(names.starts_with(&["path", "settings-from", "left-out"].map(str::to_owned)));
}

#[test]
fn a_file_and_a_folder() {
    let project = Project::new("exclude = [\"/gen/\"]\n");
    project.file("src/A.java", "");
    project.check(
        &["src/A.java"],
        &expect![[r#"
            exit code: 0
            --- standard output
            # path = "src/A.java"
            # settings-from = "ferrocup.toml"
            # left-out = false

            java-version = 17
            include = ["*.java"] # default
            exclude = ["/gen/"]
            ferrocup-version = "VERSION"

            [formatter] (17 defaults)
            --- standard error
        "#]],
    );
    // A folder has no `include` to ask. The settings are the ones that apply in it.
    project.file("src/ferrocup.toml", &toml("include = [\"A.java\"]\n"));
    project.check(
        &["src"],
        &expect![[r#"
            exit code: 0
            --- standard output
            # path = "src"
            # settings-from = "src/ferrocup.toml"
            # left-out = false

            java-version = 17
            include = ["A.java"]
            exclude = [] # default
            ferrocup-version = "VERSION"

            [formatter] (17 defaults)
            --- standard error
        "#]],
    );
}

#[test]
fn the_options_of_the_formatter() {
    let project = Project::new(
        "[formatter]\non-marker = \"@format \\\"on\\\"\"\nline-width = 0x78\nindent-width = 2\n\
         add-braces = false\nline-ending = 'crlf'\n",
    );
    project.check(
        &["A.java"],
        &expect![[r#"
        exit code: 0
        --- standard output
        # path = "A.java"
        # settings-from = "ferrocup.toml"
        # left-out = false

        java-version = 17
        include = ["*.java"] # default
        exclude = [] # default
        ferrocup-version = "VERSION"

        [formatter]
        indent-width = 2
        line-width = 120
        line-ending = "crlf"
        sort-imports = true # default
        remove-unused-imports = true # default
        reorder-modifiers = true # default
        reflow-long-strings = true # default
        format-doc-comments = true # default
        remove-redundant-semicolons = true # default
        remove-empty-annotation-parentheses = true # default
        remove-lambda-parameter-parentheses = true # default
        sort-module-directives = true # default
        add-braces = false
        uppercase-long-suffix = true # default
        sort-doc-tags = true # default
        off-marker = "@formatter:off" # default
        on-marker = "@format \"on\""
        --- standard error
    "#]],
    );
}

#[test]
fn an_option_of_the_formatter_with_a_mistake() {
    let project = Project::new(
        "[formatter]\nindent-width = 0\nline-ending = \"LF\"\nadd-brace = false\n\
         on-marker = \"@formatter:off\"\n",
    );
    project.check(&["A.java"], &expect![[r#"
        exit code: 2
        --- standard output
        --- standard error
        ferrocup.toml:4:16: error: `indent-width` must be from 1 to 16, and this is `0`
          |
        4 | indent-width = 0
          |                ^
          = help: write it as in `indent-width = 2`

        ferrocup.toml:5:15: error: `line-ending` must be `"lf"`, `"crlf"` or `"cr"`, and this is `"LF"`
          |
        5 | line-ending = "LF"
          |               ^^^^
          = help: `"lf"` is a line feed, `"crlf"` a carriage return and a line feed, and `"cr"` a carriage return

        ferrocup.toml:6:1: error: unknown key `add-brace` in the table `formatter`
          |
        6 | add-brace = false
          | ^^^^^^^^^
          = help: the closest known key is `add-braces`

        ferrocup.toml:7:13: error: `on-marker` is `@formatter:off`, the same as the default of `off-marker`
          |
        7 | on-marker = "@formatter:off"
          |             ^^^^^^^^^^^^^^^^
          = help: one turns formatting off and the other turns it on, so give each its own text
    "#]]);
}

#[test]
fn no_path_is_the_current_folder() {
    let project = Project::new("");
    project.folder("src");
    project.check_in(
        "src",
        &[],
        &expect![[r#"
            exit code: 0
            --- standard output
            # path = "."
            # settings-from = "FOLDER/ferrocup.toml"
            # left-out = false

            java-version = 17
            include = ["*.java"] # default
            exclude = [] # default
            ferrocup-version = "VERSION"

            [formatter] (17 defaults)
            --- standard error
        "#]],
    );
    assert_eq!(project.run_in("src", &[]), project.run_in("src", &["."]));
}

#[test]
fn a_path_outside_the_current_folder_is_shown_in_full() {
    let project = Project::new("");
    project.folder("src");
    project.check_in(
        "src",
        &["../A.java"],
        &expect![[r#"
            exit code: 0
            --- standard output
            # path = "FOLDER/A.java"
            # settings-from = "FOLDER/ferrocup.toml"
            # left-out = false

            java-version = 17
            include = ["*.java"] # default
            exclude = [] # default
            ferrocup-version = "VERSION"

            [formatter] (17 defaults)
            --- standard error
        "#]],
    );
}

#[test]
fn a_path_where_nothing_is() {
    let project = Project::new("exclude = [\"/new/\"]\n");
    // It is a file, unless it is written as a folder.
    assert_eq!(
        project.left_out("other"),
        "# left-out = true\n# left-out-by-configuration = { key = \"include\" }\n"
    );
    for folder in ["other/", "other/.", "other/a/.."] {
        assert_eq!(project.left_out(folder), "# left-out = false\n");
    }
    assert_eq!(
        project.left_out("new/"),
        "# left-out = true\n# left-out-by-configuration = { key = \"exclude\", pattern = \"/new/\" }\n"
    );
    // Below a file there is nothing either.
    assert_eq!(
        project.left_out("ferrocup.toml/A.java"),
        "# left-out = false\n"
    );
    // A file that exists stays one.
    project.file("A.java", "");
    assert_eq!(project.left_out("A.java/"), project.left_out("A.java"));
}

#[test]
fn a_link_is_what_it_leads_to_at_its_own_place() {
    let project = Project::new("exclude = [\"/a/\"]\n");
    project.file("a/A.java", "");
    project.file("a/ferrocup.toml", "");
    project.folder("b");
    project.link("b/B.java", "../a/A.java");
    assert_eq!(project.left_out("b/B.java"), "# left-out = false\n");
    // One that leads nowhere is a file, so `include` is asked.
    project.link("b/C.txt", "nothing");
    assert_eq!(
        project.left_out("b/C.txt"),
        "# left-out = true\n# left-out-by-configuration = { key = \"include\" }\n"
    );
}

/// The system does not say what such links lead to. Windows needs a right to make a link.
#[cfg(unix)]
#[test]
fn links_that_lead_in_a_circle_cannot_be_used() {
    let project = Project::new("");
    project.link("a.java", "b.java");
    project.link("b.java", "a.java");
    project.check(
        &["a.java"],
        &expect![[r#"
        exit code: 2
        --- standard output
        --- standard error
        a.java: error: cannot use this path: the system reports an error
    "#]],
    );
    project.check(
        &["a.java/B.java"],
        &expect![[r#"
        exit code: 2
        --- standard output
        --- standard error
        a.java/B.java: error: cannot use this path: the system reports an error
    "#]],
    );
}

#[cfg(unix)]
#[test]
fn a_ferrocup_toml_that_may_not_be_read_is_an_error() {
    use std::os::unix::fs::PermissionsExt;
    let project = Project::new("");
    let settings = project.folder.join("ferrocup.toml");
    fs::set_permissions(&settings, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read(&settings).is_ok() {
        // Permissions hold nothing back from the user that owns the system.
        return;
    }
    project.check(
        &["A.java"],
        &expect![[r#"
        exit code: 2
        --- standard output
        --- standard error
        ferrocup.toml: error: cannot read this `ferrocup.toml`: permission is denied
    "#]],
    );
}

#[test]
fn a_path_that_is_left_out() {
    let project = Project::new("exclude = [\"b/\", \"/both/\"]\n");
    project.file(".gitignore", "# made by the build\n\n/a/\n/both/\n");
    project.file("c/.gitignore", "*.java\n!A.java\n");
    project.check(
        &["both/A.java"],
        &expect![[r#"
            exit code: 0
            --- standard output
            # path = "both/A.java"
            # settings-from = "ferrocup.toml"
            # left-out = true
            # left-out-by-gitignore = { file = ".gitignore", line = 4, pattern = "/both/" }
            # left-out-by-configuration = { key = "exclude", pattern = "/both/" }

            java-version = 17
            include = ["*.java"] # default
            exclude = ["b/", "/both/"]
            ferrocup-version = "VERSION"

            [formatter] (17 defaults)
            --- standard error
        "#]],
    );
    let lines: String = ["a/A.java", "b/A.java", "notes.txt", "c/A.java", "c/B.java"]
        .map(|path| format!("{path}\n{}", project.left_out(path)))
        .concat();
    expect![[r#"
        a/A.java
        # left-out = true
        # left-out-by-gitignore = { file = ".gitignore", line = 3, pattern = "/a/" }
        b/A.java
        # left-out = true
        # left-out-by-configuration = { key = "exclude", pattern = "b/" }
        notes.txt
        # left-out = true
        # left-out-by-configuration = { key = "include" }
        c/A.java
        # left-out = false
        c/B.java
        # left-out = true
        # left-out-by-gitignore = { file = "c/.gitignore", line = 1, pattern = "*.java" }
    "#]]
    .assert_eq(&lines);
}

#[test]
fn a_path_in_a_nested_repository() {
    let project = Project::new("");
    project.file(".gitignore", "*.java\n");
    project.folder("lib/.git");
    // The settings above the root still apply, and the `.gitignore` file above it does not.
    project.check(
        &["lib/A.java"],
        &expect![[r#"
            exit code: 0
            --- standard output
            # path = "lib/A.java"
            # settings-from = "ferrocup.toml"
            # left-out = false

            java-version = 17
            include = ["*.java"] # default
            exclude = [] # default
            ferrocup-version = "VERSION"

            [formatter] (17 defaults)
            --- standard error
        "#]],
    );
}

/// A name can hold a line feed, and Windows has no such name.
#[cfg(unix)]
#[test]
fn a_name_with_a_line_ending_stays_on_one_line_of_a_note() {
    // Asked from the folder above, so that the files a note names are shown with the name too.
    let project = Project::without_settings();
    project.file("w\nx/ferrocup.toml", &toml("exclude = [\"gen/\"]\n"));
    project.file("w\nx/.gitignore", "/o\rut/\n");
    project.file("w\nx/A.java", "");
    project.link("w\nx/L.java", "A.java");
    project.folder("w\nx/o\rut/clone/.git");
    project.file("w\nx/o\rut/clone/A.java", "");
    project.file("w\nx/gen/sub/ferrocup.toml", &toml(""));
    project.file("w\nx/gen/sub/A.java", "");
    project.check(&["w\nx/L.java"], &expect![[r#"
        exit code: 0
        --- standard output
        # path = "w\u000Ax/L.java"
        # settings-from = "w\u000Ax/ferrocup.toml"
        # left-out = false

        java-version = 17
        include = ["*.java"] # default
        exclude = ["gen/"]
        ferrocup-version = "VERSION"

        [formatter] (17 defaults)
        --- standard error
        w<U+000A>x/L.java: warning: Ferrocup does not reach this path when it searches the folder `.`
          = note: a search passes over symbolic links, and `w<U+000A>x/L.java` is one
    "#]]);
    project.check(&["w\nx/o\rut/clone/A.java"], &expect![[r#"
        exit code: 0
        --- standard output
        # path = "w\u000Ax/o\u000Dut/clone/A.java"
        # settings-from = "w\u000Ax/ferrocup.toml"
        # left-out = false

        java-version = 17
        include = ["*.java"] # default
        exclude = ["gen/"]
        ferrocup-version = "VERSION"

        [formatter] (17 defaults)
        --- standard error
        w<U+000A>x/o<U+000D>ut/clone/A.java: warning: Ferrocup does not reach this path when it searches the folder `.`
          = note: a search does not enter `w<U+000A>x/o<U+000D>ut`, because line 1 of `w<U+000A>x/.gitignore` ignores it: `/o<U+000D>ut/`
    "#]]);
    project.check(&["w\nx/gen/sub/A.java"], &expect![[r#"
        exit code: 0
        --- standard output
        # path = "w\u000Ax/gen/sub/A.java"
        # settings-from = "w\u000Ax/gen/sub/ferrocup.toml"
        # left-out = false

        java-version = 17
        include = ["*.java"] # default
        exclude = [] # default
        ferrocup-version = "VERSION"

        [formatter] (17 defaults)
        --- standard error
        w<U+000A>x/gen/sub/A.java: warning: Ferrocup does not reach this path when it searches the folder `.`
          = note: a search does not enter `w<U+000A>x/gen`, because `exclude` in `w<U+000A>x/ferrocup.toml` matches it: `gen/`
    "#]]);
    let ignored = Project::without_settings();
    ignored.file("w\nx/.gitignore", "a\rb/\n");
    ignored.check(&["w\nx/a\rb/A.java"], &expect![[r#"
        exit code: 2
        --- standard output
        --- standard error
        w<U+000A>x/a<U+000D>b/A.java: error: no `ferrocup.toml` is at or above this path
          = help: create one in the top folder of the project, with the lines `java-version = 17` and `ferrocup-version = "VERSION"`
          = note: line 1 of `w<U+000A>x/.gitignore` ignores this path: `a<U+000D>b/`
    "#]]);
}

#[test]
fn a_file_that_a_search_does_not_reach() {
    let project = Project::new("exclude = [\"gen/\", \"/both/\"]\n");
    project.file(".gitignore", "# made by the build\n/out/\n/both/\n");
    project.file("src/A.java", "");
    project.file("src/B.txt", "");
    project.file(".git/A.java", "");
    for clone in ["out/clone", "both/clone"] {
        project.folder(&format!("{clone}/.git"));
        project.file(&format!("{clone}/A.java"), "");
    }
    for nested in ["gen/sub", "both/clone"] {
        project.file(&format!("{nested}/ferrocup.toml"), &toml(""));
        project.file(&format!("{nested}/A.java"), "");
    }
    project.link("L.java", "src/A.java");
    project.link("L.txt", "src/B.txt");
    // The answer and the exit code are the ones of any other file.
    project.check(
        &["L.java"],
        &expect![[r#"
        exit code: 0
        --- standard output
        # path = "L.java"
        # settings-from = "ferrocup.toml"
        # left-out = false

        java-version = 17
        include = ["*.java"] # default
        exclude = ["gen/", "/both/"]
        ferrocup-version = "VERSION"

        [formatter] (17 defaults)
        --- standard error
        L.java: warning: Ferrocup does not reach this path when it searches the folder `.`
          = note: a search passes over symbolic links, and `L.java` is one
    "#]],
    );
    let missed: String = [
        ".git/A.java",
        "out/clone/A.java",
        "gen/sub/A.java",
        "both/clone/A.java",
    ]
    .map(|path| {
        assert_eq!(project.left_out(path), "# left-out = false\n");
        project.run_in("", &[path]).2
    })
    .join("\n");
    expect![[r#"
        .git/A.java: warning: Ferrocup does not reach this path when it searches the folder `.`
          = note: a search does not enter a `.git` folder, and `.git` is one

        out/clone/A.java: warning: Ferrocup does not reach this path when it searches the folder `.`
          = note: a search does not enter `out`, because line 2 of `.gitignore` ignores it: `/out/`

        gen/sub/A.java: warning: Ferrocup does not reach this path when it searches the folder `.`
          = note: a search does not enter `gen`, because `exclude` in `ferrocup.toml` matches it: `gen/`

        both/clone/A.java: warning: Ferrocup does not reach this path when it searches the folder `.`
          = note: a search does not enter `both`, because line 3 of `.gitignore` ignores it: `/both/`
          = note: a search does not enter `both`, because `exclude` in `ferrocup.toml` matches it: `/both/`
    "#]].assert_eq(&missed);
    // From another folder, the search is one of the folder that the settings come from.
    let (exit, _, stderr) = project.run_in("src", &["../out/clone/A.java"]);
    assert_eq!(exit, 0);
    expect![[r#"
        FOLDER/out/clone/A.java: warning: Ferrocup does not reach this path when it searches the folder `FOLDER`
          = note: a search does not enter `FOLDER/out`, because line 2 of `FOLDER/.gitignore` ignores it: `/out/`
    "#]].assert_eq(&stderr);
    // A search finds the file, it is left out, it is a folder, or nothing is there.
    for path in [
        "src/A.java",
        "L.txt",
        "out/A.java",
        "out/clone",
        ".git/",
        "out/clone/New.java",
    ] {
        let (exit, _, stderr) = project.run_in("", &[path]);
        assert_eq!((exit, stderr.as_str()), (0, ""), "{path}");
    }
    let (exit, _, stderr) = project.run_in("out/clone", &["A.java"]);
    assert_eq!((exit, stderr.as_str()), (0, ""));
}

#[test]
fn a_file_in_a_linked_folder() {
    let project = Project::new("");
    project.file("src/A.java", "");
    #[cfg(unix)]
    project.link("l", "src");
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir("src", project.folder.join("l")).unwrap();
    let (exit, _, stderr) = project.run_in("", &["l/A.java"]);
    assert_eq!(exit, 0);
    expect![[r#"
        l/A.java: warning: Ferrocup does not reach this path when it searches the folder `.`
          = note: a search passes over symbolic links, and `l` is one
    "#]]
    .assert_eq(&stderr);
}

#[test]
fn what_a_search_reaches_is_not_said_without_an_answer() {
    let project = Project::new("");
    project.file("a/A.java", "");
    project.file("a/ferrocup.toml", "java-version = 17\n");
    project.link("a/L.java", "A.java");
    project.check(
        &["a/L.java"],
        &expect![[r#"
        exit code: 2
        --- standard output
        --- standard error
        a/ferrocup.toml: error: `ferrocup-version` is missing
          = help: add it above the first table, such as `ferrocup-version = "VERSION"`
    "#]],
    );
}

#[test]
fn a_list_that_has_no_say_in_the_answer_gives_no_warning() {
    let project = Project::new("");
    project.file("lines", "");
    project.link(".gitignore", "lines");
    project.folder("clone/.git");
    project.file("clone/A.java", "");
    let (exit, _, stderr) = project.run_in("", &["clone/A.java"]);
    assert_eq!((exit, stderr.as_str()), (0, ""));
}

#[test]
fn text_that_a_terminal_would_obey_is_escaped() {
    let project = Project::new("exclude = [\"a\\\"\", \"/\\u202E/\"]\n");
    project.check(
        &["\u{202E}\u{E9}.java"],
        &expect![[r#"
            exit code: 0
            --- standard output
            # path = "\u202Eé.java"
            # settings-from = "ferrocup.toml"
            # left-out = false

            java-version = 17
            include = ["*.java"] # default
            exclude = ["a\"", "/\u202E/"]
            ferrocup-version = "VERSION"

            [formatter] (17 defaults)
            --- standard error
        "#]],
    );
    project.check(
        &["\u{202E}/"],
        &expect![[r#"
            exit code: 0
            --- standard output
            # path = "\u202E"
            # settings-from = "ferrocup.toml"
            # left-out = true
            # left-out-by-configuration = { key = "exclude", pattern = "/\u202E/" }

            java-version = 17
            include = ["*.java"] # default
            exclude = ["a\"", "/\u202E/"]
            ferrocup-version = "VERSION"

            [formatter] (17 defaults)
            --- standard error
        "#]],
    );
}

#[test]
fn a_path_with_no_settings() {
    // No folder above the ones of the tests has a `ferrocup.toml`.
    let project = Project::without_settings();
    project.file(".gitignore", "\n/gen/\n");
    project.check(&["A.java"], &expect![[r#"
        exit code: 2
        --- standard output
        --- standard error
        A.java: error: no `ferrocup.toml` is at or above this path
          = help: create one in the top folder of the project, with the lines `java-version = 17` and `ferrocup-version = "VERSION"`
    "#]]);
    project.check(&["gen/A.java"], &expect![[r#"
        exit code: 2
        --- standard output
        --- standard error
        gen/A.java: error: no `ferrocup.toml` is at or above this path
          = help: create one in the top folder of the project, with the lines `java-version = 17` and `ferrocup-version = "VERSION"`
          = note: line 2 of `.gitignore` ignores this path: `/gen/`
    "#]]);
}

#[test]
fn a_ferrocup_toml_with_very_many_problems_shows_the_first() {
    let project = Project::new(&format!("exclude = [{}]\n", "'', ".repeat(250)));
    let (exit, stdout, stderr) = project.run_in("", &["A.java"]);
    assert_eq!((exit, stdout.as_str()), (2, ""));
    assert_eq!(stderr.matches(": error: ").count(), 101);
    let last = "\n\nferrocup.toml: error: 150 more problems are not shown\n";
    assert!(stderr.ends_with(last), "{stderr}");
}

#[test]
fn a_ferrocup_toml_with_mistakes_is_told_whole() {
    let project = Project::new("exclud = []\n");
    project.file(
        "ferrocup.toml",
        "java-version = 7\nexclud = []\nferrocup-version = \"1\"\ninclude = [\"\", 1]\n",
    );
    project.file(".gitignore", "*.java\n");
    project.check(&["A.java"], &expect![[r#"
        exit code: 2
        --- standard output
        --- standard error
        ferrocup.toml:1:16: error: `java-version` is `7`, and Java 8 is the oldest version that Ferrocup reads
          |
        1 | java-version = 7
          |                ^
          = help: the versions are 8 to 27, such as `java-version = 17`

        ferrocup.toml:2:1: error: unknown key `exclud`
          |
        2 | exclud = []
          | ^^^^^^
          = help: the closest known key is `exclude`

        ferrocup.toml:3:20: error: `ferrocup-version` must be one exact version, and `1` is not one
          |
        3 | ferrocup-version = "1"
          |                    ^^^
          = help: write it as in `ferrocup-version = "VERSION"`

        ferrocup.toml:4:12: error: an entry of `include` is blank, so it matches nothing
          |
        4 | include = ["", 1]
          |            ^^
          = help: remove it

        ferrocup.toml:4:16: error: an entry of `include` must be a string, and this is a whole number
          |
        4 | include = ["", 1]
          |                ^
          = help: write it as in `include = ["*.java"]`
    "#]]);
}

#[test]
fn a_file_that_cannot_be_read() {
    let project = Project::new("");
    project.folder("a/ferrocup.toml");
    project.check(
        &["a/A.java"],
        &expect![[r#"
        exit code: 2
        --- standard output
        --- standard error
        a/ferrocup.toml: error: cannot read this `ferrocup.toml`: it is not a file
    "#]],
    );
    project.folder("b/.gitignore");
    project.check(
        &["b/A.java"],
        &expect![[r#"
        exit code: 2
        --- standard output
        --- standard error
        b/.gitignore: error: cannot read this `.gitignore`: it is not a file
    "#]],
    );
}

#[test]
fn a_warning_changes_neither_the_answer_nor_the_exit_code() {
    let project = Project::new("");
    project.folder("a");
    project.file("lines", "");
    project.link("a/.gitignore", "../lines");
    project.check(
        &["a/A.java"],
        &expect![[r#"
            exit code: 0
            --- standard output
            # path = "a/A.java"
            # settings-from = "ferrocup.toml"
            # left-out = false

            java-version = 17
            include = ["*.java"] # default
            exclude = [] # default
            ferrocup-version = "VERSION"

            [formatter] (17 defaults)
            --- standard error
            a/.gitignore: warning: this `.gitignore` is a symbolic link, so it is not read
              = note: Git does not read one that is a link either
              = help: put a file in its place
        "#]],
    );
    // An empty line separates it from what comes after it.
    fs::remove_file(project.folder.join("ferrocup.toml")).unwrap();
    project.file("ferrocup.toml", "");
    project.check(
        &["a/A.java"],
        &expect![[r#"
        exit code: 2
        --- standard output
        --- standard error
        a/.gitignore: warning: this `.gitignore` is a symbolic link, so it is not read
          = note: Git does not read one that is a link either
          = help: put a file in its place

        ferrocup.toml: error: `ferrocup-version` is missing
          = help: add it above the first table, such as `ferrocup-version = "VERSION"`

        ferrocup.toml: error: `java-version` is missing
          = help: add it above the first table, such as `java-version = 17`
    "#]],
    );
}

#[cfg(unix)]
#[test]
fn a_pipe() {
    let project = Project::new("");
    let made = Command::new("mkfifo")
        .arg(project.folder.join("A.java"))
        .status();
    assert!(made.unwrap().success());
    project.check(
        &["A.java"],
        &expect![[r#"
        exit code: 2
        --- standard output
        --- standard error
        A.java: error: cannot use this path: it is not a file or a folder
    "#]],
    );
}

#[cfg(windows)]
#[test]
fn a_path_that_names_a_drive_and_no_root() {
    let project = Project::new("");
    project.check(
        &["C:A.java"],
        &expect![[r#"
        exit code: 1
        --- standard output
        --- standard error
        error: the path `C:A.java` names a drive and no root
          = help: write the path in full, with a `/` after the drive
    "#]],
    );
}

/// A folder can be removed under a program on Unix only.
#[cfg(unix)]
#[test]
fn a_current_folder_that_is_gone() {
    let project = Project::new("");
    project.folder("gone");
    let run = |path: &str| {
        let output = Command::new("sh")
            .args(["-c", "rmdir ../gone && exec \"$0\" config \"$1\""])
            .arg(env!("CARGO_BIN_EXE_ferr"))
            .arg(path)
            .current_dir(project.folder.join("gone"))
            .output()
            .unwrap();
        project.folder("gone");
        (
            output.status.code().unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        )
    };
    let (exit, stderr) = run("A.java");
    assert_eq!(exit, 2);
    expect![[r#"
        error: cannot use the current folder: it is no longer there
          = help: write the path in full, or run `ferr` in another folder
    "#]]
    .assert_eq(&stderr);
    // It is not needed for a path in full.
    let path = project.folder.join("A.java");
    assert_eq!(run(path.to_str().unwrap()), (0, String::new()));
}

#[test]
fn the_help() {
    let help = |arguments: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_ferr"))
            .args(arguments)
            .output()
            .unwrap();
        assert!(output.status.success() && output.stderr.is_empty());
        String::from_utf8(output.stdout).unwrap()
    };
    let long = help(&["config", "--help"]);
    expect![[r#"
        Shows the settings for a path as TOML, and what leaves the path out.

        Usage: ferr config [PATH]

        Arguments:
          [PATH]  A file or a folder, which need not exist [default: the current folder]

        Options:
          -h, --help  Print this help
    "#]]
    .assert_eq(&long);
    assert_eq!(help(&["config", "-h"]), long);
}

#[test]
fn mistakes_in_the_arguments() {
    let project = Project::new("");
    let mistakes = [
        &["a", "b"][..],
        &["--fast"],
        &["a", "--fast"],
        &["a", "--help"],
        &["--help", "a"],
        &["--help", "-h"],
        &["--help=a"],
        &["a", "--"],
        &["--", "-a", "-b"],
        &[""],
        &["-"],
    ]
    .iter()
    .map(|arguments| {
        let (exit, _, stderr) = project.run_in("", arguments);
        assert_eq!(exit, 1, "{arguments:?}");
        format!("{arguments:?}\n{stderr}")
    })
    .collect::<Vec<_>>()
    .concat();
    expect![[r#"
        ["a", "b"]
        error: unexpected argument `b`
          = help: run `ferr config --help` to see the options
        ["--fast"]
        error: unknown option `--fast`
          = help: run `ferr config --help` to see the options
        ["a", "--fast"]
        error: unknown option `--fast`
          = help: run `ferr config --help` to see the options
        ["a", "--help"]
        error: unexpected argument `--help`
          = help: run `ferr config --help` to see the options
        ["--help", "a"]
        error: unexpected argument `a`
          = help: run `ferr config --help` to see the options
        ["--help", "-h"]
        error: unexpected argument `-h`
          = help: run `ferr config --help` to see the options
        ["--help=a"]
        error: option `--help` takes no value
          = help: run `ferr config --help` to see the options
        ["a", "--"]
        error: nothing follows `--`
          = help: remove the `--`
        ["--", "-a", "-b"]
        error: unexpected argument `-b`
          = help: run `ferr config --help` to see the options
        [""]
        error: the path is empty
          = help: write `.` for the current folder
        ["-"]
        error: `-` is not a path
          = help: write `./-` for a file of that name
    "#]]
    .assert_eq(&mistakes);
    // After `--`, an argument that starts with a dash is a path.
    let (exit, stdout, _) = project.run_in("", &["--", "--help"]);
    assert_eq!(exit, 0);
    assert!(stdout.starts_with("# path = \"--help\"\n"));
}

#[test]
fn nothing_is_changed() {
    let project = Project::new("");
    project.file("A.java", "class A{}");
    let list = |folder: &Path| -> Vec<_> {
        let mut names: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        names.sort();
        names
    };
    let before = list(&project.folder);
    project.left_out("A.java");
    assert_eq!(list(&project.folder), before);
    let text = fs::read_to_string(project.folder.join("A.java")).unwrap();
    assert_eq!(text, "class A{}");
}
