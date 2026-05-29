//! Bump arenas with O(1) reset (VM-SPEC §8.1–8.3).

use crate::{MemError, Result};
use alloc::vec;
use alloc::vec::Vec;

/// A fixed-capacity contiguous block with a single bump pointer. Allocation is
/// bump + bounds-check; reclamation is resetting the cursor in O(1).
pub struct Arena {
    buf: Vec<u8>,
    cursor: usize,
    generation: u32,
    high_water: usize,
}

impl Arena {
    /// Preallocate the block at build/configuration time. The arena never grows.
    pub fn with_capacity(cap: usize) -> Self {
        Arena { buf: vec![0u8; cap], cursor: 0, generation: 0, high_water: 0 }
    }

    /// Bump-allocate `size` bytes at `align`. Returns the byte offset.
    pub fn alloc(&mut self, size: usize, align: usize) -> Result<usize> {
        debug_assert!(align.is_power_of_two());
        let aligned = (self.cursor + align - 1) & !(align - 1);
        let end = aligned.checked_add(size).ok_or(MemError::OutOfMemory)?;
        if end > self.buf.len() {
            return Err(MemError::OutOfMemory);
        }
        self.cursor = end;
        if end > self.high_water {
            self.high_water = end;
        }
        Ok(aligned)
    }

    /// Current bump position — a block-scope mark (`ENTER_SCOPE`, §8.3).
    #[inline]
    pub fn mark(&self) -> usize {
        self.cursor
    }

    /// Reset the bump pointer to a prior mark (`LEAVE_SCOPE`, §8.3). Does not
    /// bump the generation: escape analysis guarantees no live handle points
    /// below the mark (the region-wide generation is the safety net for full
    /// resets, not block scopes).
    #[inline]
    pub fn reset_to(&mut self, mark: usize) {
        debug_assert!(mark <= self.cursor);
        self.cursor = mark;
    }

    /// Whole-region reset (frame `RETURN`, §8.2). Reclaims everything in O(1)
    /// and bumps the generation so any surviving handle into this region
    /// becomes stale and fails validation.
    #[inline]
    pub fn reset(&mut self) {
        self.cursor = 0;
        self.generation = self.generation.wrapping_add(1);
    }

    #[inline]
    pub fn generation(&self) -> u32 {
        self.generation
    }
    #[inline]
    pub fn used(&self) -> usize {
        self.cursor
    }
    #[inline]
    pub fn capacity(&self) -> usize {
        self.buf.len()
    }
    #[inline]
    pub fn high_water(&self) -> usize {
        self.high_water
    }
}

/// Identifier of an arena within a pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArenaId(pub usize);

/// A fixed pool of preallocated arenas; the VM never calls a system allocator on
/// the hot path (§8.1).
pub struct ArenaPool {
    arenas: Vec<Arena>,
    free: Vec<usize>,
}

impl ArenaPool {
    /// Build `count` arenas each of `cap` bytes, all initially free.
    pub fn new(count: usize, cap: usize) -> Self {
        let mut arenas = Vec::with_capacity(count);
        let mut free = Vec::with_capacity(count);
        for i in 0..count {
            arenas.push(Arena::with_capacity(cap));
            free.push(count - 1 - i); // hand out low ids first
        }
        ArenaPool { arenas, free }
    }

    /// Acquire a free arena (e.g. on `CALL`).
    pub fn acquire(&mut self) -> Result<ArenaId> {
        self.free.pop().map(ArenaId).ok_or(MemError::OutOfMemory)
    }

    /// Reset and return an arena to the pool (e.g. on `RETURN`).
    pub fn release(&mut self, id: ArenaId) {
        self.arenas[id.0].reset();
        self.free.push(id.0);
    }

    #[inline]
    pub fn get(&self, id: ArenaId) -> &Arena {
        &self.arenas[id.0]
    }
    #[inline]
    pub fn get_mut(&mut self, id: ArenaId) -> &mut Arena {
        &mut self.arenas[id.0]
    }
    #[inline]
    pub fn available(&self) -> usize {
        self.free.len()
    }
}
