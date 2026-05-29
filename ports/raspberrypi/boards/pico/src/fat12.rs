//! Minimal read-only FAT12 reader (SYS-SPEC §4.2 storage stack, read side).
//!
//! Just enough to locate a file by 8.3 name in the root directory and read its
//! contents by following the FAT12 cluster chain. Operates directly on the raw
//! disk image bytes the USB-MSC layer serves to the host, so host edits are
//! visible to the device (single-writer: host writes, device reads).

const SECTOR: usize = 512;

fn rd_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

/// Geometry parsed from the BPB.
struct Bpb {
    bytes_per_sector: usize,
    sectors_per_cluster: usize,
    reserved: usize,
    num_fats: usize,
    root_entries: usize,
    sectors_per_fat: usize,
}

impl Bpb {
    fn parse(disk: &[u8]) -> Option<Bpb> {
        if disk.len() < SECTOR || disk[510] != 0x55 || disk[511] != 0xAA {
            return None;
        }
        let bytes_per_sector = rd_u16(disk, 11) as usize;
        if bytes_per_sector != SECTOR {
            return None;
        }
        Some(Bpb {
            bytes_per_sector,
            sectors_per_cluster: disk[13] as usize,
            reserved: rd_u16(disk, 14) as usize,
            num_fats: disk[16] as usize,
            root_entries: rd_u16(disk, 17) as usize,
            sectors_per_fat: rd_u16(disk, 22) as usize,
        })
    }
    fn fat_start(&self) -> usize {
        self.reserved * self.bytes_per_sector
    }
    fn root_start(&self) -> usize {
        (self.reserved + self.num_fats * self.sectors_per_fat) * self.bytes_per_sector
    }
    fn root_sectors(&self) -> usize {
        (self.root_entries * 32 + self.bytes_per_sector - 1) / self.bytes_per_sector
    }
    fn data_start(&self) -> usize {
        self.root_start() + self.root_sectors() * self.bytes_per_sector
    }
    fn cluster_bytes(&self) -> usize {
        self.sectors_per_cluster * self.bytes_per_sector
    }
    /// Byte offset of a data cluster (clusters are numbered from 2).
    fn cluster_offset(&self, cluster: u16) -> usize {
        self.data_start() + (cluster as usize - 2) * self.cluster_bytes()
    }
    /// Read a FAT12 entry for `cluster`.
    fn fat_entry(&self, disk: &[u8], cluster: u16) -> u16 {
        let idx = cluster as usize + (cluster as usize / 2); // *1.5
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
}

/// Read the file named `name83` (e.g. `b"MAIN    TS "`) into `out`, returning
/// the number of bytes read, or `None` if not found.
pub fn read_file(disk: &[u8], name83: &[u8; 11], out: &mut alloc::string::String) -> Option<usize> {
    let bpb = Bpb::parse(disk)?;

    // Scan the root directory for the 8.3 name.
    let root = bpb.root_start();
    let mut cluster = 0u16;
    let mut size = 0usize;
    let mut found = false;
    for i in 0..bpb.root_entries {
        let e = root + i * 32;
        if e + 32 > disk.len() {
            break;
        }
        let first = disk[e];
        if first == 0x00 {
            break; // no more entries
        }
        if first == 0xE5 {
            continue; // deleted
        }
        let attr = disk[e + 11];
        if attr & 0x0F == 0x0F || attr & 0x08 != 0 {
            continue; // LFN entry or volume label
        }
        if &disk[e..e + 11] == name83.as_slice() {
            cluster = rd_u16(disk, e + 26);
            size = u32::from_le_bytes([disk[e + 28], disk[e + 29], disk[e + 30], disk[e + 31]])
                as usize;
            found = true;
            break;
        }
    }
    if !found {
        return None;
    }

    out.clear();
    let mut remaining = size;
    let cbytes = bpb.cluster_bytes();
    let mut guard = 0;
    while remaining > 0 && cluster >= 2 && cluster < 0xFF0 {
        let off = bpb.cluster_offset(cluster);
        let take = remaining.min(cbytes);
        if off + take > disk.len() {
            break;
        }
        if let Ok(s) = core::str::from_utf8(&disk[off..off + take]) {
            out.push_str(s);
        } else {
            // Lossy: push valid ASCII bytes (TS source is ASCII).
            for &b in &disk[off..off + take] {
                out.push(b as char);
            }
        }
        remaining -= take;
        cluster = bpb.fat_entry(disk, cluster);
        guard += 1;
        if guard > 4096 {
            break; // corrupt chain safety net
        }
    }
    Some(size - remaining)
}
