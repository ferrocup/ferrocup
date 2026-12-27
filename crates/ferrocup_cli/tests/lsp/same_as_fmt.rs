//! The edits of `ferr lsp`, once an editor has made them, against what `ferr fmt` gives.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Stdio;
use std::thread;

use ferrocup_config::FERROCUP_VERSION;
use serde_json::Value;

use crate::client::{Client, Lines};
use crate::editor_model::Unit;
use crate::project::{CRLF, FORMATTED, Project, toml};

/// A project with the input of every case of the formatter's own tests, each folder of them with its
/// settings, and the text of each input by its path.
fn cases() -> (Project, BTreeMap<String, String>) {
    let project = Project::without_settings();
    let mut inputs = BTreeMap::new();
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ferrocup_java_format/tests/cases");
    for folder in fs::read_dir(cases).unwrap() {
        let folder = folder.unwrap();
        let folder_name = folder.file_name().into_string().unwrap();
        // A system may leave files there, which start with a dot.
        if folder_name.starts_with('.') {
            continue;
        }
        for file in fs::read_dir(folder.path()).unwrap() {
            let file = file.unwrap();
            let name = file.file_name().into_string().unwrap();
            let path = format!("{folder_name}/{name}");
            if name == "ferrocup.toml" {
                let settings = fs::read_to_string(file.path()).unwrap();
                // The cases name no version, which they would have to follow at each release.
                let settings = format!("ferrocup-version = \"{FERROCUP_VERSION}\"\n{settings}");
                project.file(&path, settings);
            // The other files of a case are `<name>.reference.java` and `<name>.expected.java`.
            } else if name
                .strip_suffix(".java")
                .is_some_and(|name| !name.contains('.'))
            {
                let text = fs::read_to_string(file.path()).unwrap();
                project.file(&path, &text);
                inputs.insert(path, text);
            }
        }
    }
    (project, inputs)
}

/// Does a piece of work for each input, on as many threads as the machine has, each with a server for
/// each unit. Gives back what it gave for each, in the order of the inputs.
fn with_servers<T: Send>(
    inputs: &BTreeMap<String, String>,
    work: impl Fn(&mut [(Unit, Client)], &str, &str) -> T + Sync,
) -> Vec<T> {
    let inputs: Vec<_> = inputs.iter().collect();
    let threads = thread::available_parallelism().map_or(1, usize::from);
    let do_some = |some: &[(&String, &String)]| {
        let mut clients =
            [Unit::Bytes, Unit::Utf16].map(|unit| (unit, Client::start_with_unit(unit)));
        let done = some
            .iter()
            .map(|(path, text)| work(&mut clients, path, text));
        let done = Vec::from_iter(done);
        for (_, mut client) in clients {
            assert_eq!(client.request("shutdown", &Value::Null).0, Value::Null);
            assert_eq!(client.stop(true), 0);
        }
        done
    };
    thread::scope(|scope| {
        let some = inputs.chunks(inputs.len().div_ceil(threads).max(1));
        let running = Vec::from_iter(some.map(|some| scope.spawn(|| do_some(some))));
        let done = running
            .into_iter()
            .flat_map(|thread| thread.join().unwrap());
        done.collect()
    })
}

/// Fails when two texts differ, and shows the first line that does.
#[track_caller]
fn assert_same(made: &str, expected: &str, what: &str) {
    if made != expected {
        let made = Vec::from_iter(made.split_inclusive('\n'));
        let expected = Vec::from_iter(expected.split_inclusive('\n'));
        let same = made
            .iter()
            .zip(&expected)
            .take_while(|(made, expected)| made == expected);
        let line = same.count();
        panic!(
            "{what}: line {} is {:?} from the server and {:?} from `ferr fmt`",
            line + 1,
            made.get(line),
            expected.get(line)
        );
    }
}

/// Formats each input through the server and then with `ferr fmt`, and compares the bytes. Gives back
/// how many files change. `ferr fmt` must report none.
pub(crate) fn compare_files(project: &Project, inputs: &BTreeMap<String, String>) -> usize {
    // The files on the disk hold the inputs still, so the edits can't come from formatted ones.
    let answers = with_servers(inputs, |clients, path, text| {
        let answers = clients.iter_mut().map(|(unit, client)| {
            let answer = client.formatted(project, path, text, None);
            (*unit, answer.unwrap_or_else(|| text.to_owned()))
        });
        Vec::from_iter(answers)
    });
    let ran = project.run(&["."]);
    assert_eq!(ran.exit, 0, "{}", ran.stderr);
    let mut changed = 0;
    for ((path, text), answers) in inputs.iter().zip(answers) {
        let expected = project.text(path);
        for (unit, made) in answers {
            assert_same(&made, &expected, &format!("{path}, in {unit:?}"));
        }
        changed += usize::from(expected != *text);
    }
    changed
}

/// The line in the middle of a text, and the second quarter of its lines.
fn some_lines(text: &str) -> [Lines; 2] {
    let lines = text.replace("\r\n", "\n").matches(['\r', '\n']).count();
    let quarter = lines / 4;
    let middle = quarter * 2 + 1;
    [(middle, middle), (quarter + 1, middle)]
}

/// The text that `ferr fmt` makes of `text`, as the file at `path` of the project, for some lines.
fn with_ferr_fmt(project: &Project, path: &str, text: &str, (first, last): Lines) -> String {
    let lines = format!("--lines={first}:{last}");
    let mut ferr = project
        .command(&["--stdin-filepath", path, &lines])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // It is dropped at the end of this line, which ends the input.
    ferr.stdin
        .take()
        .unwrap()
        .write_all(text.as_bytes())
        .unwrap();
    let ran = ferr.wait_with_output().unwrap();
    let errors = String::from_utf8_lossy(&ran.stderr);
    assert_eq!(ran.status.code(), Some(0), "{path}: {errors}");
    String::from_utf8(ran.stdout).unwrap()
}

/// Formats some lines of each input through the server and with `ferr fmt --lines`, and compares the
/// bytes. Gives back how many times a file changes. `ferr fmt` must report none.
pub(crate) fn compare_lines(project: &Project, inputs: &BTreeMap<String, String>) -> usize {
    let changed = with_servers(inputs, |clients, path, text| {
        let changed = some_lines(text).into_iter().filter(|&lines| {
            let expected = with_ferr_fmt(project, path, text, lines);
            for (unit, client) in &mut *clients {
                let answer = client.formatted(project, path, text, Some(lines));
                let made = answer.as_deref().unwrap_or(text);
                assert_same(
                    made,
                    &expected,
                    &format!("{path}, lines {lines:?}, in {unit:?}"),
                );
            }
            expected != text
        });
        changed.count()
    });
    changed.into_iter().sum()
}

#[test]
fn every_case_of_the_formatter_gets_the_bytes_of_ferr_fmt() {
    let (project, inputs) = cases();
    assert!(compare_files(&project, &inputs) > 0);
}

#[test]
fn lines_of_every_case_get_the_bytes_of_ferr_fmt_for_them() {
    let (project, inputs) = cases();
    assert!(compare_lines(&project, &inputs) > 0);
}

#[test]
fn the_settings_are_those_on_the_disk_when_a_request_comes() {
    let project = Project::without_settings();
    let mut client = Client::start_with_unit(Unit::Utf16);
    // The text is formatted but for its line endings, so it gets edits unless CRLF is configured.
    let with_lf = Some(FORMATTED.to_owned());
    let crlf = toml("[formatter]\nline-ending = \"crlf\"\n");
    let excluded = toml("exclude = [\"A.java\"]\n");
    // The `ferrocup.toml` is written, changed, broken and removed while one server runs.
    let steps = [
        (None, None),
        (Some(toml("")), with_lf.clone()),
        (Some(crlf), None),
        (Some(toml("")), with_lf.clone()),
        (Some("java-version = \n".to_owned()), None),
        (Some(toml("")), with_lf.clone()),
        (Some(excluded), None),
        (Some(toml("")), with_lf),
        (None, None),
    ];
    for (number, (settings, expected)) in steps.into_iter().enumerate() {
        match settings {
            Some(settings) => project.file("ferrocup.toml", settings),
            // The first step has none to remove.
            None => drop(fs::remove_file(project.folder.join("ferrocup.toml"))),
        }
        let answer = client.formatted(&project, "A.java", CRLF, None);
        assert_eq!(answer, expected, "step {number}");
    }
    assert_eq!(client.stop(true), 1);
}

#[test]
fn a_file_that_ferr_fmt_leaves_gets_no_edits() {
    let project = Project::without_settings();
    // Every text would be another one if it were formatted.
    let wrong = "class A {\r\n";
    let files = [
        ("Right.java", CRLF),
        ("SyntaxError.java", wrong),
        ("Ignored.java", CRLF),
        ("Excluded.java", CRLF),
        ("mistake/A.java", CRLF),
        ("unreadable/A.java", CRLF),
    ];
    let settings = toml("exclude = [\"Excluded.java\"]\n");
    project.file("project/ferrocup.toml", settings);
    project.file("project/.gitignore", "Ignored.java\n");
    project.file("project/mistake/ferrocup.toml", toml("exclud = []\n"));
    // A folder of that name.
    project.file("project/unreadable/ferrocup.toml/x", "");
    let files = files.map(|(path, text)| (format!("project/{path}"), text));
    // This one has no `ferrocup.toml` at or above it.
    let files = Vec::from_iter(files.into_iter().chain([("A.java".to_owned(), CRLF)]));
    for (path, text) in &files {
        project.file(path, text);
    }
    let before = project.files();
    let mut answers = BTreeMap::new();
    for unit in [Unit::Bytes, Unit::Utf16] {
        let mut client = Client::start_with_unit(unit);
        for (path, text) in &files {
            for lines in [None, Some((1, 1))] {
                let answer = client.formatted(&project, path, text, lines);
                answers.entry(path).or_insert(Vec::new()).push(answer);
            }
        }
        assert_eq!(client.stop(true), 1);
    }
    assert_eq!(project.files(), before);

    // Each on its own, so that no other's mistake is why it is left.
    for (path, text) in &files {
        project.run(&[path]);
        let after = project.text(path);
        let expected = (after != *text).then_some(after);
        assert_eq!(answers[path], vec![expected; 4], "{path}");
    }
    let formatted: Vec<_> = answers
        .into_iter()
        .filter(|(_, it)| it[0].is_some())
        .collect();
    let right = Some(FORMATTED.to_owned());
    assert_eq!(
        formatted,
        [(&"project/Right.java".to_owned(), vec![right; 4])]
    );
}
