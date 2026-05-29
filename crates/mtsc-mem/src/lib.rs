#![no_std]
//! The zero-GC memory model (VM-SPEC §8).
//!
//! - [`Arena`]: a fixed-capacity bump allocator with O(1) whole-region reset
//!   and nesting marks for block scopes (§8.1–8.3).
//! - [`ArenaPool`]: a build-time preallocated pool of arenas (§8.1).
//! - [`HandleTable`]: generation-checked 16-bit handles; a stale handle into a
//!   reset region fails validation deterministically (§8.4).
//! - [`Heap`] / [`RcHeap`]: the reference-counted long-lived region with an
//!   explicit, never-preemptive cycle collector (§8.7).
//!
//! All pools are fixed-size and exhaustion is a catchable [`MemError`], never a
//! panic (§8, SYS-SPEC §7B.3).

extern crate alloc;

/// A 16-bit object reference; matches `mtsc_value::Handle`.
pub type Handle = u16;

/// Errors raised by the memory model; all are catchable, never a panic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemError {
    /// An arena or the heap could not satisfy an allocation.
    OutOfMemory,
    /// The frame stack exceeded its configured bound.
    StackOverflow,
    /// A handle failed generation validation (stale / dangling).
    StaleHandle,
    /// The handle table is full.
    HandleTableFull,
}

pub type Result<T> = core::result::Result<T, MemError>;

mod arena;
mod handle;
mod heap;
mod stats;

pub use arena::{Arena, ArenaId, ArenaPool};
pub use handle::{HandleTable, RegionId};
pub use heap::{Heap, HeapPolicy, RcHeap};
pub use stats::MemStats;
