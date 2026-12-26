//! What an interrupt does to a run that writes files. Ctrl-C in a terminal sends one.

use ferrocup_workspace::StopFlag;

use crate::exit::{Exit, FmtExit};

/// The system lets nobody catch an interrupt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct NotCaught;

/// Lets each interrupt from now on do what [`interrupted`] does. A process asks for this at most
/// once.
///
/// # Errors
///
/// Fails when the system refuses, or when it was asked for already. Nothing says then what an
/// interrupt does, so no file may be written.
pub(crate) fn catch(stop: StopFlag) -> Result<(), NotCaught> {
    // `ctrlc` calls this on a thread of its own, where anything may be done, and one call at a time.
    // That was read in its source, `src/lib.rs` of version 3.5.4.
    ctrlc::set_handler(move || interrupted(&stop)).map_err(|_| NotCaught)
}

/// The first interrupt asks the run to stop, which lets the write in hand finish. The second ends the
/// process at once, and may leave a file part written.
fn interrupted(stop: &StopFlag) {
    if stop.is_set() {
        end_at_once();
    }
    stop.set();
}

#[expect(
    clippy::disallowed_methods,
    clippy::exit,
    reason = "the maintainer decided that a second interrupt ends the process, and that this is the one place that does so"
)]
fn end_at_once() -> ! {
    std::process::exit(Exit::from(FmtExit::Interrupted).number().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_interrupt_sets_the_flag_and_does_nothing_else() {
        let stop = StopFlag::default();
        interrupted(&stop);
        assert!(stop.is_set());
    }
}
