//! Shared state of the Ray Reconstruction guides ported from Fidelity's
//! `rr.rs` (Foxhound's guides): the context generation, bumped whenever
//! the guides seen so far may be of another context (a reset, a teardown,
//! a quality change), so a guide noted before it is never used after.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static GENERATION: AtomicU64 = AtomicU64::new(0);

/// The context generation guides are noted under.
pub(crate) fn generation() -> u64 {
    GENERATION.load(Relaxed)
}

/// Everything the ported guides noted so far is dropped: the generation
/// moves on and each guide forgets its notes.
pub(crate) fn invalidate(why: &str) {
    let generation = GENERATION.fetch_add(1, Relaxed) + 1;
    crate::rr_skin::forget();
    crate::rr_objects::forget();
    crate::rr_layers::forget();
    static SAID: AtomicU64 = AtomicU64::new(0);
    if SAID.fetch_add(1, Relaxed) < 16 {
        tracing::info!(generation, "Ray Reconstruction: {why}; the guides seen so far are dropped");
    }
}
