//! Host tests for the portable USB core: descriptor layout, the SCSI bridge to
//! a real `Volume`, and the CDC ring. No C / hardware involved.

use mtsc_fs::{fat12, RamDisk, Volume, SECTOR};
use mtsc_usb::msc::Storage;
use mtsc_usb::{cdc::Console, desc::Descriptors, desc::CONFIG_TOTAL_LEN};

const BLOCKS: u16 = 128; // 64 KiB superfloppy

fn fresh_volume() -> Volume<RamDisk> {
    let mut img = vec![0u8; BLOCKS as usize * SECTOR];
    fat12::format(&mut img, BLOCKS);
    Volume::load(RamDisk::from_image(&img)).unwrap()
}

#[test]
fn device_descriptor_is_a_misc_iad_composite() {
    let d = Descriptors::new();
    let dev = d.device();
    assert_eq!(dev.len(), 18);
    assert_eq!(dev[0], 18, "bLength");
    assert_eq!(dev[1], 0x01, "DEVICE type");
    assert_eq!(dev[4], 0xEF, "Misc class (composite)");
    assert_eq!(dev[5], 0x02, "common subclass");
    assert_eq!(dev[6], 0x01, "IAD protocol");
}

#[test]
fn config_descriptor_is_self_consistent() {
    let d = Descriptors::new();
    let cfg = d.config();
    assert_eq!(cfg.len(), CONFIG_TOTAL_LEN);
    // wTotalLength field matches the actual byte count.
    let total = u16::from_le_bytes([cfg[2], cfg[3]]) as usize;
    assert_eq!(total, cfg.len());
    // Three interfaces: CDC comm + CDC data + MSC.
    assert_eq!(cfg[4], 3, "bNumInterfaces");
    // Walking the descriptor chain by bLength lands exactly on the end.
    let mut i = 0;
    let mut interfaces = 0;
    let mut endpoints = 0;
    while i < cfg.len() {
        let len = cfg[i] as usize;
        assert!(len >= 2 && i + len <= cfg.len(), "descriptor overruns config");
        match cfg[i + 1] {
            0x04 => interfaces += 1,
            0x05 => endpoints += 1,
            _ => {}
        }
        i += len;
    }
    assert_eq!(i, cfg.len(), "chain must end on the boundary");
    assert_eq!(interfaces, 3);
    assert_eq!(endpoints, 5, "1 notif + 2 CDC bulk + 2 MSC bulk");
}

#[test]
fn msc_capacity_matches_the_volume() {
    let vol = fresh_volume();
    assert_eq!(Storage::block_count(&vol), BLOCKS as u32);
    assert_eq!(vol.block_size(), 512);
    assert!(vol.ready(), "a formatted volume reports media ready");
}

#[test]
fn msc_write_then_read_round_trips_through_the_volume() {
    let mut vol = fresh_volume();
    // Write a partial chunk at a byte offset inside a data block (root dir area).
    let lba = 20;
    let payload = b"persist-me";
    let n = vol.write10(lba, 16, payload);
    assert_eq!(n, payload.len() as i32);
    assert!(vol.is_dirty(), "an MSC write marks the volume dirty");

    let mut got = [0u8; 10];
    let r = vol.read10(lba, 16, &mut got);
    assert_eq!(r, 10);
    assert_eq!(&got, payload);
}

#[test]
fn msc_read_past_the_end_zero_fills_and_never_errors() {
    let mut vol = fresh_volume();
    let mut buf = [0xAAu8; 64];
    let n = vol.read10(BLOCKS as u32 + 5, 0, &mut buf);
    assert_eq!(n, 64, "out-of-range read returns the length, zero-filled");
    assert!(buf.iter().all(|&b| b == 0));
}

#[test]
fn msc_write_chunk_is_clamped_to_the_block_boundary() {
    let mut vol = fresh_volume();
    // offset near the end of a block with a long buffer: only the remainder fits.
    let buf = [0x5Au8; 64];
    let n = vol.write10(10, (SECTOR - 16) as u32, &buf);
    assert_eq!(n, 16, "clamped to 512 - offset");
}

#[test]
fn msc_writes_persist_through_a_flush() {
    let mut vol = fresh_volume();
    vol.write10(30, 0, b"saved");
    vol.flush().unwrap();
    // Reload the backing device (simulating a power cycle) and read it back.
    let dev = vol.into_device();
    let mut reloaded = Volume::load(dev).unwrap();
    let mut got = [0u8; 5];
    reloaded.read10(30, 0, &mut got);
    assert_eq!(&got, b"saved");
}

#[test]
fn cdc_console_round_trips_both_directions() {
    let mut con = Console::new();
    // device -> host
    assert_eq!(con.write(b"hello\n"), 6);
    assert_eq!(con.tx_pending(), 6);
    let mut drained = Vec::new();
    while let Some(b) = con.pop_tx() {
        drained.push(b);
    }
    assert_eq!(&drained, b"hello\n");
    // host -> device
    for &b in b"42\n" {
        con.push_rx(b);
    }
    assert_eq!(con.rx_available(), 3);
    let mut out = [0u8; 8];
    let n = con.read(&mut out);
    assert_eq!(&out[..n], b"42\n");
}

#[test]
fn cdc_ring_drops_oldest_on_overflow_never_panics() {
    let mut con = Console::new();
    // Push well past capacity; must not panic and stays bounded.
    for i in 0..1000u32 {
        con.write(&[(i & 0xff) as u8]);
    }
    assert!(con.tx_pending() <= 256);
}
