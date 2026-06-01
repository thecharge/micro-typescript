//! RP2040 flash-backed [`BlockDevice`] for persisting the app drive
//! (foundation §12 storage stack). Reads are memory-mapped (XIP); persistence
//! erases + reprograms a reserved flash region in one bulk `write_all`.
//!
//! The disk lives at a fixed offset well past the firmware image, so flashing
//! firmware (which only touches the low region) never disturbs saved edits.

use mtsc_fs::{BlockDevice, FsError, SECTOR};

/// Reserved flash offset for the app disk: 1 MiB in (the firmware is ~160 KiB,
/// so there is no overlap), giving a 64 KiB region = the drive size.
const FLASH_OFFSET: u32 = 0x10_0000;
const XIP_BASE: usize = 0x1000_0000;
/// App drive size (must match `DISK_BYTES` and be a multiple of the 4 KiB erase
/// sector — 64 KiB = 16 sectors).
pub const DISK_BYTES: usize = 65536;

/// A `BlockDevice` over the reserved RP2040 flash region.
pub struct FlashBlock;

impl FlashBlock {
    pub fn new() -> Self {
        FlashBlock
    }
}

impl BlockDevice for FlashBlock {
    fn block_count(&self) -> u32 {
        (DISK_BYTES / SECTOR) as u32
    }

    fn read_block(&mut self, lba: u32, buf: &mut [u8]) -> Result<(), FsError> {
        let off = lba as usize * SECTOR;
        if buf.len() < SECTOR || off + SECTOR > DISK_BYTES {
            return Err(FsError::OutOfRange);
        }
        let src = (XIP_BASE + FLASH_OFFSET as usize + off) as *const u8;
        // SAFETY: read-only access to memory-mapped flash within the reserved
        // region; bounds checked above.
        unsafe {
            core::ptr::copy_nonoverlapping(src, buf.as_mut_ptr(), SECTOR);
        }
        Ok(())
    }

    fn write_block(&mut self, _lba: u32, _buf: &[u8]) -> Result<(), FsError> {
        // Flash erases at 4 KiB granularity, so single-block writes are not
        // possible; the volume persists via `write_all` (bulk erase + program).
        Err(FsError::Io)
    }

    fn write_all(&mut self, image: &[u8]) -> Result<(), FsError> {
        let len = image.len().min(DISK_BYTES);
        // `rp2040-flash` runs the erase/program from RAM with the SSI taken out
        // of XIP; wrap in a critical section (single-core firmware) so no
        // interrupt handler executes from flash mid-operation.
        cortex_m::interrupt::free(|_| {
            // SAFETY: the reserved region never overlaps the firmware; `len` is a
            // multiple of the 4 KiB erase sector; runs with interrupts masked.
            // use_boot2 = false: do NOT re-run the board's custom boot2 (that
            // path corrupted the boot region before); rp2040-flash restores XIP
            // with its generic sequence instead. The disk lives at +1 MiB, far
            // from the firmware/boot2, so this never touches executable flash.
            unsafe {
                rp2040_flash::flash::flash_range_erase_and_program(FLASH_OFFSET, &image[..len], false);
            }
        });
        Ok(())
    }
}
