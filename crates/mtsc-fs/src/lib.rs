#![no_std]
//! Storage stack for MTSC-1 (SYS-SPEC §4.2, foundation §12).
//!
//! Modular, target-agnostic pieces shared by the firmware, the emulator, and
//! tests:
//!
//! - [`BlockDevice`] — the 512-byte-sector storage abstraction a board (flash),
//!   the host (file/RAM), or the emulator implements.
//! - [`RamDisk`] — a RAM-backed `BlockDevice` (host, emulator, tests).
//! - [`fat12`] — read **and write** files in the fixed FAT12 layout the MSC
//!   drive uses, operating on an in-memory image.
//! - [`Volume`] — a RAM image of the disk backed by a `BlockDevice`: load at
//!   boot, serve MSC sector reads/writes, and **persist** (`flush`) changes so
//!   edits survive a power cycle. This is the persistence layer the firmware and
//!   emulator share.
//!
//! `no_std` + `alloc`. The FAT layout matches `tools/mkfatimg.py`.

extern crate alloc;

use alloc::vec;
use alloc::vec::Vec;

pub mod fat12;

/// One logical sector.
pub const SECTOR: usize = 512;

/// Storage errors — all recoverable, never a panic (SYS golden rule).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsError {
    /// LBA past the device, or a short buffer.
    OutOfRange,
    /// The FAT image is not a valid superfloppy FAT12.
    BadImage,
    /// No free clusters / directory entries.
    NoSpace,
    /// Underlying device I/O failure.
    Io,
}

/// A fixed-512-byte-sector block device. Boards back this with flash; the host
/// and emulator back it with RAM or a file.
pub trait BlockDevice {
    /// Number of 512-byte blocks.
    fn block_count(&self) -> u32;
    /// Read one 512-byte block into `buf` (must be ≥ 512 bytes).
    fn read_block(&mut self, lba: u32, buf: &mut [u8]) -> Result<(), FsError>;
    /// Write one 512-byte block from `buf` (must be ≥ 512 bytes).
    fn write_block(&mut self, lba: u32, buf: &[u8]) -> Result<(), FsError>;
    /// Write the whole disk image at once. The default writes block-by-block;
    /// flash-backed devices override this to erase + program in bulk (flash
    /// erases at sector granularity, so per-block writes are not possible).
    fn write_all(&mut self, image: &[u8]) -> Result<(), FsError> {
        let blocks = self.block_count();
        for lba in 0..blocks {
            let off = lba as usize * SECTOR;
            if off + SECTOR <= image.len() {
                self.write_block(lba, &image[off..off + SECTOR])?;
            }
        }
        Ok(())
    }
    /// Commit any buffered writes to the backing medium. Default: no-op.
    fn flush(&mut self) -> Result<(), FsError> {
        Ok(())
    }
}

/// A RAM-backed [`BlockDevice`] — the reference device for the host, the
/// emulator, and unit tests. Boards provide their own flash-backed impl.
pub struct RamDisk {
    data: Vec<u8>,
}

impl RamDisk {
    /// A zeroed disk of `blocks` × 512 bytes.
    pub fn new(blocks: u32) -> Self {
        RamDisk { data: vec![0u8; blocks as usize * SECTOR] }
    }

    /// A disk seeded from an existing image (padded to a block boundary).
    pub fn from_image(image: &[u8]) -> Self {
        let blocks = image.len().div_ceil(SECTOR);
        let mut data = vec![0u8; blocks * SECTOR];
        data[..image.len()].copy_from_slice(image);
        RamDisk { data }
    }

    /// The raw image bytes.
    pub fn image(&self) -> &[u8] {
        &self.data
    }
}

impl BlockDevice for RamDisk {
    fn block_count(&self) -> u32 {
        (self.data.len() / SECTOR) as u32
    }
    fn read_block(&mut self, lba: u32, buf: &mut [u8]) -> Result<(), FsError> {
        let off = lba as usize * SECTOR;
        if buf.len() < SECTOR || off + SECTOR > self.data.len() {
            return Err(FsError::OutOfRange);
        }
        buf[..SECTOR].copy_from_slice(&self.data[off..off + SECTOR]);
        Ok(())
    }
    fn write_block(&mut self, lba: u32, buf: &[u8]) -> Result<(), FsError> {
        let off = lba as usize * SECTOR;
        if buf.len() < SECTOR || off + SECTOR > self.data.len() {
            return Err(FsError::OutOfRange);
        }
        self.data[off..off + SECTOR].copy_from_slice(&buf[..SECTOR]);
        Ok(())
    }
}

/// A disk volume: a RAM image of the whole FAT12 disk, backed by a
/// [`BlockDevice`]. The firmware/emulator serves MSC sector traffic from the
/// RAM image (fast, single-writer) and calls [`Volume::flush`] to persist
/// changes to the backing device so edits survive a power cycle.
pub struct Volume<B: BlockDevice> {
    dev: B,
    image: Vec<u8>,
    dirty: bool,
}

impl<B: BlockDevice> Volume<B> {
    /// Load the whole device into a RAM image.
    pub fn load(mut dev: B) -> Result<Self, FsError> {
        let blocks = dev.block_count();
        let mut image = vec![0u8; blocks as usize * SECTOR];
        let mut blk = [0u8; SECTOR];
        for lba in 0..blocks {
            dev.read_block(lba, &mut blk)?;
            image[lba as usize * SECTOR..(lba as usize + 1) * SECTOR].copy_from_slice(&blk);
        }
        Ok(Volume { dev, image, dirty: false })
    }

    /// `true` if the loaded image is a valid FAT12 superfloppy.
    pub fn is_valid(&self) -> bool {
        fat12::Bpb::parse(&self.image).is_some()
    }

    /// Overwrite the RAM image with `image` and mark dirty (used when the
    /// backing device is blank and we seed the built-in default).
    pub fn reset_to(&mut self, image: &[u8]) {
        let n = image.len().min(self.image.len());
        self.image[..n].copy_from_slice(&image[..n]);
        for b in &mut self.image[n..] {
            *b = 0;
        }
        self.dirty = true;
    }

    /// The raw image (for MSC sector reads / inspection).
    pub fn image(&self) -> &[u8] {
        &self.image
    }

    /// Serve one MSC sector read.
    pub fn read_sector(&self, lba: u32, buf: &mut [u8]) -> Result<(), FsError> {
        let off = lba as usize * SECTOR;
        if buf.len() < SECTOR || off + SECTOR > self.image.len() {
            return Err(FsError::OutOfRange);
        }
        buf[..SECTOR].copy_from_slice(&self.image[off..off + SECTOR]);
        Ok(())
    }

    /// Serve one MSC sector write into the RAM image (marks the volume dirty).
    /// Out-of-range writes are ignored so a host read-ahead past the disk end
    /// cannot fault.
    pub fn write_sector(&mut self, lba: u32, buf: &[u8]) -> Result<(), FsError> {
        if buf.len() < SECTOR {
            return Err(FsError::OutOfRange);
        }
        let off = lba as usize * SECTOR;
        if off + SECTOR <= self.image.len() {
            self.image[off..off + SECTOR].copy_from_slice(&buf[..SECTOR]);
            self.dirty = true;
        }
        Ok(())
    }

    /// Persist the RAM image to the backing device if it changed. Idempotent.
    /// Uses [`BlockDevice::write_all`] so flash devices can erase + program in
    /// one bulk operation.
    pub fn flush(&mut self) -> Result<(), FsError> {
        if !self.dirty {
            return Ok(());
        }
        self.dev.write_all(&self.image)?;
        self.dev.flush()?;
        self.dirty = false;
        Ok(())
    }

    /// `true` since the last [`flush`](Self::flush).
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Recover the backing device (e.g. to inspect what was persisted, or to
    /// hand it to a fresh `Volume` simulating a power cycle).
    pub fn into_device(self) -> B {
        self.dev
    }

    /// Read a file by 8.3 name into `out` (for the on-chip compiler).
    pub fn read_file(&self, name83: &[u8; 11], out: &mut alloc::string::String) -> Option<usize> {
        fat12::read_file(&self.image, name83, out)
    }

    /// Write/replace a file by 8.3 name (used by the emulator's virtual MSC and
    /// tests; on real hardware the host OS performs the FAT writes).
    pub fn write_file(&mut self, name83: &[u8; 11], data: &[u8]) -> Result<(), FsError> {
        fat12::write_file(&mut self.image, name83, data)?;
        self.dirty = true;
        Ok(())
    }
}
