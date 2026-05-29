//! Generation-checked handle table (VM-SPEC §8.4).
//!
//! Objects are referenced only by 16-bit handles into this table; the language
//! exposes no raw pointers. Each entry records the region it belongs to and the
//! region generation at which it was created. Dereference validates that the
//! entry is live and its generation still matches the region — so a handle into
//! a region that has been reset (which bumps the region generation) fails
//! validation deterministically rather than dangling.

use crate::{Handle, MemError, Result};
use alloc::vec;
use alloc::vec::Vec;

/// Identifier of a memory region (a frame/block arena or the long-lived heap).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionId(pub u16);

struct Entry<T> {
    value: Option<T>,
    region: u16,
    created_gen: u32,
}

/// A compact generational table mapping a [`Handle`] to a stored object `T`.
pub struct HandleTable<T> {
    entries: Vec<Entry<T>>,
    region_gen: Vec<u32>,
    free: Vec<u16>,
    capacity: usize,
    live: usize,
    high_water: usize,
}

impl<T> HandleTable<T> {
    /// Create a table bounded to `capacity` live objects across `num_regions`.
    pub fn new(capacity: usize, num_regions: usize) -> Self {
        debug_assert!(capacity <= u16::MAX as usize + 1);
        HandleTable {
            entries: Vec::new(),
            region_gen: vec![0u32; num_regions.max(1)],
            free: Vec::new(),
            capacity,
            live: 0,
            high_water: 0,
        }
    }

    /// Allocate a handle for `value` in `region`.
    pub fn alloc(&mut self, region: RegionId, value: T) -> Result<Handle> {
        let created_gen = *self.region_gen.get(region.0 as usize).ok_or(MemError::StaleHandle)?;
        let idx = if let Some(i) = self.free.pop() {
            let e = &mut self.entries[i as usize];
            e.value = Some(value);
            e.region = region.0;
            e.created_gen = created_gen;
            i
        } else {
            if self.entries.len() >= self.capacity {
                return Err(MemError::HandleTableFull);
            }
            let i = self.entries.len() as u16;
            self.entries.push(Entry { value: Some(value), region: region.0, created_gen });
            i
        };
        self.live += 1;
        if self.live > self.high_water {
            self.high_water = self.live;
        }
        Ok(idx)
    }

    #[inline]
    fn validate(&self, h: Handle) -> Result<&Entry<T>> {
        let e = self.entries.get(h as usize).ok_or(MemError::StaleHandle)?;
        if e.value.is_none() {
            return Err(MemError::StaleHandle);
        }
        if e.created_gen != self.region_gen[e.region as usize] {
            return Err(MemError::StaleHandle);
        }
        Ok(e)
    }

    pub fn get(&self, h: Handle) -> Result<&T> {
        let e = self.validate(h)?;
        Ok(e.value.as_ref().expect("validated entry has a value"))
    }

    pub fn get_mut(&mut self, h: Handle) -> Result<&mut T> {
        // Re-run validation by value to avoid an immutable borrow overlapping.
        let e = self.entries.get(h as usize).ok_or(MemError::StaleHandle)?;
        if e.value.is_none() || e.created_gen != self.region_gen[e.region as usize] {
            return Err(MemError::StaleHandle);
        }
        Ok(self.entries[h as usize].value.as_mut().expect("validated"))
    }

    /// Explicitly free a single handle (used by the RC heap path).
    pub fn free(&mut self, h: Handle) -> Result<()> {
        let e = self.entries.get_mut(h as usize).ok_or(MemError::StaleHandle)?;
        if e.value.take().is_some() {
            self.live -= 1;
            self.free.push(h);
            Ok(())
        } else {
            Err(MemError::StaleHandle)
        }
    }

    /// Reset a whole region (frame/block arena reclamation, §8.4): bump its
    /// generation and free every entry it owns. Surviving handles into the
    /// region now fail validation.
    pub fn reset_region(&mut self, region: RegionId) {
        let r = region.0 as usize;
        if r >= self.region_gen.len() {
            return;
        }
        self.region_gen[r] = self.region_gen[r].wrapping_add(1);
        for (i, e) in self.entries.iter_mut().enumerate() {
            if e.region == region.0 && e.value.take().is_some() {
                self.live -= 1;
                self.free.push(i as u16);
            }
        }
    }

    #[inline]
    pub fn live(&self) -> usize {
        self.live
    }
    #[inline]
    pub fn high_water(&self) -> usize {
        self.high_water
    }
    #[inline]
    pub fn capacity(&self) -> usize {
        self.capacity
    }
}
