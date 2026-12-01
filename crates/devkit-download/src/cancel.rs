//! Cooperative cancellation for the download engine.
//!
//! The engine checks the token at every chunk boundary
//! (installation-lifecycle.md §3 transition rule 3) and stops promptly.
//! P3-03 will bridge this to the job runner's cancellation; for now it is
//! a plain shared flag — no timers, no background threads.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Shared, cheap pause flag (ADR 0011). Checked at chunk boundaries; unlike
/// cancellation, a pause preserves the verified partial bytes for resume.
#[derive(Clone, Default)]
pub struct PauseToken(Arc<AtomicBool>);

impl PauseToken {
    pub fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    pub fn from_shared(flag: Arc<AtomicBool>) -> Self {
        Self(flag)
    }

    pub fn pause(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn resume(&self) {
        self.0.store(false, Ordering::SeqCst);
    }

    pub fn is_paused(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Shared, cheap cancellation flag.
#[derive(Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self(Arc::new(AtomicBool::new(false)))
    }

    /// Shares an existing flag (P3-03: the job runner's cooperative
    /// cancellation flag drives the download engine directly, so
    /// `cancel_job` stops an in-flight download at the next chunk).
    pub fn from_shared(flag: Arc<AtomicBool>) -> Self {
        Self(flag)
    }

    /// Requests cancellation (safe to call multiple times).
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Whether cancellation was requested.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}
