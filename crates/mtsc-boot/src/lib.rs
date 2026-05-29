#![no_std]
//! Boot, flashing & OTA (SYS-SPEC §5).
//!
//! This crate provides the UF2 block engine (§5.2) — the Microsoft USB Flashing
//! Format used for drag-and-drop firmware install — plus the family-ID
//! compatibility gate and the [`Bootloader`] trait surface for new
//! architectures (§5.4). The per-block encoder is allocation-free; the
//! whole-image builder uses `alloc`.

extern crate alloc;

pub mod uf2;

pub use uf2::{
    Uf2Block, Uf2Builder, RP2040_FAMILY_ID, UF2_BLOCK_SIZE, UF2_FLAG_FAMILY_ID, UF2_MAGIC_END,
    UF2_MAGIC_START0, UF2_MAGIC_START1, UF2_PAYLOAD,
};

/// Where a bootloader may place writable/executable native code (VM-SPEC §7A.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemRegion {
    pub start: u32,
    pub len: u32,
}

/// The pluggable bootloader surface for a new architecture (SYS-SPEC §5.4).
///
/// Implementing this (plus `BlockDevice`/`UsbStack`/`HalTrait`) is the entire
/// porting surface for a new family's boot path. Boards whose ROM already
/// provides a UF2 bootloader (e.g. the RP2040 bootrom) supply a thin adapter.
pub trait Bootloader {
    fn family_id(&self) -> u32;
    /// Feed one UF2 block; returns the running progress or a flash error.
    fn accept_uf2_block(&mut self, blk: &Uf2Block) -> Result<Progress, FlashError>;
    /// The executable region for JIT/native placement.
    fn executable_region(&self) -> MemRegion;
    /// Commit the freshly written image (A/B switch) and reset into it.
    fn commit_and_reset(&mut self) -> !;
    /// Roll back to the previous bank (on failed first boot).
    fn rollback(&mut self);
}

/// Progress reported while accepting UF2 blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub accepted: u32,
    pub total: u32,
}

impl Progress {
    pub fn is_complete(self) -> bool {
        self.total != 0 && self.accepted >= self.total
    }
}

/// Flash write failure modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlashError {
    /// The block's family ID did not match this board — ignored, not a brick.
    WrongFamily,
    /// The target address was outside the writable region.
    OutOfRange,
    /// A low-level flash program/erase failure.
    Hardware,
}
