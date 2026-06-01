//! Read and write files in the fixed FAT12 "superfloppy" layout used by the
//! MSC drive (matches `tools/mkfatimg.py`). Operates on an in-memory image.
//!
//! Layout (per `mkfatimg.py`): 512-byte sectors, 1 sector/cluster, 2 FATs,
//! a 16-entry root directory, data area starting at cluster 2. The reader
//! parses the BPB so geometry is not hard-coded; the writer assumes this layout.

use crate::{FsError, SECTOR};

fn rd_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

/// Geometry parsed from the BIOS Parameter Block (sector 0).
pub struct Bpb {
    pub bytes_per_sector: usize,
    pub sectors_per_cluster: usize,
    pub reserved: usize,
    pub num_fats: usize,
    pub root_entries: usize,
    pub sectors_per_fat: usize,
}

impl Bpb {
    /// Parse + validate the BPB; `None` if not a 512-byte FAT12 superfloppy.
    pub fn parse(disk: &[u8]) -> Option<Bpb> {
        if disk.len() < SECTOR || disk[510] != 0x55 || disk[511] != 0xAA {
            return None;
        }
        let bytes_per_sector = rd_u16(disk, 11) as usize;
        if bytes_per_sector != SECTOR {
            return None;
        }
        let bpb = Bpb {
            bytes_per_sector,
            sectors_per_cluster: disk[13] as usize,
            reserved: rd_u16(disk, 14) as usize,
            num_fats: disk[16] as usize,
            root_entries: rd_u16(disk, 17) as usize,
            sectors_per_fat: rd_u16(disk, 22) as usize,
        };
        if bpb.sectors_per_cluster == 0 || bpb.num_fats == 0 || bpb.sectors_per_fat == 0 {
            return None;
        }
        Some(bpb)
    }
    fn fat_start(&self) -> usize {
        self.reserved * self.bytes_per_sector
    }
    fn fat_bytes(&self) -> usize {
        self.sectors_per_fat * self.bytes_per_sector
    }
    fn root_start(&self) -> usize {
        (self.reserved + self.num_fats * self.sectors_per_fat) * self.bytes_per_sector
    }
    fn root_sectors(&self) -> usize {
        (self.root_entries * 32).div_ceil(self.bytes_per_sector)
    }
    fn data_start(&self) -> usize {
        self.root_start() + self.root_sectors() * self.bytes_per_sector
    }
    fn cluster_bytes(&self) -> usize {
        self.sectors_per_cluster * self.bytes_per_sector
    }
    fn cluster_offset(&self, cluster: u16) -> usize {
        self.data_start() + (cluster as usize - 2) * self.cluster_bytes()
    }
    /// Total data clusters that fit in the image.
    fn cluster_count(&self, disk_len: usize) -> u16 {
        if disk_len <= self.data_start() {
            return 0;
        }
        ((disk_len - self.data_start()) / self.cluster_bytes()).min(0xFF0) as u16
    }
    /// Read a FAT12 entry for `cluster` (first FAT).
    fn fat_entry(&self, disk: &[u8], cluster: u16) -> u16 {
        let idx = cluster as usize + (cluster as usize / 2); // ×1.5
        let off = self.fat_start() + idx;
        if off + 1 >= disk.len() {
            return 0xFFF;
        }
        let pair = u16::from_le_bytes([disk[off], disk[off + 1]]);
        if cluster & 1 == 0 {
            pair & 0x0FFF
        } else {
            pair >> 4
        }
    }
    /// Set a FAT12 entry for `cluster` in **all** FAT copies (write side).
    fn set_fat_entry(&self, disk: &mut [u8], cluster: u16, value: u16) {
        let idx = cluster as usize + (cluster as usize / 2);
        let v = value & 0x0FFF;
        for fat in 0..self.num_fats {
            let off = self.fat_start() + fat * self.fat_bytes() + idx;
            if off + 1 >= disk.len() {
                continue;
            }
            let pair = u16::from_le_bytes([disk[off], disk[off + 1]]);
            let merged =
                if cluster & 1 == 0 { (pair & 0xF000) | v } else { (pair & 0x000F) | (v << 4) };
            let b = merged.to_le_bytes();
            disk[off] = b[0];
            disk[off + 1] = b[1];
        }
    }
}

/// Read the file named `name83` (e.g. `b"MAIN    TS "`) into `out`, returning
/// the bytes read, or `None` if not found.
pub fn read_file(disk: &[u8], name83: &[u8; 11], out: &mut alloc::string::String) -> Option<usize> {
    let bpb = Bpb::parse(disk)?;
    let (cluster, size) = find_entry(&bpb, disk, name83)?.1;

    out.clear();
    let mut remaining = size;
    let cbytes = bpb.cluster_bytes();
    let mut cluster = cluster;
    let mut guard = 0;
    while remaining > 0 && (2..0xFF0).contains(&cluster) {
        let off = bpb.cluster_offset(cluster);
        let take = remaining.min(cbytes);
        if off + take > disk.len() {
            break;
        }
        for &b in &disk[off..off + take] {
            out.push(b as char);
        }
        remaining -= take;
        cluster = bpb.fat_entry(disk, cluster);
        guard += 1;
        if guard > 4096 {
            break;
        }
    }
    Some(size - remaining)
}

/// Find a root-dir entry by 8.3 name. Returns `(entry_offset, (first_cluster, size))`.
fn find_entry(bpb: &Bpb, disk: &[u8], name83: &[u8; 11]) -> Option<(usize, (u16, usize))> {
    let root = bpb.root_start();
    for i in 0..bpb.root_entries {
        let e = root + i * 32;
        if e + 32 > disk.len() {
            break;
        }
        let first = disk[e];
        if first == 0x00 {
            break;
        }
        if first == 0xE5 {
            continue;
        }
        let attr = disk[e + 11];
        if attr & 0x0F == 0x0F || attr & 0x08 != 0 {
            continue; // LFN / volume label
        }
        if &disk[e..e + 11] == name83.as_slice() {
            let cluster = rd_u16(disk, e + 26);
            let size = u32::from_le_bytes([disk[e + 28], disk[e + 29], disk[e + 30], disk[e + 31]])
                as usize;
            return Some((e, (cluster, size)));
        }
    }
    None
}

/// Free a cluster chain starting at `start` (set its FAT entries to 0).
fn free_chain(bpb: &Bpb, disk: &mut [u8], start: u16) {
    let mut c = start;
    let mut guard = 0;
    while (2..0xFF0).contains(&c) {
        let next = bpb.fat_entry(disk, c);
        bpb.set_fat_entry(disk, c, 0);
        c = next;
        guard += 1;
        if guard > 4096 {
            break;
        }
    }
}

/// Write (create or replace) the file `name83` with `data`. Reuses the existing
/// directory entry if present, frees its old chain, allocates a fresh chain
/// from free clusters, and updates both FAT copies and the directory entry.
pub fn write_file(disk: &mut [u8], name83: &[u8; 11], data: &[u8]) -> Result<(), FsError> {
    let bpb = Bpb::parse(disk).ok_or(FsError::BadImage)?;
    let cbytes = bpb.cluster_bytes();
    let total_clusters = bpb.cluster_count(disk.len());

    // Locate or allocate a directory slot, freeing any existing chain.
    let entry_off = match find_entry(&bpb, disk, name83) {
        Some((off, (old_start, _))) => {
            if (2..0xFF0).contains(&old_start) {
                free_chain(&bpb, disk, old_start);
            }
            off
        }
        None => alloc_dir_entry(&bpb, disk).ok_or(FsError::NoSpace)?,
    };

    // Clusters needed (a 0-byte file uses none).
    let need = data.len().div_ceil(cbytes.max(1));

    // Collect `need` free clusters (FAT entry == 0), clusters numbered from 2.
    let mut chain: alloc::vec::Vec<u16> = alloc::vec::Vec::with_capacity(need);
    let mut c = 2u16;
    while chain.len() < need && c < total_clusters + 2 {
        if bpb.fat_entry(disk, c) == 0 {
            chain.push(c);
        }
        c += 1;
    }
    if chain.len() < need {
        return Err(FsError::NoSpace);
    }

    // Link the chain in the FAT(s) and copy the data into the data clusters.
    for (i, &cl) in chain.iter().enumerate() {
        let next = if i + 1 < chain.len() { chain[i + 1] } else { 0xFFF };
        bpb.set_fat_entry(disk, cl, next);
        let off = bpb.cluster_offset(cl);
        if off + cbytes > disk.len() {
            return Err(FsError::OutOfRange);
        }
        let start = i * cbytes;
        let take = (data.len() - start).min(cbytes);
        disk[off..off + take].copy_from_slice(&data[start..start + take]);
        for b in &mut disk[off + take..off + cbytes] {
            *b = 0; // zero the tail of the last cluster
        }
    }

    // Write the directory entry: 8.3 name, archive attr, first cluster, size.
    let first = chain.first().copied().unwrap_or(0);
    disk[entry_off..entry_off + 11].copy_from_slice(name83);
    disk[entry_off + 11] = 0x20; // attr: archive
    for b in &mut disk[entry_off + 12..entry_off + 26] {
        *b = 0; // reserved / time fields
    }
    let fc = first.to_le_bytes();
    disk[entry_off + 26] = fc[0];
    disk[entry_off + 27] = fc[1];
    let sz = (data.len() as u32).to_le_bytes();
    disk[entry_off + 28..entry_off + 32].copy_from_slice(&sz);
    Ok(())
}

/// Format `disk` as a fresh, empty FAT12 superfloppy (matching the
/// `mkfatimg.py` layout: 512 B/sector, 1 sector/cluster, 2 FATs, 16 root
/// entries; FAT0 @ sector 1, root @ sector 3, data @ cluster 2 = sector 4).
/// `total_sectors` is the disk size in sectors (e.g. 64 = 32 KiB).
pub fn format(disk: &mut [u8], total_sectors: u16) {
    for b in disk.iter_mut() {
        *b = 0;
    }
    disk[0] = 0xEB;
    disk[1] = 0x3C;
    disk[2] = 0x90; // jump
    disk[3..11].copy_from_slice(b"MTSC-1  "); // OEM
    disk[11..13].copy_from_slice(&(SECTOR as u16).to_le_bytes()); // bytes/sector
    disk[13] = 1; // sectors/cluster
    disk[14..16].copy_from_slice(&1u16.to_le_bytes()); // reserved sectors
    disk[16] = 2; // number of FATs
    disk[17..19].copy_from_slice(&16u16.to_le_bytes()); // root entries
    disk[19..21].copy_from_slice(&total_sectors.to_le_bytes()); // total sectors
    disk[21] = 0xF8; // media descriptor
    disk[22..24].copy_from_slice(&1u16.to_le_bytes()); // sectors/FAT
    disk[510] = 0x55;
    disk[511] = 0xAA;
    // Reserved cluster entries 0 (media) and 1 (EOC) in every FAT.
    if let Some(bpb) = Bpb::parse(disk) {
        bpb.set_fat_entry(disk, 0, 0xFF8);
        bpb.set_fat_entry(disk, 1, 0xFFF);
    }
}

/// Find a free root-directory slot (`0x00` end-marker or `0xE5` deleted),
/// preserving the trailing end-marker when claiming a fresh slot.
fn alloc_dir_entry(bpb: &Bpb, disk: &mut [u8]) -> Option<usize> {
    let root = bpb.root_start();
    for i in 0..bpb.root_entries {
        let e = root + i * 32;
        if e + 32 > disk.len() {
            return None;
        }
        let first = disk[e];
        if first == 0xE5 {
            return Some(e);
        }
        if first == 0x00 {
            // Claim this slot; the next stays 0x00 as the end marker (already zeroed).
            return Some(e);
        }
    }
    None
}
