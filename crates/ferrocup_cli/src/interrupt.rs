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

    // SAFETY: these are the declarations that POSIX gives. A pointer to a function is as large as a
    // `usize` on each of Ferrocup's targets, and `signal` gives one, or -1 when it fails.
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
    use super::{NotCaught, interrupted};

    // SAFETY: this is the declaration that Microsoft's documentation gives. `BOOL` is an `i32`.
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: extern "system" fn(u32) -> i32, add: i32) -> i32;
    }

    /// Windows calls it on a thread of its own.
    extern "system" fn handler(_: u32) -> i32 {
        interrupted();
        1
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

    #[test]
    fn the_first_interrupt_sets_the_flag_and_does_nothing_else() {
        let stop = StopFlag::default();
        STOP.set(stop.clone()).unwrap();
        interrupted();
        assert!(stop.is_set());
    }
}
