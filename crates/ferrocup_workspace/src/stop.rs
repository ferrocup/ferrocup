//! The flag that stops a run.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Says that a run is to stop. Whoever makes a [`Workspace`](crate::Workspace) can give it one, and
/// keeps a clone to set.
///
/// A clone is the same flag. Once it is set, it stays set.
#[derive(Clone, Debug, Default)]
pub struct StopFlag(Arc<AtomicBool>);

impl StopFlag {
    /// Asks for the stop. This only stores a value, so it can be done on any thread at any time.
    pub fn set(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether the stop was asked for.
    pub fn is_set(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}
