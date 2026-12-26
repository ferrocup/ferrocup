//! The built `ferr fmt`, interrupted as Ctrl-C in a terminal does it.
//!
//! The standard library can't send a signal to another process, so the C library's function is
//! declared here. The tests run on Linux and macOS.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    clippy::disallowed_methods,
    clippy::disallowed_types,
    unsafe_code,
    reason = "a test starts the binary and makes the files that it formats, and the system's function is foreign code"
)]

use std::ffi::c_int;
use std::io::Read;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{env, fs};

// SAFETY: this is the declaration that POSIX gives. A `pid_t` is a `c_int` on Linux and macOS.
unsafe extern "C" {
    fn kill(process: c_int, signal: c_int) -> c_int;
}

/// The number of the signal on Linux and macOS.
const SIGINT: c_int = 2;

/// Far more time than `ferr` needs for a step. A test fails when it was too little.
const PAUSE: Duration = Duration::from_millis(500);

const OLD: &str = "class A {}\r\n";
const NEW: &str = "class A {}\n";

/// A run that has written its first file and then waits.
///
/// It uses one thread, which takes the files in the order they are named in. The first is written. Those
/// after it have so many syntax errors that their reports fill the pipe of standard error. So the run
/// can't go on until someone reads it, and never reaches the last file before that.
struct Waiting {
    ferr: Child,
    folder: PathBuf,
}

impl Waiting {
    fn new(name: &str) -> Self {
        let waiting = Self::start(name, &[]);
        // An interrupt is caught before the first file is written, so it is by now.
        wait_until(|| waiting.held("A.java") == NEW);
        // Nothing shows that the pipe is full, which takes some of the reports that come next.
        sleep(PAUSE);
        waiting
    }

    /// Starts it, and waits for nothing.
    fn start(name: &str, options: &[&str]) -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("interrupt-{name}-{}", std::process::id()));
        fs::create_dir_all(folder.join(".git")).unwrap();
        let toml = format!(
            "java-version = 17\nferrocup-version = \"{}\"\n",
            env!("CARGO_PKG_VERSION")
        );
        fs::write(folder.join("ferrocup.toml"), toml).unwrap();
        let broken = format!("class B {{\n{}}}\n", "  int a = #;\n".repeat(100));
        let mut names = vec!["A.java".to_owned()];
        fs::write(folder.join("A.java"), OLD).unwrap();
        for number in 0..300 {
            let name = format!("B{number}.java");
            fs::write(folder.join(&name), &broken).unwrap();
            names.push(name);
        }
        fs::write(folder.join("C.java"), OLD).unwrap();
        names.push("C.java".to_owned());
        let ferr = Command::new(env!("CARGO_BIN_EXE_ferr"))
            .args(["fmt", "--threads", "1"])
            .args(options)
            .args(names)
            .current_dir(&folder)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        Self { ferr, folder }
    }

    fn held(&self, name: &str) -> String {
        fs::read_to_string(self.folder.join(name)).unwrap()
    }

    /// Sends an interrupt, and gives `ferr` time to see it.
    fn interrupt(&mut self) {
        // It has not been waited for since it was last seen running, so its number is still its own.
        assert_eq!(self.ferr.try_wait().unwrap(), None);
        let process = c_int::try_from(self.ferr.id()).unwrap();
        // SAFETY: `kill` takes no pointer, and the process is the one that was started here.
        assert_eq!(unsafe { kill(process, SIGINT) }, 0);
        sleep(PAUSE);
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        // It has ended already, unless the test failed.
        drop(self.ferr.kill());
        drop(self.ferr.wait());
        drop(fs::remove_dir_all(&self.folder));
    }
}

#[track_caller]
fn wait_until(mut is_so: impl FnMut() -> bool) {
    let start = Instant::now();
    while !is_so() {
        assert!(start.elapsed() < Duration::from_secs(60));
        sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_first_interrupt_stops_the_run_before_the_next_file() {
    let mut run = Waiting::new("first");
    run.interrupt();
    let mut stderr = String::new();
    let mut pipe = run.ferr.stderr.take().unwrap();
    pipe.read_to_string(&mut stderr).unwrap();
    assert_eq!(run.ferr.wait().unwrap().code(), Some(5));
    let (_, end) = stderr.split_once("error: the run was").unwrap();
    assert!(end.starts_with(" interrupted\n"));
    assert!(end.contains("\n1 file written (1 only for line endings), 0 already formatted, "));
    assert_eq!(run.held("A.java"), NEW);
    assert_eq!(run.held("C.java"), OLD);
}

#[test]
fn the_second_interrupt_ends_the_run_at_once() {
    let mut run = Waiting::new("second");
    run.interrupt();
    // Nobody reads the reports, so the run can't end by itself.
    run.interrupt();
    let mut code = None;
    wait_until(|| {
        code = run.ferr.try_wait().unwrap().map(|status| status.code());
        code.is_some()
    });
    assert_eq!(code, Some(Some(5)));
    assert_eq!(run.held("C.java"), OLD);
}

#[test]
#[expect(
    clippy::print_stderr,
    reason = "whoever reads the output of the tests must see that one did nothing"
)]
fn a_check_is_ended_as_any_program_is() {
    let shell = Command::new("sh")
        .args(["-c", "kill -INT $$; exit 0"])
        .status()
        .unwrap();
    if shell.success() {
        eprintln!("not tested: the tests were started with interrupts ignored");
        return;
    }
    let mut run = Waiting::start("check", &["--check"]);
    // The first file is listed, so everything that comes before the files was done.
    let mut line = [0; 7];
    let mut stdout = run.ferr.stdout.take().unwrap();
    stdout.read_exact(&mut line).unwrap();
    assert_eq!(&line, b"A.java\n");
    run.interrupt();
    let status = run.ferr.wait().unwrap();
    assert_eq!((status.code(), status.signal()), (None, Some(SIGINT)));
}
