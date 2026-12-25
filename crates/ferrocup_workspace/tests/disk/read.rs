//! Reading a file as text.

use std::fs;

use ferrocup_config::ReadFailure;
use ferrocup_text::TextError;
use ferrocup_workspace::{FilePath, ReadError};

use crate::temp::Temp;

#[track_caller]
fn check_fails(temp: &Temp, path: &FilePath, failure: ReadFailure) {
    assert_eq!(
        temp.workspace().read(path),
        Err(ReadError::Failed(failure)),
        "{path:?}"
    );
}

#[test]
fn a_file_is_read_as_it_is() {
    let temp = Temp::new();
    for text in ["", "class A {}\n", "// é\r\n\n\r// no line ending"] {
        let path = temp.file("src/A.java", text);
        assert_eq!(temp.workspace().read(&path).unwrap().as_str(), text);
    }
}

#[test]
fn a_file_is_read_through_a_link_to_it() {
    let temp = Temp::new();
    temp.file("src/A.java", "class A {}");
    let link = temp.link("B.java", "src/A.java");
    let in_linked_folder = {
        temp.link("linked", "src");
        temp.path("linked/A.java")
    };
    for path in [link, in_linked_folder] {
        assert_eq!(temp.workspace().read(&path).unwrap().as_str(), "class A {}");
    }
}

#[test]
fn a_file_that_is_no_text_is_refused() {
    let temp = Temp::new();
    let path = temp.file("A.java", b"\xEF\xBB\xBFclass A {}");
    assert_eq!(
        temp.workspace().read(&path),
        Err(ReadError::Refused(TextError::ByteOrderMark))
    );
    let path = temp.file("A.java", b"class \xFF {}");
    assert!(matches!(
        temp.workspace().read(&path),
        Err(ReadError::Refused(TextError::InvalidUtf8 { .. }))
    ));
}

#[test]
fn a_file_that_is_too_large_is_refused_by_its_size() {
    let temp = Temp::new();
    let path = temp.file("A.java", "");
    // The file is one hole. Reading it would take more than 4 GB of memory.
    let len = u64::from(u32::MAX) + 1;
    let file = fs::File::options()
        .write(true)
        .open(path.as_path())
        .unwrap();
    file.set_len(len).unwrap();
    assert_eq!(
        temp.workspace().read(&path),
        Err(ReadError::Refused(TextError::TooLarge {
            len: usize::try_from(len).unwrap()
        }))
    );
}

#[test]
fn a_path_where_no_file_is_cannot_be_read() {
    let temp = Temp::new();
    temp.file("A.java", "");
    temp.link("dangling", "nothing");
    for path in ["B.java", "nothing/B.java", "A.java/B.java", "dangling"] {
        check_fails(&temp, &temp.path(path), ReadFailure::NotFound);
    }
    check_fails(&temp, &temp.folder("folder"), ReadFailure::WrongKind);
}

#[cfg(unix)]
#[test]
fn a_pipe_or_a_device_is_not_opened() {
    use std::process::Command;
    let temp = Temp::new();
    let pipe = temp.path("A.java");
    let made = Command::new("mkfifo").arg(pipe.as_path()).status().unwrap();
    assert!(made.success());
    // To open the pipe would wait until another program writes to it.
    check_fails(&temp, &pipe, ReadFailure::WrongKind);
    let device = temp.workspace().path("/dev/null".as_ref()).unwrap();
    check_fails(&temp, &device, ReadFailure::WrongKind);
}

#[cfg(windows)]
#[test]
fn a_pipe_or_a_device_is_not_opened() {
    let temp = Temp::new();
    let pipe = temp
        .workspace()
        .path(r"\\.\pipe\ferrocup".as_ref())
        .unwrap();
    check_fails(&temp, &pipe, ReadFailure::WrongKind);
    // What the system answers for this name differs by version.
    let device = temp.workspace().path("NUL".as_ref()).unwrap();
    assert!(matches!(
        temp.workspace().read(&device),
        Err(ReadError::Failed(_))
    ));
}

#[cfg(unix)]
#[test]
fn a_file_that_may_not_be_read_is_an_error() {
    let temp = Temp::new();
    let path = temp.file("A.java", "class A {}");
    if let Some(_without) = crate::temp::Without::permissions(&path, 0o000) {
        check_fails(&temp, &path, ReadFailure::PermissionDenied);
    }
}

#[cfg(windows)]
#[test]
fn a_file_that_another_program_holds_is_an_error() {
    use std::os::windows::fs::OpenOptionsExt;
    let temp = Temp::new();
    let path = temp.file("A.java", "class A {}");
    let _held = fs::File::options()
        .read(true)
        .share_mode(0)
        .open(path.as_path())
        .unwrap();
    check_fails(&temp, &path, ReadFailure::InUse);
}
