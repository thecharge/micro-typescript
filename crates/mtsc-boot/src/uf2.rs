//! UF2 format handling (SYS-SPEC §5.2).
//!
//! A UF2 file is a sequence of self-contained 512-byte blocks (32-byte header +
//! ≤476-byte payload + trailing magic) so blocks may arrive in any order over
//! MSC and FAT block writes stay aligned. Each block carries `blockNo`/
//! `numBlocks` for completion and an optional `familyID` so a board can ignore
//! firmware for the wrong family rather than brick.

extern crate alloc;
use alloc::vec::Vec;

pub const UF2_MAGIC_START0: u32 = 0x0A32_4655; // "UF2\n"
pub const UF2_MAGIC_START1: u32 = 0x9E5D_5157;
pub const UF2_MAGIC_END: u32 = 0x0AB1_6F30;
/// `flags`: the block's `familyID`/`fileSize` field carries a family ID.
pub const UF2_FLAG_FAMILY_ID: u32 = 0x0000_2000;
/// RP2040 UF2 family ID (registered by Raspberry Pi).
pub const RP2040_FAMILY_ID: u32 = 0xe48b_ff56;

pub const UF2_BLOCK_SIZE: usize = 512;
/// Conventional payload bytes per block (RP2040 uses 256).
pub const UF2_PAYLOAD: usize = 256;
const DATA_CAPACITY: usize = 476;

/// A decoded UF2 block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Uf2Block {
    pub flags: u32,
    pub target_addr: u32,
    pub payload_size: u32,
    pub block_no: u32,
    pub num_blocks: u32,
    /// `familyID` when `flags & UF2_FLAG_FAMILY_ID`, else `fileSize`.
    pub family_or_size: u32,
    pub data: [u8; DATA_CAPACITY],
}

impl Uf2Block {
    /// The family ID if this block declares one (SYS-SPEC §5.2 gating).
    pub fn family_id(&self) -> Option<u32> {
        if self.flags & UF2_FLAG_FAMILY_ID != 0 {
            Some(self.family_or_size)
        } else {
            None
        }
    }

    /// The active payload slice.
    pub fn payload(&self) -> &[u8] {
        &self.data[..(self.payload_size as usize).min(DATA_CAPACITY)]
    }

    /// Encode to the fixed 512-byte on-disk form (allocation-free).
    pub fn encode(&self) -> [u8; UF2_BLOCK_SIZE] {
        fn put(buf: &mut [u8], off: usize, v: u32) {
            buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
        }
        let mut b = [0u8; UF2_BLOCK_SIZE];
        put(&mut b, 0, UF2_MAGIC_START0);
        put(&mut b, 4, UF2_MAGIC_START1);
        put(&mut b, 8, self.flags);
        put(&mut b, 12, self.target_addr);
        put(&mut b, 16, self.payload_size);
        put(&mut b, 20, self.block_no);
        put(&mut b, 24, self.num_blocks);
        put(&mut b, 28, self.family_or_size);
        let n = (self.payload_size as usize).min(DATA_CAPACITY);
        b[32..32 + n].copy_from_slice(&self.data[..n]);
        put(&mut b, UF2_BLOCK_SIZE - 4, UF2_MAGIC_END);
        b
    }

    /// Decode from a 512-byte block, validating the magics.
    pub fn decode(buf: &[u8]) -> Option<Uf2Block> {
        if buf.len() < UF2_BLOCK_SIZE {
            return None;
        }
        let r =
            |off: usize| u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]]);
        if r(0) != UF2_MAGIC_START0
            || r(4) != UF2_MAGIC_START1
            || r(UF2_BLOCK_SIZE - 4) != UF2_MAGIC_END
        {
            return None;
        }
        let mut data = [0u8; DATA_CAPACITY];
        data.copy_from_slice(&buf[32..32 + DATA_CAPACITY]);
        Some(Uf2Block {
            flags: r(8),
            target_addr: r(12),
            payload_size: r(16),
            block_no: r(20),
            num_blocks: r(24),
            family_or_size: r(28),
            data,
        })
    }
}

/// Builds a UF2 image from one or more loadable segments.
pub struct Uf2Builder {
    family_id: u32,
    /// (target_addr, bytes) of each `payload_size`-sized chunk, in order.
    chunks: Vec<(u32, Vec<u8>)>,
    payload_size: usize,
}

impl Uf2Builder {
    pub fn new(family_id: u32) -> Self {
        Uf2Builder { family_id, chunks: Vec::new(), payload_size: UF2_PAYLOAD }
    }

    /// Add a loadable segment at physical address `addr`. The segment is split
    /// into `payload_size`-byte chunks, each becoming one UF2 block.
    pub fn add_segment(&mut self, addr: u32, bytes: &[u8]) {
        let ps = self.payload_size;
        let mut off = 0usize;
        while off < bytes.len() {
            let end = (off + ps).min(bytes.len());
            let mut chunk = Vec::with_capacity(ps);
            chunk.extend_from_slice(&bytes[off..end]);
            self.chunks.push((addr + off as u32, chunk));
            off = end;
        }
    }

    /// Emit the complete `.uf2` byte stream.
    pub fn build(&self) -> Vec<u8> {
        let total = self.chunks.len() as u32;
        let mut out = Vec::with_capacity(self.chunks.len() * UF2_BLOCK_SIZE);
        for (i, (addr, chunk)) in self.chunks.iter().enumerate() {
            let mut data = [0u8; DATA_CAPACITY];
            data[..chunk.len()].copy_from_slice(chunk);
            let block = Uf2Block {
                flags: UF2_FLAG_FAMILY_ID,
                target_addr: *addr,
                payload_size: chunk.len() as u32,
                block_no: i as u32,
                num_blocks: total,
                family_or_size: self.family_id,
                data,
            };
            out.extend_from_slice(&block.encode());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_encode_decode_roundtrip() {
        let mut data = [0u8; DATA_CAPACITY];
        data[..4].copy_from_slice(&[1, 2, 3, 4]);
        let b = Uf2Block {
            flags: UF2_FLAG_FAMILY_ID,
            target_addr: 0x1000_0000,
            payload_size: 4,
            block_no: 0,
            num_blocks: 1,
            family_or_size: RP2040_FAMILY_ID,
            data,
        };
        let bytes = b.encode();
        assert_eq!(bytes.len(), UF2_BLOCK_SIZE);
        let back = Uf2Block::decode(&bytes).expect("decode");
        assert_eq!(back, b);
        assert_eq!(back.family_id(), Some(RP2040_FAMILY_ID));
        assert_eq!(back.payload(), &[1, 2, 3, 4]);
    }

    #[test]
    fn rejects_bad_magic() {
        let buf = [0u8; UF2_BLOCK_SIZE];
        assert!(Uf2Block::decode(&buf).is_none());
    }

    #[test]
    fn builder_splits_into_blocks_at_address() {
        let mut b = Uf2Builder::new(RP2040_FAMILY_ID);
        let seg: Vec<u8> = (0..(UF2_PAYLOAD as u32 + 10)).map(|i| i as u8).collect();
        b.add_segment(0x1000_0000, &seg);
        let image = b.build();
        // 266 bytes at 256/block → 2 blocks → 1024 bytes.
        assert_eq!(image.len(), 2 * UF2_BLOCK_SIZE);
        let b0 = Uf2Block::decode(&image[..UF2_BLOCK_SIZE]).unwrap();
        let b1 = Uf2Block::decode(&image[UF2_BLOCK_SIZE..]).unwrap();
        assert_eq!(b0.target_addr, 0x1000_0000);
        assert_eq!(b0.payload_size, UF2_PAYLOAD as u32);
        assert_eq!(b0.num_blocks, 2);
        assert_eq!(b1.target_addr, 0x1000_0000 + UF2_PAYLOAD as u32);
        assert_eq!(b1.payload_size, 10);
        assert_eq!(b1.block_no, 1);
    }

    #[test]
    fn family_id_gating() {
        let mut b = Uf2Builder::new(0x1234_5678);
        b.add_segment(0, &[0u8; 4]);
        let block = Uf2Block::decode(&b.build()[..UF2_BLOCK_SIZE]).unwrap();
        assert_eq!(block.family_id(), Some(0x1234_5678));
        assert_ne!(block.family_id(), Some(RP2040_FAMILY_ID)); // wrong family ignored
    }
}
