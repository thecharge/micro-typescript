//! End-to-end test of the persistent storage stack + on-chip compile + VM:
//! write `MAIN.TS` to a `Volume`, run it, edit + persist, reload the volume from
//! its device (a simulated power cycle), and confirm the edit both persisted and
//! takes effect when re-run. This exercises mtsc-fs + mtsc-resident + mtsc-core
//! through the emulator's `run_volume`, the same path the firmware uses.

use mtsc_emu::{run_volume, Board};
use mtsc_fs::{fat12, RamDisk, Volume};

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

fn fresh_volume() -> Volume<RamDisk> {
    let mut img = vec![0u8; 64 * 512];
    fat12::format(&mut img, 64);
    Volume::load(RamDisk::from_image(&img)).unwrap()
}

#[test]
fn edit_persist_reload_rerun_roundtrip() {
    let mut vol = fresh_volume();

    // Initial program.
    vol.write_file(&name83("MAIN.TS"), b"console.log(1 + 2); return 0;").unwrap();
    vol.flush().unwrap();
    let r = run_volume(&vol, Board::BlackPill).unwrap();
    assert_eq!(r.console, vec!["3".to_string()], "initial program runs from the volume");

    // Edit + persist.
    vol.write_file(&name83("MAIN.TS"), b"console.log(40 + 2); return 0;").unwrap();
    vol.flush().unwrap();

    // Power cycle: reload a fresh volume from the backing device.
    let reloaded = Volume::load(vol.into_device()).unwrap();
    let r2 = run_volume(&reloaded, Board::BlackPill).unwrap();
    assert_eq!(r2.console, vec!["42".to_string()], "edit persisted AND took effect after reload");
}

#[test]
fn imports_resolve_from_the_same_volume() {
    // A class in PWMLED.TS imported by MAIN.TS, both stored on the volume.
    let mut vol = fresh_volume();
    vol.write_file(
        &name83("PWMLED.TS"),
        b"export class PwmLed { constructor(p) { this.p = p; } get() { return this.p; } }",
    )
    .unwrap();
    vol.write_file(
        &name83("MAIN.TS"),
        b"import { PwmLed } from \"./pwmled\"; let l = new PwmLed(7); return l.get();",
    )
    .unwrap();
    vol.flush().unwrap();

    let r = run_volume(&vol, Board::BlackPill).unwrap();
    assert_eq!(r.result, Some(7.0), "import resolved from the volume and the class ran");
}

#[test]
fn board_pins_resolve_through_the_volume_path() {
    // A Black-Pill program using the LED pin name compiles + runs via the volume.
    let mut vol = fresh_volume();
    vol.write_file(&name83("MAIN.TS"), b"pinMode(LED, 1); digitalWrite(LED, 0); return 0;")
        .unwrap();
    vol.flush().unwrap();
    let r = run_volume(&vol, Board::BlackPill).unwrap();
    // LED = PC13 = encoded 45 on the Black Pill.
    assert_eq!(r.gpio_writes, vec![(45, false)]);
}
