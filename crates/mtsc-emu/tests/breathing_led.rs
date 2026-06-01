//! Emulator-first proof of the shared breathing-LED demo (change ts-breathing-led).
//!
//! Runs the ACTUAL generated `disk.img` for each board through the emulator and
//! asserts the on-board LED performs a SMOOTH, `delay()`-PACED fade up and down —
//! not the microsecond blur an unpaced loop produced. `LED` resolves to GP25 on
//! the Pico and PC13 = 45 on the Black Pill. Because the program paces with
//! `delay()`, the mock clock advances naturally and `delay_total_ms` records the
//! held time, which we assert against the number of brightness steps to prove the
//! breath is dwelled (visible), not raced.

use mtsc_emu::{run_volume, Board, EmuResult};
use mtsc_fs::{RamDisk, Volume};

const STEP: i32 = 512; // must match examples/main.ts
const MS: u64 = 8; // delay() per brightness step, must match examples/main.ts
const MAX: i32 = 65535;

fn load(rel: &str) -> Volume<RamDisk> {
    let path = format!("{}/../../{}", env!("CARGO_MANIFEST_DIR"), rel);
    let img = std::fs::read(&path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    Volume::load(RamDisk::from_image(&img)).expect("valid FAT12 image")
}

/// The brightness levels written to `led_pin`, consecutive duplicates collapsed.
fn led_levels(r: &EmuResult, led_pin: u16) -> Vec<i32> {
    let mut levels: Vec<i32> = Vec::new();
    for &(pin, duty) in &r.pwm_writes {
        if pin == led_pin {
            let d = duty as i32;
            if levels.last() != Some(&d) {
                levels.push(d);
            }
        }
    }
    levels
}

fn assert_breathes(board: Board, disk: &str, led_pin: u16) {
    let r = run_volume(&load(disk), board).expect("breathing MAIN.TS compiles + runs from volume");
    let levels = led_levels(&r, led_pin);
    let steps = levels.len() as u64;

    // 1. Full range: the fade reaches both near-dark and near-full brightness.
    let lo = *levels.iter().min().unwrap();
    let hi = *levels.iter().max().unwrap();
    assert!(lo <= STEP, "{board:?}: breath bottoms out near 0 (min={lo})");
    assert!(hi >= MAX - STEP, "{board:?}: breath peaks near full (max={hi})");

    // 2. Smooth ramp: no jump between consecutive levels exceeds one STEP. A blink
    //    (0<->max) would show a 65535 jump; a real fade never does.
    let biggest_jump = levels.windows(2).map(|w| (w[1] - w[0]).abs()).max().unwrap();
    assert!(biggest_jump <= STEP, "{board:?}: gradual fade, no jump > STEP (got {biggest_jump})");

    // 3. Fine gradation: many distinct brightness levels (a real fade, not on/off).
    let distinct = {
        let mut v = levels.clone();
        v.sort_unstable();
        v.dedup();
        v.len()
    };
    assert!(distinct >= 60, "{board:?}: many brightness levels (got {distinct})");

    // 4. Paced by delay(): each brightness step is HELD for `MS` ms, so the LED
    //    dwells (visible) instead of racing. Total delayed time ≈ steps * MS.
    assert!(
        r.delay_total_ms >= steps.saturating_sub(1) * MS,
        "{board:?}: each step is delay()-held (delay_total_ms={}, steps={steps})",
        r.delay_total_ms
    );
}

#[test]
fn pico_breathes_smoothly_and_paced() {
    assert_breathes(Board::Pico, "ports/raspberrypi/boards/pico/disk.img", 25);
}

#[test]
fn blackpill_breathes_smoothly_and_paced() {
    assert_breathes(Board::BlackPill, "ports/stm32/boards/blackpill/disk.img", 45);
}
