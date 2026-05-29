//! The reference-counted long-lived heap (VM-SPEC §8.7).
//!
//! Escaping objects, closed upvalues, module-level state, and interned strings
//! live here. Management is by reference counting (deterministic, pause-free:
//! the last `dec` reclaims immediately). A cycle collector exists but runs only
//! on explicit request — never preemptively — so it cannot introduce a
//! real-time pause. The policy is behind the [`HeapPolicy`] trait so a target
//! may substitute a different scheme without touching the VM core.

use crate::{Handle, Result};
use alloc::vec::Vec;

/// The pluggable heap-management policy.
pub trait HeapPolicy {
    /// Record a new reference to `h`.
    fn inc(&mut self, h: Handle);
    /// Drop a reference to `h`; returns true when the refcount reached zero and
    /// the object should be reclaimed.
    fn dec(&mut self, h: Handle) -> bool;
    /// Run a cycle-collection pass. MUST be called only at safe/idle points or
    /// on explicit request; it is never invoked preemptively by the engine.
    fn collect_cycles(&mut self) -> usize;
}

/// Marker for the long-lived heap region storage; concrete object storage is in
/// the engine's [`crate::HandleTable`]. This type carries the refcount bookkeeping.
pub struct Heap<P: HeapPolicy> {
    policy: P,
}

impl<P: HeapPolicy> Heap<P> {
    pub fn new(policy: P) -> Self {
        Heap { policy }
    }
    pub fn retain(&mut self, h: Handle) {
        self.policy.inc(h);
    }
    /// Returns true when the object's last reference dropped.
    pub fn release(&mut self, h: Handle) -> bool {
        self.policy.dec(h)
    }
    /// Explicit, non-preemptive cycle collection (`@mtsc/sys.gc()`).
    pub fn gc(&mut self) -> usize {
        self.policy.collect_cycles()
    }
    pub fn policy(&self) -> &P {
        &self.policy
    }
}

/// The baseline reference-counting policy: a refcount per handle plus an
/// explicit cycle collector stub. Cycles are statically flagged by the compiler
/// where possible; this collector is the opt-in fallback.
pub struct RcHeap {
    refcounts: Vec<u32>,
}

impl RcHeap {
    pub fn new(capacity: usize) -> Self {
        RcHeap { refcounts: alloc::vec![0u32; capacity] }
    }
    /// Number of handles currently holding at least one reference.
    pub fn live(&self) -> usize {
        self.refcounts.iter().filter(|&&c| c > 0).count()
    }
    fn slot(&mut self, h: Handle) -> Result<&mut u32> {
        self.refcounts.get_mut(h as usize).ok_or(crate::MemError::StaleHandle)
    }
}

impl HeapPolicy for RcHeap {
    fn inc(&mut self, h: Handle) {
        if let Ok(c) = self.slot(h) {
            *c = c.saturating_add(1);
        }
    }
    fn dec(&mut self, h: Handle) -> bool {
        if let Ok(c) = self.slot(h) {
            if *c > 0 {
                *c -= 1;
            }
            *c == 0
        } else {
            false
        }
    }
    fn collect_cycles(&mut self) -> usize {
        // A real implementation would trace flagged cyclic roots. The contract
        // that matters here: it only runs when explicitly called. The baseline
        // returns 0 reclaimed and never blocks the executor.
        0
    }
}
