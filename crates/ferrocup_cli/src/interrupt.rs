//! What an interrupt does to a run that writes files. Ctrl-C in a terminal sends one.
//!
//! This is the one place in what ships that has `unsafe` code. It calls the system's own functions, as
//! POSIX and Microsoft's documentation declare them. Parts of the source of the `ctrlc` crate, under
//! MIT or Apache-2.0, were read before this was written. Nothing of it is copied or translated here.

use std::sync::OnceLock;

use ferrocup_workspace::StopFlag;

use crate::exit::{Exit, FmtExit};

/// The system lets nobody catch an interrupt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NotCaught;

/// The flag of the run. What the system calls can be given nothing, so it finds the flag here.
static STOP: OnceLock<StopFlag> = OnceLock::new();

/// Lets each interrupt from now on do what [`interrupted`] does. A process asks for this at most
/// once.
///
/// # Errors
///
/// Fails when the system refuses, or when it was asked for already. Nothing says then what an
/// interrupt does, so no file may be written.
pub(crate) fn catch(stop: StopFlag) -> Result<(), NotCaught> {
    STOP.set(stop).map_err(|_| NotCaught)?;
    system::catch()
}

/// The first interrupt asks the run to stop, which lets the write in hand finish. The second ends the
/// process at once, and may leave a file part written.
///
/// On Unix this runs in a signal handler, where little is allowed. It reads and sets atomic values,
/// and `end_at_once` makes one call that POSIX allows there.
fn interrupted() {
    if let Some(stop) = STOP.get() {
        if stop.is_set() {
            system::end_at_once(Exit::from(FmtExit::Interrupted).number());
        }
        stop.set();
    }
}

#[cfg(unix)]
#[expect(unsafe_code, reason = "the standard library can't catch a signal")]
mod system {
    use std::ffi::c_int;

    use super::{NotCaught, interrupted};

    // SAFETY: these are the functions that POSIX declares. `signal` gives a pointer to a function, or -1
    // when it fails. That is written as a `usize`, which is as large on each of Ferrocup's targets.
    //
    // POSIX leaves open whether a handler stays after its first signal. It does with the C libraries of
    // Ferrocup's targets, glibc, musl and macOS's own, which also start an interrupted call again.
    unsafe extern "C" {
        fn signal(number: c_int, handler: extern "C" fn(c_int)) -> usize;
        fn _exit(code: c_int) -> !;
    }

    /// The number of the signal on Linux and macOS.
    const SIGINT: c_int = 2;

    extern "C" fn handler(_: c_int) {
        interrupted();
    }

    pub(super) fn catch() -> Result<(), NotCaught> {
        // SAFETY: `handler` never unwinds, and does only what POSIX allows in a signal handler.
        match unsafe { signal(SIGINT, handler) } {
            usize::MAX => Err(NotCaught),
            _ => Ok(()),
        }
    }

    pub(super) fn end_at_once(code: u8) -> ! {
        // SAFETY: it takes no pointer, and POSIX allows it in a signal handler.
        unsafe { _exit(code.into()) }
    }
}

#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "the standard library can't catch a console event"
)]
mod system {
    use std::thread;

    use super::{NotCaught, STOP, interrupted};

    // SAFETY: this is the declaration that Microsoft's documentation gives. `BOOL` is an `i32`.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: extern "system" fn(u32) -> i32, add: i32) -> i32;
    }

    /// The events of Ctrl-C and of Ctrl-Break are 0 and this. After any other, such as the closing of the
    /// window, Windows ends the process.
    const CTRL_BREAK_EVENT: u32 = 1;

    /// Windows calls it on a thread of its own.
    pub(super) extern "system" fn handler(event: u32) -> i32 {
        if event <= CTRL_BREAK_EVENT {
            interrupted();
            return 1;
        }
        // Windows ends the process when this returns, or after a few seconds. So it never returns, and
        // the write in hand has that time to finish. The run then ends the process itself.
        if let Some(stop) = STOP.get() {
            stop.set();
        }
        loop {
            thread::park();
        }
    }

    pub(super) fn catch() -> Result<(), NotCaught> {
        // SAFETY: `handler` never unwinds, and is there for as long as the process.
        match unsafe { SetConsoleCtrlHandler(handler, 1) } {
            0 => Err(NotCaught),
            _ => Ok(()),
        }
    }

    #[expect(
        clippy::disallowed_methods,
        clippy::exit,
        reason = "the maintainer decided that a second interrupt ends the process, and that this is the one place that does so"
    )]
    pub(super) fn end_at_once(code: u8) -> ! {
        std::process::exit(code.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The flag can be set only once in a process, so each system has one test of it.

    #[cfg(unix)]
    #[test]
    fn the_first_interrupt_sets_the_flag_and_does_nothing_else() {
        let stop = StopFlag::default();
        STOP.set(stop.clone()).unwrap();
        interrupted();
        assert!(stop.is_set());
    }

    /// Windows ends the process when the handler returns from this event, so it must not return. The
    /// second one would end this test if it counted as a second interrupt.
    #[cfg(windows)]
    #[test]
    fn closing_the_window_sets_the_flag_and_never_returns() {
        use std::{thread, time::Duration};

        const CTRL_CLOSE_EVENT: u32 = 2;
        let stop = StopFlag::default();
        STOP.set(stop.clone()).unwrap();
        for _ in 0..2 {
            let handler = thread::spawn(|| system::handler(CTRL_CLOSE_EVENT));
            thread::sleep(Duration::from_millis(500));
            assert!(stop.is_set());
            assert!(!handler.is_finished());
        }
    }
}
