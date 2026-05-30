//! GPIO for any STM32F411 pin, addressed by the encoded number `port*16 + pin`
//! (PA0=0…PA15=15, PB0=16…, PC0=32…, PC13=45, …, PH0=112). The HAL passes that
//! single number; here we split it back into port + bit and drive the GPIO
//! registers directly, so any pin works at a runtime-chosen number (the typed
//! `stm32f4xx-hal` pins can't be selected by a runtime value).
//!
//! Mode: 0 = input, 1 = output, 2 = input with pull-up.
//!
//! We use raw volatile register access at the documented base addresses
//! (RM0383) rather than the PAC types, because the PAC exposes each GPIO port as
//! a *distinct* zero-sized type and we need to pick one by number.

use core::ptr::{read_volatile, write_volatile};

// GPIO port base addresses (RM0383 §2.3 memory map). Each port is 0x400 apart.
const GPIO_BASE: u32 = 0x4002_0000;
const GPIO_STRIDE: u32 = 0x0400;
// Register offsets within a port.
const MODER: u32 = 0x00;
const PUPDR: u32 = 0x0C;
const IDR: u32 = 0x10;
const BSRR: u32 = 0x18;
// RCC AHB1ENR enables the GPIO port clocks (bit 0 = GPIOA … bit 7 = GPIOH).
const RCC_AHB1ENR: u32 = 0x4002_3800 + 0x30;

const NUM_PORTS: u8 = 8; // A..H

/// Split an encoded pin into `(port_index 0..7, bit 0..15)`, or `None` if out of
/// range for the F411 (ports A–H, pins 0–15).
fn split(encoded: u8) -> Option<(u8, u8)> {
    let port = encoded >> 4;
    let bit = encoded & 0x0F;
    if port < NUM_PORTS {
        Some((port, bit))
    } else {
        None
    }
}

fn port_base(port: u8) -> u32 {
    GPIO_BASE + GPIO_STRIDE * port as u32
}

/// Ensure a port's clock is enabled in RCC (idempotent).
fn enable_port_clock(port: u8) {
    // SAFETY: read-modify-write of RCC.AHB1ENR; single-threaded firmware.
    unsafe {
        let p = RCC_AHB1ENR as *mut u32;
        let v = read_volatile(p);
        write_volatile(p, v | (1u32 << port));
    }
}

/// Configure a pin's direction and pulls.
pub fn set_mode(encoded: u8, mode: u8) {
    let Some((port, bit)) = split(encoded) else { return };
    enable_port_clock(port);
    let base = port_base(port);
    // SAFETY: we touch only this port's MODER/PUPDR for one 2-bit field.
    unsafe {
        // MODER: 00 input, 01 output (general-purpose).
        let moder = (base + MODER) as *mut u32;
        let shift = (bit as u32) * 2;
        let mut m = read_volatile(moder) & !(0b11 << shift);
        if mode == 1 {
            m |= 0b01 << shift; // output
        }
        write_volatile(moder, m);

        // PUPDR: 00 none, 01 pull-up. Mode 2 = input with pull-up.
        let pupdr = (base + PUPDR) as *mut u32;
        let mut p = read_volatile(pupdr) & !(0b11 << shift);
        if mode == 2 {
            p |= 0b01 << shift;
        }
        write_volatile(pupdr, p);
    }
}

/// Set an output pin high (true) or low (false) atomically via BSRR.
pub fn write(encoded: u8, level: bool) {
    let Some((port, bit)) = split(encoded) else { return };
    let base = port_base(port);
    // BSRR low half sets, high half resets — one atomic write, no RMW.
    let val = if level { 1u32 << bit } else { 1u32 << (bit + 16) };
    // SAFETY: single atomic write to this port's BSRR.
    unsafe { write_volatile((base + BSRR) as *mut u32, val) }
}

/// Put a pin into analog mode (MODER = 11) for ADC use.
pub fn set_analog(encoded: u8) {
    let Some((port, bit)) = split(encoded) else { return };
    enable_port_clock(port);
    let base = port_base(port);
    // SAFETY: set this pin's 2-bit MODER field to analog.
    unsafe {
        let moder = (base + MODER) as *mut u32;
        let shift = (bit as u32) * 2;
        write_volatile(moder, read_volatile(moder) | (0b11 << shift));
    }
}

/// Read a pin's input level (true = high).
pub fn read(encoded: u8) -> bool {
    let Some((port, bit)) = split(encoded) else { return false };
    let base = port_base(port);
    // SAFETY: read-only access to this port's IDR.
    unsafe { (read_volatile((base + IDR) as *const u32) >> bit) & 1 != 0 }
}
