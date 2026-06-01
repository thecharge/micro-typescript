//! Mass-storage class: the SCSI block bridge.
//!
//! TinyUSB hands MSC traffic to four hot callbacks — capacity, READ(10),
//! WRITE(10), and a "is media ready" probe. They all funnel through the
//! [`Storage`] trait so the transport never touches the disk directly. The host
//! reads/writes in 512-byte logical blocks, but TinyUSB delivers each block in
//! endpoint-sized chunks, so every call carries an `(lba, offset)` cursor and a
//! buffer no larger than the remaining bytes in that block.

use mtsc_fs::{BlockDevice, FsError, Volume, SECTOR};

/// What the MSC class needs from the backing disk. Implemented by
/// [`mtsc_fs::Volume`]; mockable in tests.
pub trait Storage {
    /// Number of addressable 512-byte logical blocks.
    fn block_count(&self) -> u32;
    /// Logical block size in bytes (always 512 for the superfloppy layout).
    fn block_size(&self) -> u32 {
        SECTOR as u32
    }
    /// `true` when reads/writes may be served (media present, not busy).
    fn ready(&self) -> bool {
        true
    }
    /// Read `buf.len()` bytes starting at byte `offset` within block `lba`.
    /// Returns bytes read, or a negative SCSI error.
    fn read10(&mut self, lba: u32, offset: u32, buf: &mut [u8]) -> i32;
    /// Write `buf` starting at byte `offset` within block `lba`. Returns bytes
    /// written, or a negative SCSI error.
    fn write10(&mut self, lba: u32, offset: u32, buf: &[u8]) -> i32;
}

/// Clamp a within-block `(offset, len)` to the logical block boundary so a
/// chunked transfer can never run past sector end. Returns the usable length.
fn clamp(offset: u32, len: usize) -> usize {
    let room = SECTOR.saturating_sub(offset as usize);
    len.min(room)
}

impl<B: BlockDevice> Storage for Volume<B> {
    fn block_count(&self) -> u32 {
        (self.image().len() / SECTOR) as u32
    }

    fn ready(&self) -> bool {
        // Media is ready once a valid FAT12 image is loaded.
        self.is_valid()
    }

    fn read10(&mut self, lba: u32, offset: u32, buf: &mut [u8]) -> i32 {
        let n = clamp(offset, buf.len());
        if n == 0 {
            return 0;
        }
        let mut blk = [0u8; SECTOR];
        match self.read_sector(lba, &mut blk) {
            Ok(()) => {
                let start = offset as usize;
                buf[..n].copy_from_slice(&blk[start..start + n]);
                n as i32
            }
            Err(FsError::OutOfRange) => {
                // A host read past the disk end (FAT probing) is benign: zero-fill.
                for b in buf[..n].iter_mut() {
                    *b = 0;
                }
                n as i32
            }
            Err(_) => -1,
        }
    }

    fn write10(&mut self, lba: u32, offset: u32, buf: &[u8]) -> i32 {
        let n = clamp(offset, buf.len());
        if n == 0 {
            return 0;
        }
        // Read-modify-write the logical block so sub-block chunks compose.
        let mut blk = [0u8; SECTOR];
        if self.read_sector(lba, &mut blk).is_err() {
            // Past the end of the disk — silently drop (never fault the host).
            return n as i32;
        }
        let start = offset as usize;
        blk[start..start + n].copy_from_slice(&buf[..n]);
        match self.write_sector(lba, &blk) {
            Ok(()) => n as i32,
            Err(_) => -1,
        }
    }
}
