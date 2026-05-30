//! ADC1 reads by channel and the internal temperature sensor, via registers
//! (RM0383 §11). We use raw register access (single conversion, software start)
//! so a channel can be picked from a runtime pin number, mirroring `gpio.rs`.
//!
//! Channel mapping (STM32F411 ADC1):
//!   PA0..PA7 → IN0..IN7, PB0/PB1 → IN8/IN9, PC0..PC5 → IN10..IN15,
//!   internal temperature → IN18.

use core::ptr::{read_volatile, write_volatile};

const ADC1_BASE: u32 = 0x4001_2000;
const ADC_CCR: u32 = 0x4001_2300 + 0x04; // common control register
const RCC_APB2ENR: u32 = 0x4002_3800 + 0x44;

const SR: u32 = 0x00;
const CR2: u32 = 0x08;
const SMPR1: u32 = 0x0C; // channels 10..18
const SMPR2: u32 = 0x10; // channels 0..9
const SQR1: u32 = 0x2C;
const SQR3: u32 = 0x34;
const DR: u32 = 0x4C;

const TEMP_CHANNEL: u8 = 18;

fn r(off: u32) -> *mut u32 {
    (ADC1_BASE + off) as *mut u32
}

/// Enable the ADC1 clock and the converter once (idempotent).
fn enable() {
    // SAFETY: set the ADC1 clock bit and ADON; single-threaded firmware.
    unsafe {
        let apb2 = RCC_APB2ENR as *mut u32;
        write_volatile(apb2, read_volatile(apb2) | (1 << 8)); // ADC1EN
                                                              // ADCPRE = /4 (PCLK2 96 MHz → 24 MHz, ≤ 36 MHz limit).
        let ccr = ADC_CCR as *mut u32;
        let v = read_volatile(ccr) & !(0b11 << 16);
        write_volatile(ccr, v | (0b01 << 16));
        // ADON: power up the converter.
        write_volatile(r(CR2), read_volatile(r(CR2)) | 1);
    }
}

/// Map an encoded pin (`port*16 + pin`) to its ADC1 channel, if any.
fn pin_to_channel(encoded: u8) -> Option<u8> {
    let port = encoded >> 4;
    let pin = encoded & 0x0F;
    match (port, pin) {
        (0, 0..=7) => Some(pin),      // PA0..PA7 → IN0..IN7
        (1, 0) => Some(8),            // PB0 → IN8
        (1, 1) => Some(9),            // PB1 → IN9
        (2, 0..=5) => Some(10 + pin), // PC0..PC5 → IN10..IN15
        _ => None,
    }
}

/// Set a long sample time (480 cycles, code 0b111) for one channel.
fn set_sample_time(ch: u8) {
    // SAFETY: write the 3-bit sample-time field for one channel.
    unsafe {
        if ch <= 9 {
            let sh = (ch as u32) * 3;
            let p = r(SMPR2);
            write_volatile(p, (read_volatile(p) & !(0b111 << sh)) | (0b111 << sh));
        } else {
            let sh = (ch as u32 - 10) * 3;
            let p = r(SMPR1);
            write_volatile(p, (read_volatile(p) & !(0b111 << sh)) | (0b111 << sh));
        }
    }
}

/// One-shot conversion of an ADC channel, 12-bit (0–4095).
fn read_channel(ch: u8) -> u16 {
    enable();
    set_sample_time(ch);
    // SAFETY: program a single regular conversion and read the result.
    unsafe {
        write_volatile(r(SQR1), 0); // L = 0 → one conversion
        write_volatile(r(SQR3), ch as u32 & 0x1F); // SQ1 = channel
                                                   // SWSTART (bit 30) begins a regular conversion.
        write_volatile(r(CR2), read_volatile(r(CR2)) | (1 << 30));
        // Wait for EOC (SR bit 1).
        while read_volatile(r(SR)) & (1 << 1) == 0 {}
        (read_volatile(r(DR)) & 0xFFFF) as u16
    }
}

/// Read an analog input pin. Returns 0 for non-analog pins.
pub fn analog_read(encoded: u8) -> u16 {
    match pin_to_channel(encoded) {
        Some(ch) => {
            crate::gpio::set_analog(encoded);
            read_channel(ch)
        }
        None => 0,
    }
}

/// Read the internal temperature sensor and convert to Celsius (datasheet:
/// V25 ≈ 0.76 V, Avg_Slope ≈ 2.5 mV/°C).
pub fn read_temperature_c() -> f64 {
    enable();
    // SAFETY: enable the temperature sensor / Vrefint channel (CCR TSVREFE, b23).
    unsafe {
        let ccr = ADC_CCR as *mut u32;
        write_volatile(ccr, read_volatile(ccr) | (1 << 23));
    }
    let raw = read_channel(TEMP_CHANNEL) as f64;
    let v = raw * 3.3 / 4096.0;
    (v - 0.76) / 0.0025 + 25.0
}
