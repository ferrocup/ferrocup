//! Writing a new text into a file.

use std::fs;
use std::sync::Barrier;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::SystemTime;

use ferrocup_text::SourceText;
use ferrocup_workspace::{FilePath, StopFlag, Workspace, WriteError, WriteFailure, Written};

use crate::temp::Temp;

const OLD: &str = "class A {\n  int x;\n}\n";
const NEW: &str = "final class A {\n    int x;\n}\n";

fn source(text: &str) -> SourceText {
    SourceText::from_string(text.to_owned()).unwrap()
}

/// Writes `after` into a file that is taken to hold `OLD`.
fn write(workspace: &Workspace, path: &FilePath, after: &str) -> Result<Written, WriteError> {
    workspace.write(path, &source(OLD), after)
}

#[track_caller]
fn check_holds(path: &FilePath, text: &str) {
    let held = fs::read(path.as_path()).unwrap();
    assert_eq!(String::from_utf8(held).unwrap(), text);
}

#[test]
fn a_text_that_is_longer_shorter_or_as_long_replaces_the_old_one() {
    let temp = Temp::new();
    for before in ["", "a", OLD] {
        for after in ["", "b", NEW, "\r\n\n\ré\0", &OLD.replace('x', "y")] {
            let path = temp.file("A.java", before);
            let workspace = temp.workspace();
            let read = workspace.read(&path).unwrap();
            let expected = if before == after {
                Written::Unchanged
            } else {
                Written::Changed
            };
            assert_eq!(workspace.write(&path, &read, after), Ok(expected));
            check_holds(&path, after);
        }
    }
}

#[test]
fn a_file_whose_text_stays_the_same_is_not_opened() {
    let temp = Temp::new();
    // Nothing is there, so to open it would fail.
    let path = temp.path("A.java");
    assert_eq!(write(&temp.workspace(), &path, OLD), Ok(Written::Unchanged));
}

#[test]
fn a_file_that_was_changed_since_it_was_read_is_left_alone() {
    let temp = Temp::new();
    for saved in [
        "",
        "class A {}",
        &OLD.replace('x', "y"),
        &OLD.replace('\n', "\r\n"),
        &format!("{OLD}//"),
        &format!("{NEW}//"),
    ] {
        let path = temp.file("A.java", saved);
        assert_eq!(
            write(&temp.workspace(), &path, NEW),
            Err(WriteError::ChangedSinceRead),
            "{saved:?}"
        );
        check_holds(&path, saved);
    }
}

#[test]
fn a_file_that_holds_the_new_text_already_is_left_alone() {
    let temp = Temp::new();
    let path = temp.file("A.java", NEW);
    // A time that a write can't leave.
    let long_ago = SystemTime::UNIX_EPOCH;
    let file = fs::File::options()
        .write(true)
        .open(path.as_path())
        .unwrap();
    file.set_modified(long_ago).unwrap();
    drop(file);
    assert_eq!(write(&temp.workspace(), &path, NEW), Ok(Written::Unchanged));
    check_holds(&path, NEW);
    let modified = fs::metadata(path.as_path()).unwrap().modified().unwrap();
    assert_eq!(modified, long_ago);
}

#[test]
fn a_write_goes_through_a_link_and_the_link_stays() {
    let temp = Temp::new();
    temp.folder("src");
    let link = temp.link("B.java", "src/A.java");
    temp.link("linked", "src");
    for path in [link, temp.path("linked/A.java")] {
        let file = temp.file("src/A.java", OLD);
        assert_eq!(write(&temp.workspace(), &path, NEW), Ok(Written::Changed));
        check_holds(&file, NEW);
    }
    for link in ["B.java", "linked"] {
        let metadata = fs::symlink_metadata(temp.path(link).as_path()).unwrap();
        assert!(metadata.is_symlink(), "{link}");
    }
}

#[test]
fn a_write_keeps_the_other_names_of_a_file() {
    let temp = Temp::new();
    let path = temp.file("A.java", OLD);
    let other = temp.path("B.java");
    fs::hard_link(path.as_path(), other.as_path()).unwrap();
    assert_eq!(write(&temp.workspace(), &path, NEW), Ok(Written::Changed));
    check_holds(&other, NEW);
}

#[cfg(unix)]
#[test]
fn a_write_keeps_the_permissions_of_a_file() {
    use std::os::unix::fs::PermissionsExt;
    let temp = Temp::new();
    let path = temp.file("A.java", OLD);
    fs::set_permissions(path.as_path(), fs::Permissions::from_mode(0o741)).unwrap();
    assert_eq!(write(&temp.workspace(), &path, NEW), Ok(Written::Changed));
    let mode = fs::metadata(path.as_path()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o741);
}

#[test]
fn a_path_where_no_file_is_is_not_written() {
    let temp = Temp::new();
    temp.file("A.java", "");
    temp.link("dangling", "nothing");
    let workspace = temp.workspace();
    for path in ["B.java", "nothing/B.java", "A.java/B.java", "dangling"] {
        assert_eq!(
            write(&workspace, &temp.path(path), NEW),
            Err(WriteError::Failed(WriteFailure::NotFound)),
            "{path}"
        );
    }
    // No file was made.
    assert!(!temp.path("B.java").as_path().exists());
    assert!(!temp.path("nothing").as_path().exists());
    assert_eq!(
        write(&workspace, &temp.folder("folder"), NEW),
        Err(WriteError::Failed(WriteFailure::WrongKind))
    );
}

#[cfg(unix)]
#[test]
fn a_pipe_or_a_device_is_not_written() {
    let temp = Temp::new();
    let device = temp.workspace().path("/dev/null".as_ref()).unwrap();
    for path in [temp.pipe("A.java"), device] {
        assert_eq!(
            write(&temp.workspace(), &path, NEW),
            Err(WriteError::Failed(WriteFailure::WrongKind))
        );
    }
}

#[cfg(windows)]
#[test]
fn a_pipe_or_a_device_is_not_written() {
    let temp = Temp::new();
    let workspace = temp.workspace();
    let pipe = workspace.path(r"\\.\pipe\ferrocup".as_ref()).unwrap();
    assert_eq!(
        write(&workspace, &pipe, NEW),
        Err(WriteError::Failed(WriteFailure::WrongKind))
    );
    // What the system answers for this name differs by version.
    let device = workspace.path("NUL".as_ref()).unwrap();
    assert!(matches!(
        write(&workspace, &device, NEW),
        Err(WriteError::Failed(_))
    ));
}

#[test]
fn a_file_that_may_not_be_written_is_an_error_and_stays_as_it_is() {
    let temp = Temp::new();
    let path = temp.file("A.java", OLD);
    if let Some(_read_only) = crate::temp::ReadOnly::new(&path) {
        assert_eq!(
            write(&temp.workspace(), &path, NEW),
            Err(WriteError::Failed(WriteFailure::PermissionDenied))
        );
        check_holds(&path, OLD);
    }
}

#[cfg(windows)]
#[test]
fn a_file_that_another_program_holds_is_not_written() {
    use std::os::windows::fs::OpenOptionsExt;
    let temp = Temp::new();
    let path = temp.file("A.java", OLD);
    let held = fs::File::options()
        .read(true)
        .share_mode(0)
        .open(path.as_path())
        .unwrap();
    assert_eq!(
        write(&temp.workspace(), &path, NEW),
        Err(WriteError::Failed(WriteFailure::InUse))
    );
    drop(held);
    check_holds(&path, OLD);
}

#[test]
fn no_write_starts_after_a_stop_was_asked_for() {
    let temp = Temp::new();
    let path = temp.file("A.java", OLD);
    let stop = StopFlag::default();
    let workspace = temp.workspace().stopped_by(stop.clone());
    assert_eq!(write(&workspace, &path, NEW), Ok(Written::Changed));
    temp.file("A.java", OLD);
    stop.set();
    assert_eq!(write(&workspace, &path, NEW), Err(WriteError::Stopped));
    check_holds(&path, OLD);
    // To leave a text as it is is no write.
    assert_eq!(write(&workspace, &path, OLD), Ok(Written::Unchanged));
}

#[test]
fn two_paths_to_one_file_are_not_written_at_once() {
    let temp = Temp::new();
    temp.link("B.java", "A.java");
    let (path, link) = (temp.path("A.java"), temp.path("B.java"));
    // Long enough that two writes at once would mix.
    let text = |line: &str| line.repeat(100_000);
    let (old, one, other) = (text("a\n"), text("one\n"), text("two\n"));
    let results = |after: [&str; 2]| {
        temp.file("A.java", &old);
        let (workspace, before, together) = (temp.workspace(), source(&old), Barrier::new(2));
        thread::scope(|scope| {
            let write = |path, after| {
                let (workspace, before, together) = (&workspace, &before, &together);
                scope.spawn(move || {
                    together.wait();
                    workspace.write(path, before, after)
                })
            };
            let threads = [write(&path, after[0]), write(&link, after[1])];
            threads.map(|thread| thread.join().unwrap())
        })
    };
    for _ in 0..20 {
        let same = results([&one, &one]);
        assert!(same.contains(&Ok(Written::Changed)) && same.contains(&Ok(Written::Unchanged)));
        check_holds(&path, &one);

        let first = match results([&one, &other]) {
            [Ok(Written::Changed), Err(WriteError::ChangedSinceRead)] => &one,
            [Err(WriteError::ChangedSinceRead), Ok(Written::Changed)] => &other,
            results => panic!("{results:?}"),
        };
        check_holds(&path, first);
    }
}

/// The two texts differ in length, because a write takes two steps then: the bytes, and the length.
#[test]
fn a_read_through_another_path_never_gives_a_part_of_a_write() {
    let temp = Temp::new();
    temp.link("B.java", "A.java");
    let (one, two) = ("one\n".repeat(4_000), "two\n".repeat(8_000));
    let path = temp.file("A.java", &one);
    let link = temp.path("B.java");
    let workspace = temp.workspace();
    let is_done = AtomicBool::new(false);
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while !is_done.load(Ordering::Relaxed) {
                    let read = workspace.read(&link).unwrap();
                    assert!(read.as_str() == one || read.as_str() == two);
                }
            });
        }
        let (read_one, read_two) = (source(&one), source(&two));
        let all_written = (0..1_000).all(|_| {
            workspace.write(&path, &read_one, &two) == Ok(Written::Changed)
                && workspace.write(&path, &read_two, &one) == Ok(Written::Changed)
        });
        // The threads end even when a write failed.
        is_done.store(true, Ordering::Relaxed);
        assert!(all_written);
    });
}
