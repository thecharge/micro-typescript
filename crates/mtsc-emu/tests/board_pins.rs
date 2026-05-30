//! Per-board pin-name constants (change `stm32-blackpill-port`, capability
//! `board-pin-bindings`). Names like `LED`/`PC13` resolve from a *per-board*
//! map, not a hard-coded set; an unknown name without a board is a named error.

use mtsc_emu::{run_source, run_source_both_for, run_source_for, Board};
use mtsc_hal::MockHal;

#[test]
fn pico_led_is_25_unchanged() {
    // The Pico keeps LED=25 (regression: previously hard-coded).
    let r = run_source_for(
        "pinMode(LED, 1); digitalWrite(LED, 0); return 0;",
        Board::Pico,
        MockHal::new(),
    )
    .unwrap();
    assert_eq!(r.gpio_writes, vec![(25, false)]);
    assert_eq!(r.pin_modes, vec![(25, 1)]);
}

#[test]
fn blackpill_led_and_pc13_are_45() {
    // LED aliases PC13; PC13 = port C (2) * 16 + 13 = 45.
    let led = run_source_for("digitalWrite(LED, 0); return 0;", Board::BlackPill, MockHal::new())
        .unwrap();
    assert_eq!(led.gpio_writes, vec![(45, false)]);
    let pc13 = run_source_for("digitalWrite(PC13, 1); return 0;", Board::BlackPill, MockHal::new())
        .unwrap();
    assert_eq!(pc13.gpio_writes, vec![(45, true)]);
}

#[test]
fn blackpill_pa0_is_zero() {
    let r = run_source_for("digitalWrite(PA0, 1); return 0;", Board::BlackPill, MockHal::new())
        .unwrap();
    assert_eq!(r.gpio_writes, vec![(0, true)]);
}

#[test]
fn unknown_name_without_board_is_undefined_variable() {
    // No board map: a bare `LED` must error, never silently default.
    let err = run_source("digitalWrite(LED, 0); return 0;").unwrap_err();
    assert!(err.contains("undefined variable 'LED'"), "got: {err}");
}

#[test]
fn pico_name_unknown_on_blackpill_set_still_errors() {
    // A name in neither map is still a clean error.
    let err = run_source_for("return NOPE;", Board::BlackPill, MockHal::new()).unwrap_err();
    assert!(err.contains("undefined variable 'NOPE'"), "got: {err}");
}

#[test]
fn shipped_blackpill_examples_compile() {
    // The examples we ship on the drive must compile for the Black Pill board
    // (they use LED/PA0/PC13 pin names that only resolve with the board map).
    let blink = include_str!("../../../examples/board/blackpill-blink.ts");
    let board = mtsc_resident::pins::blackpill();
    mtsc_resident::compile_with_board(blink, &mut |_| None, &board)
        .expect("blackpill-blink.ts should compile for the Black Pill");

    // blackpill-main.ts imports ./pwmled — resolve it like the firmware does.
    let main = include_str!("../../../examples/board/blackpill-main.ts");
    let pwmled = include_str!("../../../examples/pwmled.ts").to_string();
    let mut resolver = |p: &str| if p == "./pwmled" { Some(pwmled.clone()) } else { None };
    mtsc_resident::compile_with_board(main, &mut resolver, &board)
        .expect("blackpill-main.ts should compile for the Black Pill");
}

#[test]
fn blackpill_program_cross_rep_identical() {
    // NaN-box and tagged must agree for a Black-Pill program (VM-SPEC §6.4).
    let src = "let x = 0.1 + 0.2; digitalWrite(LED, 1); console.log(x); return x;";
    let (_, _, same) = run_source_both_for(src, Board::BlackPill).unwrap();
    assert!(same, "cross-representation mismatch for Black-Pill program");
}
