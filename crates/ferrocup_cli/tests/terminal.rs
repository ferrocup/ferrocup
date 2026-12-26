//! The built `ferr` with a terminal as its standard error, which only `main` can ask about.
//!
//! The standard library can't make a terminal. So these tests make one with the system's own
//! functions, declared here. They run on Linux and macOS.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    clippy::disallowed_types,
    unsafe_code,
    reason = "a terminal that can't be made fails the test, a terminal is opened as a file, a test starts the binary, and the system's functions are foreign code"
)]

use std::ffi::{CStr, OsStr, c_char, c_int};
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::process::{Command, Stdio};
use std::sync::Mutex;

// SAFETY: these are the declarations that POSIX gives for the three functions.
unsafe extern "C" {
    fn grantpt(terminal: c_int) -> c_int;
    fn unlockpt(terminal: c_int) -> c_int;
    fn ptsname(terminal: c_int) -> *const c_char;
}

/// `ptsname` gives a name that the next call of it may overwrite.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn open(path: &OsStr) -> File {
    File::options().read(true).write(true).open(path).unwrap()
}

/// A terminal: the end that shows what is written, and the end that a program writes to.
fn terminal() -> (File, File) {
    let _guard = ONE_AT_A_TIME.lock().unwrap();
    let screen = open(OsStr::new("/dev/ptmx"));
    let fd = screen.as_raw_fd();
    // SAFETY: `fd` is open for as long as `screen` is, and it is a terminal's.
    assert_eq!(unsafe { (grantpt(fd), unlockpt(fd)) }, (0, 0));
    // SAFETY: as above, and no other thread is here at the same time.
    let name = unsafe { ptsname(fd) };
    assert!(!name.is_null());
    // SAFETY: the name is not null and ends with a zero, and nothing changes it until the lock is
    // let go.
    let name = unsafe { CStr::from_ptr(name) };
    let program = open(OsStr::from_bytes(name.to_bytes()));
    (screen, program)
}

/// What `ferr --fast` shows on a terminal, with this value of `NO_COLOR`.
fn shown(no_color: Option<&str>) -> String {
    const END: &str = "the end\r\n";
    let (mut screen, mut program) = terminal();
    let mut ferr = Command::new(env!("CARGO_BIN_EXE_ferr"));
    ferr.arg("--fast")
        .env_remove("NO_COLOR")
        .envs(no_color.map(|value| ("NO_COLOR", value)));
    let output = ferr
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(program.try_clone().unwrap())
        .output()
        .unwrap();
    assert_eq!((output.status.code(), output.stdout), (Some(1), vec![]));
    // A terminal has no end of its own to read up to.
    program.write_all(b"the end\n").unwrap();
    let mut shown = Vec::new();
    while !shown.ends_with(END.as_bytes()) {
        let mut buffer = [0; 1024];
        let read = screen.read(&mut buffer).unwrap();
        shown.extend_from_slice(buffer.get(..read).unwrap());
    }
    String::from_utf8(shown)
        .unwrap()
        .strip_suffix(END)
        .unwrap()
        .to_owned()
}

const REST: &str =
    ": unknown option `--fast`\r\n  = help: run `ferr --help` to see the options\r\n";

#[test]
fn a_terminal_gets_color() {
    let colored = format!("\x1B[1;31merror\x1B[0m{REST}");
    assert_eq!(shown(None), colored);
    assert_eq!(shown(Some("")), colored);
}

#[test]
fn no_color_turns_it_off() {
    assert_eq!(shown(Some("0")), format!("error{REST}"));
}
