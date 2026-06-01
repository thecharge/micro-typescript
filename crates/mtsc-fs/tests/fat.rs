//! Storage-stack tests: FAT12 read/write, multi-cluster files, rewrite/free,
//! and the persistence round-trip through a `Volume` over a `BlockDevice`.

use mtsc_fs::{fat12, RamDisk, Volume};

/// "MAIN.TS" -> b"MAIN    TS " (8.3, space-padded, no dot).
fn name83(s: &str) -> [u8; 11] {
    let (stem, ext) = s.split_once('.').unwrap_or((s, ""));
    let mut n = [b' '; 11];
    for (i, b) in stem.bytes().take(8).enumerate() {
        n[i] = b.to_ascii_uppercase();
    }
    for (i, b) in ext.bytes().take(3).enumerate() {
        n[8 + i] = b.to_ascii_uppercase();
    }
    n
}

fn read(img: &[u8], name: &str) -> Option<String> {
    let mut out = String::new();
    fat12::read_file(img, &name83(name), &mut out).map(|_| out)
}

#[test]
fn format_write_read_roundtrip() {
    let mut img = vec![0u8; 64 * 512];
    fat12::format(&mut img, 64);
    assert!(fat12::Bpb::parse(&img).is_some(), "format produced a valid FAT12");

    fat12::write_file(&mut img, &name83("MAIN.TS"), b"let x = 1;").unwrap();
    assert_eq!(read(&img, "MAIN.TS").as_deref(), Some("let x = 1;"));
    assert!(read(&img, "NOPE.TS").is_none());
}

#[test]
fn multi_cluster_file() {
    let mut img = vec![0u8; 128 * 512];
    fat12::format(&mut img, 128);
    let data = vec![b'x'; 1500]; // 3 × 512-byte clusters
    fat12::write_file(&mut img, &name83("BIG.TS"), &data).unwrap();
    let got = read(&img, "BIG.TS").unwrap();
    assert_eq!(got.len(), 1500);
    assert!(got.bytes().all(|b| b == b'x'));
}

#[test]
fn rewrite_shrinks_and_frees_clusters() {
    let mut img = vec![0u8; 64 * 512];
    fat12::format(&mut img, 64);
    // Two files, then rewrite the first smaller — its freed cluster must be
    // reusable, and both files must still read back correctly.
    fat12::write_file(&mut img, &name83("MAIN.TS"), &vec![b'a'; 1000]).unwrap(); // 2 clusters
    fat12::write_file(&mut img, &name83("PWMLED.TS"), b"export class C {}").unwrap();
    fat12::write_file(&mut img, &name83("MAIN.TS"), b"tiny").unwrap(); // shrink to 1 cluster

    assert_eq!(read(&img, "MAIN.TS").as_deref(), Some("tiny"));
    assert_eq!(read(&img, "PWMLED.TS").as_deref(), Some("export class C {}"));
}

#[test]
fn out_of_space_is_an_error_not_a_panic() {
    let mut img = vec![0u8; 16 * 512]; // tiny disk, few data clusters
    fat12::format(&mut img, 16);
    let huge = vec![b'z'; 64 * 1024]; // far more than fits
    assert_eq!(
        fat12::write_file(&mut img, &name83("BIG.TS"), &huge),
        Err(mtsc_fs::FsError::NoSpace)
    );
}

#[test]
fn persistence_roundtrip_through_volume() {
    // Build a fresh disk, wrap it in a Volume over a RamDisk, edit a file,
    // flush, then simulate a power cycle by reloading a Volume from the *device*
    // — the edit must still be there.
    let mut img = vec![0u8; 64 * 512];
    fat12::format(&mut img, 64);

    let mut vol = Volume::load(RamDisk::from_image(&img)).unwrap();
    assert!(vol.is_valid());
    vol.write_file(&name83("MAIN.TS"), b"rate = 50;").unwrap();
    assert!(vol.is_dirty());
    vol.flush().unwrap();
    assert!(!vol.is_dirty(), "flush clears the dirty flag");

    // Power cycle: take the backing device and reload from it.
    let dev = vol.into_device();
    let reloaded = Volume::load(dev).unwrap();
    let mut out = String::new();
    reloaded.read_file(&name83("MAIN.TS"), &mut out).unwrap();
    assert_eq!(out, "rate = 50;", "edit survived the power cycle");
}

#[test]
fn sector_writes_mark_dirty_and_flush_persists() {
    // The MSC path writes raw sectors; those must mark the volume dirty and
    // persist on flush (this is what a host OS does when it writes the FAT/dir).
    let mut img = vec![0u8; 64 * 512];
    fat12::format(&mut img, 64);
    fat12::write_file(&mut img, &name83("MAIN.TS"), b"old").unwrap();

    let mut vol = Volume::load(RamDisk::from_image(&img)).unwrap();
    // Emulate the host rewriting the data cluster (sector 4 = cluster 2).
    let mut sector = [0u8; 512];
    sector[..3].copy_from_slice(b"new");
    vol.write_sector(4, &sector).unwrap();
    assert!(vol.is_dirty());
    vol.flush().unwrap();

    let dev = vol.into_device();
    let reloaded = Volume::load(dev).unwrap();
    let mut out = String::new();
    reloaded.read_file(&name83("MAIN.TS"), &mut out).unwrap();
    assert!(out.starts_with("new"), "raw sector write persisted, got {out:?}");
}
