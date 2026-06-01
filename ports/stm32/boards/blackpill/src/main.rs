//! STM32F411 "Black Pill" firmware — Class-B silicon (Cortex-M4F, has FPU).
//!
//! USB OTG-FS composite: a Mass-Storage drive (MTSC-1) + CDC serial, driven by
//! the **TinyUSB** device stack via the board-agnostic `mtsc-usb` core (the
//! pure-Rust synopsys driver was unreliable for MSC on this host). Edit
//! `MAIN.TS` on the drive; the board compiles the TypeScript on-chip (using the
//! Black-Pill pin map, so `LED`/`PC13`/`PA0` resolve) and runs it on the VM with
//! the **NaN-box** value representation, with a real HAL: GPIO (any pin by
//! port+pin), PWM on a timer pin (PA0/TIM2_CH1), the on-board LED (PC13,
//! active-low), ADC + internal temperature sensor, delay/now, and
//! `serialReadByte` for host→board commands. `console.log` → serial.
//!
//! USB topology: TinyUSB owns enumeration + the BOT/ACM state machines (dwc2
//! DCD); MSC SCSI reads/writes land in a `mtsc_fs::Volume` (the same image the
//! on-chip compiler reads), and CDC bytes flow through a `mtsc_usb::Console`.

#![no_std]
#![no_main]
// Register code writes `BASE + 0x00` to name the offset of a field at offset 0.
#![allow(clippy::identity_op)]

extern crate alloc;

use panic_halt as _;

use core::fmt::Write as _;
use core::ptr::{addr_of_mut, read_volatile, write_volatile};
use core::sync::atomic::{AtomicBool, AtomicU16, Ordering};

use alloc::string::String;
use alloc::vec::Vec;

use cortex_m_rt::entry;
use stm32f4xx_hal::pac::{self, interrupt, Interrupt};
use stm32f4xx_hal::prelude::*;

use embedded_alloc::LlffHeap as Heap;

use mtsc_usb::{tusb::TinyUsb, Console, Storage, UsbStack};

use mtsc_core::halop;
use mtsc_core::vm::{Config, Host, Slice};
use mtsc_core::{Module, Vm};
use mtsc_value::{NanBox, Tag, ValueRepr};

mod adc;
mod bus;
mod fat12;
mod gpio;

#[global_allocator]
static HEAP: Heap = Heap::empty();

/// The built-in app drive image (FAT12 superfloppy), baked into flash.
static DISK_IMG: &[u8] = include_bytes!("../disk.img");
const DISK_BYTES: usize = 32768;
const SECTOR: usize = 512;

/// The app drive lives in a fixed static buffer (no heap), so the full 64 KiB
/// heap is available to the on-chip compiler. MSC traffic and the compiler both
/// use this single image.
static mut DISK: [u8; DISK_BYTES] = [0u8; DISK_BYTES];

#[inline]
fn disk() -> &'static mut [u8] {
    // SAFETY: single-threaded; no overlapping &mut held across USB polls.
    unsafe { &mut *addr_of_mut!(DISK) }
}

// --- Internal-flash persistence -----------------------------------------------
// The drive image is persisted in flash sector 5 (0x0802_0000, 128 KiB), well
// above the ~126 KiB firmware (sectors 0–4), so a bad disk write can never
// corrupt the firmware and the board is always DFU-recoverable. Erase/program
// run with interrupts masked; the F4 flash controller stalls the bus (not a
// hang) during the op, so no RAM-resident routine is needed.

const FLASH_BASE: u32 = 0x4002_3C00;
const FLASH_SR: u32 = FLASH_BASE + 0x0C;
const FLASH_CR: u32 = FLASH_BASE + 0x10;
const FLASH_KEYR: u32 = FLASH_BASE + 0x04;
const FLASH_DISK_ADDR: u32 = 0x0802_0000; // sector 5 start
const FLASH_DISK_SECTOR: u32 = 5;

#[inline]
fn flash_busy() -> bool {
    // SAFETY: read FLASH_SR.BSY (bit 16).
    unsafe { read_volatile(FLASH_SR as *const u32) & (1 << 16) != 0 }
}

/// Persist the in-RAM disk to flash. Blocks (~1 s sector erase) with IRQs
/// masked; only called on a debounced save, so the USB stall is brief and rare.
fn flash_save_disk() {
    cortex_m::interrupt::free(|_| {
        // SAFETY: documented FLASH unlock/erase/program sequence (RM0383 §3.6),
        // PSIZE x32 (Vdd = 3.3 V); the disk sector never overlaps the firmware.
        unsafe {
            while flash_busy() {}
            // Unlock.
            if read_volatile(FLASH_CR as *const u32) & (1 << 31) != 0 {
                write_volatile(FLASH_KEYR as *mut u32, 0x4567_0123);
                write_volatile(FLASH_KEYR as *mut u32, 0xCDEF_89AB);
            }
            // Clear any pending error/EOP flags.
            write_volatile(FLASH_SR as *mut u32, (1 << 0) | (0xF << 4));
            // Erase sector 5 (PSIZE=x32, SER, SNB=5, STRT).
            write_volatile(FLASH_CR as *mut u32, (0b10 << 8) | (1 << 1) | (FLASH_DISK_SECTOR << 3));
            write_volatile(FLASH_CR as *mut u32, read_volatile(FLASH_CR as *const u32) | (1 << 16));
            while flash_busy() {}
            write_volatile(FLASH_CR as *mut u32, read_volatile(FLASH_CR as *const u32) & !(1 << 1));
            // Program word-by-word (PSIZE=x32, PG).
            write_volatile(FLASH_CR as *mut u32, (0b10 << 8) | (1 << 0));
            let src = disk();
            let dst = FLASH_DISK_ADDR as *mut u32;
            let mut i = 0;
            while i < DISK_BYTES {
                let w = u32::from_le_bytes([src[i], src[i + 1], src[i + 2], src[i + 3]]);
                write_volatile(dst.add(i / 4), w);
                while flash_busy() {}
                i += 4;
            }
            write_volatile(FLASH_CR as *mut u32, read_volatile(FLASH_CR as *const u32) & !(1 << 0));
            // Re-lock.
            write_volatile(FLASH_CR as *mut u32, read_volatile(FLASH_CR as *const u32) | (1 << 31));
        }
    });
}

/// Load the persisted disk image from flash into RAM. Returns `true` if a valid
/// FAT image (boot-sector signature 0x55AA) was found; `false` if flash is blank.
fn flash_load_disk() -> bool {
    let d = disk();
    // SAFETY: memory-mapped read of the persisted sector.
    unsafe { core::ptr::copy_nonoverlapping(FLASH_DISK_ADDR as *const u8, d.as_mut_ptr(), DISK_BYTES) }
    d[510] == 0x55 && d[511] == 0xAA
}

const LED_ENCODED: u8 = 45; // PC13 (on-board LED, active-low)
const PWM_PIN_ENCODED: u8 = 0; // PA0 = TIM2_CH1

/// External crystal (HSE) frequency, in MHz. The WeAct Black Pill uses a
/// **25 MHz** HSE. USB needs an *exact* 48 MHz clock derived from this, so it
/// MUST match the board; a mismatch shows up as `device descriptor read/64,
/// error -110` on the host.
const HSE_MHZ: u32 = 25;

// --- Shared USB state (single-core; touched only from the cooperative loop) ---

/// MSC storage over the static `DISK` buffer. Records the time of the last
/// write so the run loop can debounce "host finished saving" and recompile once
/// writes settle. Reads zero-pad past the medium end so a host read-ahead can't
/// stall the bulk transfer.
struct DiskStore {
    last_write_us: u32,
    wrote: bool,
}

impl Storage for DiskStore {
    fn block_count(&self) -> u32 {
        (DISK_BYTES / SECTOR) as u32
    }
    fn read10(&mut self, lba: u32, offset: u32, buf: &mut [u8]) -> i32 {
        let start = lba as usize * SECTOR + offset as usize;
        let n = buf.len().min(DISK_BYTES.saturating_sub(start));
        buf[..n].copy_from_slice(&disk()[start..start + n]);
        for b in buf[n..].iter_mut() {
            *b = 0;
        }
        buf.len() as i32
    }
    fn write10(&mut self, lba: u32, offset: u32, buf: &[u8]) -> i32 {
        self.last_write_us = now_us();
        self.wrote = true;
        let start = lba as usize * SECTOR + offset as usize;
        let n = buf.len().min(DISK_BYTES.saturating_sub(start));
        disk()[start..start + n].copy_from_slice(&buf[..n]);
        buf.len() as i32
    }
}

static mut STORE: DiskStore = DiskStore { last_write_us: 0, wrote: false };
static mut CONSOLE: Console = Console::new();

fn store() -> &'static mut DiskStore {
    // SAFETY: a plain static touched only from the cooperative loop / the USB
    // callbacks (same core); the &mut is formed through a raw pointer.
    unsafe { &mut *addr_of_mut!(STORE) }
}
fn console() -> &'static mut Console {
    // SAFETY: a plain static touched only from the cooperative loop; the &mut is
    // formed through a raw pointer (no reference to the named static).
    unsafe { &mut *addr_of_mut!(CONSOLE) }
}

// TinyUSB's device-controller IRQ entry (the `tud_int_handler` macro aliases
// this); queues USB events for `tud_task` to process in the main loop.
extern "C" {
    fn dcd_int_handler(rhport: u8);
}

#[interrupt]
fn OTG_FS() {
    // SAFETY: TinyUSB ISR entry; rhport 0 is the only device controller.
    unsafe { dcd_int_handler(0) }
}

/// CMSIS core-clock global. TinyUSB's dwc2 PHY init reads it to compute the USB
/// turnaround time; our HCLK/sysclk is 96 MHz (we never call
/// `SystemCoreClockUpdate`, so a constant is correct).
#[no_mangle]
pub static SystemCoreClock: u32 = 96_000_000;

// --- TIM5: free-running 1 MHz microsecond counter -----------------------------

const TIM5_BASE: u32 = 0x4000_0C00;
const RCC_APB1ENR: u32 = 0x4002_3800 + 0x40;

/// Configure TIM5 as a 32-bit free-running up-counter at 1 MHz. The APB1 timer
/// clock is 96 MHz (sysclk 96, PCLK1 48 with the ×2 timer multiplier), so a
/// prescaler of 95 yields 1 µs ticks.
fn timer_init() {
    // SAFETY: one-time configuration of TIM5 and its clock enable.
    unsafe {
        let apb1 = RCC_APB1ENR as *mut u32;
        write_volatile(apb1, read_volatile(apb1) | (1 << 3)); // TIM5EN
        write_volatile((TIM5_BASE + 0x28) as *mut u32, 95); // PSC → 1 MHz
        write_volatile((TIM5_BASE + 0x2C) as *mut u32, 0xFFFF_FFFF); // ARR
        write_volatile((TIM5_BASE + 0x14) as *mut u32, 1); // EGR.UG: latch PSC
        write_volatile(TIM5_BASE as *mut u32, 1); // CR1.CEN
    }
}

/// Microseconds since boot (32-bit, wraps ~71 min).
#[inline]
fn now_us() -> u32 {
    // SAFETY: read-only access to TIM5 CNT.
    unsafe { read_volatile((TIM5_BASE + 0x24) as *const u32) }
}

// --- TIM2_CH1 PWM on PA0 ------------------------------------------------------

const TIM2_BASE: u32 = 0x4000_0000;
const GPIOA_BASE: u32 = 0x4002_0000;
const RCC_AHB1ENR: u32 = 0x4002_3800 + 0x30;
const RCC_AHB2ENR: u32 = 0x4002_3800 + 0x34;

/// Configure PA0 as TIM2_CH1 PWM output (~1.4 kHz, 16-bit duty).
fn pwm_init() {
    // SAFETY: one-time setup of PA0 alternate function and TIM2 channel 1.
    unsafe {
        // GPIOA clock + PA0 to AF1 (TIM2_CH1).
        let ahb1 = RCC_AHB1ENR as *mut u32;
        write_volatile(ahb1, read_volatile(ahb1) | 1); // GPIOAEN
        let moder = GPIOA_BASE as *mut u32;
        write_volatile(moder, (read_volatile(moder) & !0b11) | 0b10); // PA0 alternate
        let afrl = (GPIOA_BASE + 0x20) as *mut u32;
        write_volatile(afrl, (read_volatile(afrl) & !0xF) | 0x1); // AF1

        let apb1 = RCC_APB1ENR as *mut u32;
        write_volatile(apb1, read_volatile(apb1) | 1); // TIM2EN
        write_volatile((TIM2_BASE + 0x28) as *mut u32, 0); // PSC
        write_volatile((TIM2_BASE + 0x2C) as *mut u32, 0xFFFF); // ARR (16-bit)
                                                                // CCMR1: OC1M = 110 (PWM mode 1), OC1PE preload enable.
        write_volatile((TIM2_BASE + 0x18) as *mut u32, (0b110 << 4) | (1 << 3));
        write_volatile((TIM2_BASE + 0x20) as *mut u32, 1); // CCER: CC1E
        write_volatile((TIM2_BASE + 0x34) as *mut u32, 0); // CCR1 = 0
        write_volatile((TIM2_BASE + 0x14) as *mut u32, 1); // EGR.UG
        write_volatile(TIM2_BASE as *mut u32, 1 | (1 << 7)); // CR1: CEN + ARPE
    }
}

fn pwm_set_ch1(duty: u16) {
    // SAFETY: write the TIM2 channel-1 compare register.
    unsafe { write_volatile((TIM2_BASE + 0x34) as *mut u32, duty as u32) }
}

/// Route PA11 (DM) / PA12 (DP) to AF10 (OTG-FS) and enable the OTG-FS clock.
/// The 48 MHz USB clock comes from `require_pll48clk()`; TinyUSB's dwc2 DCD then
/// powers the embedded PHY. (The HAL's `USB::new` used to do this; we do it
/// directly since the transport is now TinyUSB.)
fn otg_pins_init() {
    // SAFETY: one-time GPIO alternate-function + RCC clock-enable writes.
    unsafe {
        let moder = GPIOA_BASE as *mut u32;
        let mut m = read_volatile(moder);
        m &= !((0b11 << 22) | (0b11 << 24)); // clear PA11, PA12
        m |= (0b10 << 22) | (0b10 << 24); // both to alternate-function
        write_volatile(moder, m);

        let ospeedr = (GPIOA_BASE + 0x08) as *mut u32;
        write_volatile(ospeedr, read_volatile(ospeedr) | (0b11 << 22) | (0b11 << 24)); // high speed

        let afrh = (GPIOA_BASE + 0x24) as *mut u32;
        let mut a = read_volatile(afrh);
        a &= !((0xF << 12) | (0xF << 16)); // clear PA11 (nibble 3), PA12 (nibble 4)
        a |= (0xA << 12) | (0xA << 16); // AF10 (OTG_FS)
        write_volatile(afrh, a);

        // PA9 = VBUS sense, left as input/no-pull (matches TinyUSB's F4 BSP).
        let pupdr = (GPIOA_BASE + 0x0C) as *mut u32;
        write_volatile(pupdr, read_volatile(pupdr) & !(0b11 << 18)); // PA9 no-pull
        write_volatile(moder, read_volatile(moder) & !(0b11 << 18)); // PA9 input

        // Enable the OTG-FS clock, then force a peripheral reset so the core
        // starts from a known state (this is what stm32f4xx-hal's USB::new did
        // for us; without it a soft core reset alone left the PHY unconnected).
        let ahb2enr = RCC_AHB2ENR as *mut u32;
        write_volatile(ahb2enr, read_volatile(ahb2enr) | (1 << 7)); // OTGFSEN
        let ahb2rstr = (0x4002_3800 + 0x14) as *mut u32;
        write_volatile(ahb2rstr, read_volatile(ahb2rstr) | (1 << 7)); // OTGFSRST
        let t = now_us();
        while now_us().wrapping_sub(t) < 5 {}
        write_volatile(ahb2rstr, read_volatile(ahb2rstr) & !(1 << 7));
        let t = now_us();
        while now_us().wrapping_sub(t) < 50 {} // let the core come out of reset
    }
}

/// Force the OTG-FS device to connect without external VBUS sensing. The WeAct
/// Black Pill does not route USB VBUS to PA9, so the dwc2 core never sees a
/// valid session and never pulls up D+ (host sees nothing). This mirrors
/// CircuitPython's `BOARD_NO_VBUS_SENSE` path: ignore VBUS (`NOVBUSSENS`, clear
/// `VBUSBSEN/VBUSASEN`) and override B-session-valid (`GOTGCTL.BVALOEN|BVALOVAL`).
/// Must run AFTER TinyUSB's `dcd_init` so it isn't overwritten.
fn otg_no_vbus_sense() {
    const OTG_FS: u32 = 0x5000_0000;
    // SAFETY: OTG-FS is clocked + reset; these are the documented GCCFG/GOTGCTL
    // override bits (RM0383 §22).
    unsafe {
        let gotgctl = OTG_FS as *mut u32; // offset 0x000
        write_volatile(gotgctl, read_volatile(gotgctl) | (1 << 6) | (1 << 7)); // BVALOEN | BVALOVAL
        let gccfg = (OTG_FS + 0x038) as *mut u32;
        let mut g = read_volatile(gccfg);
        g |= 1 << 16; // PWRDWN: FS PHY active
        g |= 1 << 21; // NOVBUSSENS: ignore VBUS
        g &= !(1 << 19); // VBUSBSEN off
        g &= !(1 << 18); // VBUSASEN off
        write_volatile(gccfg, g);
    }
}

/// Desired duty (0..65535) for the on-board LED's software PWM, set by
/// `analogWrite(LED, ..)` and serviced in the main loop. `LED_PWM_ACTIVE` lets
/// `digitalWrite(LED, ..)` take the pin back (host-control program, etc.).
static LED_DUTY: AtomicU16 = AtomicU16::new(0);
static LED_PWM_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Drive the on-board LED (PC13, active-low, no timer channel) for one instant
/// of software PWM from the duty `analogWrite(LED, ..)` last stored. Called from
/// the main loop AND from inside `delay()`, so the LED keeps breathing while a
/// program is blocked in a delay (a busy-wait that would otherwise freeze it).
/// Timestamp comparison (not edge counting) is robust to the call rate; the
/// ~250 Hz carrier is above flicker fusion.
#[inline]
fn service_led_pwm() {
    if LED_PWM_ACTIVE.load(Ordering::Relaxed) {
        let duty = LED_DUTY.load(Ordering::Relaxed) as u32;
        let lit = (now_us() % 4_000) < duty * 4_000 / 65_536;
        gpio::write(LED_ENCODED, !lit);
    }
}

/// `analogWrite(pin, duty)`: PA0 → real hardware PWM; the on-board LED (PC13,
/// active-low, no timer channel) → software PWM serviced in the main loop; any
/// other pin → on/off threshold via GPIO.
fn pwm_apply(pin: u8, duty: u16) {
    if pin == PWM_PIN_ENCODED {
        pwm_set_ch1(duty);
    } else if pin == LED_ENCODED {
        gpio::set_mode(pin, 1); // output
        LED_DUTY.store(duty, Ordering::Relaxed);
        LED_PWM_ACTIVE.store(true, Ordering::Relaxed);
    } else {
        gpio::set_mode(pin, 1);
        gpio::write(pin, duty != 0);
    }
}

// --- The on-device host -------------------------------------------------------

/// Tiny host (no owned peripherals — everything is via registers/timer), so it
/// moves trivially across recompiles.
struct BlackPillHal {
    out: String,
    rx: Vec<u8>,
    rx_pos: usize,
}
impl BlackPillHal {
    fn new() -> Self {
        BlackPillHal { out: String::new(), rx: Vec::new(), rx_pos: 0 }
    }
    fn push_rx(&mut self, b: u8) {
        self.rx.push(b);
    }
}

impl Host<NanBox> for BlackPillHal {
    fn hal_call(&mut self, op: u16, arg: NanBox) -> NanBox {
        let n = arg.as_number();
        match op {
            halop::CONSOLE_LOG => {
                match arg.tag() {
                    Tag::Number => {
                        let _ = writeln!(self.out, "{}\r", n);
                    }
                    Tag::Bool => {
                        let _ = writeln!(self.out, "{}\r", arg.as_bool());
                    }
                    Tag::Undef => self.out.push_str("undefined\r\n"),
                    Tag::Null => self.out.push_str("null\r\n"),
                    Tag::Handle => self.out.push_str("[object]\r\n"),
                }
                NanBox::undefined()
            }
            halop::PWM_SET => {
                let v = n as u64;
                pwm_apply((v >> 16) as u8, (v & 0xFFFF) as u16);
                NanBox::undefined()
            }
            halop::PIN_MODE => {
                let v = n as u64;
                gpio::set_mode((v >> 3) as u8, (v & 0x7) as u8);
                NanBox::undefined()
            }
            halop::GPIO_SET => {
                let v = n as u64;
                let pin = (v >> 1) as u8;
                if pin == LED_ENCODED {
                    // digitalWrite(LED, ..) reclaims the LED from software PWM.
                    LED_PWM_ACTIVE.store(false, Ordering::Relaxed);
                }
                gpio::write(pin, (v & 1) != 0);
                NanBox::undefined()
            }
            halop::GPIO_GET => NanBox::from_number(if gpio::read(n as u8) { 1.0 } else { 0.0 }),
            halop::ADC_READ => NanBox::from_number(adc::analog_read(n as u8) as f64),
            halop::TEMP_READ => NanBox::from_number(adc::read_temperature_c()),
            halop::NOW => NanBox::from_number((now_us() / 1000) as f64),
            halop::DELAY => {
                let ms = n as u32;
                let start = now_us();
                while now_us().wrapping_sub(start) < ms.saturating_mul(1000) {
                    // Keep the LED's software PWM alive during the wait so a
                    // `delay()`-paced program (e.g. the breathing LED) still
                    // fades instead of freezing at one on/off level.
                    service_led_pwm();
                }
                NanBox::undefined()
            }
            halop::SERIAL_READ => {
                if self.rx_pos < self.rx.len() {
                    let b = self.rx[self.rx_pos];
                    self.rx_pos += 1;
                    NanBox::from_number(b as f64)
                } else {
                    NanBox::from_number(-1.0)
                }
            }
            // Real bus byte transfers on the default Black-Pill pins (bus.rs).
            halop::UART_WRITE => {
                bus::uart_write((n as u64 & 0xFF) as u8);
                NanBox::undefined()
            }
            halop::I2C_WRITE => {
                let v = n as u64;
                bus::i2c_write(((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8);
                NanBox::undefined()
            }
            halop::I2C_READ => {
                let v = n as u64;
                NanBox::from_number(bus::i2c_read((v & 0xFF) as u8) as f64)
            }
            halop::SPI_XFER => {
                NanBox::from_number(bus::spi_transfer((n as u64 & 0xFF) as u8) as f64)
            }
            _ => NanBox::undefined(),
        }
    }
    fn console_str(&mut self, s: &str) {
        self.out.push_str(s);
        self.out.push_str("\r\n");
    }
}

// --- On-chip compile ----------------------------------------------------------

fn path_to_83(path: &str) -> Option<[u8; 11]> {
    let base = path.rsplit('/').next().unwrap_or(path);
    let stem = base.split('.').next().unwrap_or(base);
    if stem.is_empty() || stem.len() > 8 {
        return None;
    }
    let mut name = [b' '; 11];
    for (i, ch) in stem.bytes().enumerate() {
        name[i] = ch.to_ascii_uppercase();
    }
    name[8] = b'T';
    name[9] = b'S';
    name[10] = b' ';
    Some(name)
}

fn build_module() -> Result<Module, String> {
    let mut main_src = String::new();
    if fat12::read_file(disk(), b"MAIN    TS ", &mut main_src).is_none() {
        return Err(String::from("MAIN.TS not found"));
    }
    let mut resolver = |path: &str| -> Option<String> {
        let name = path_to_83(path)?;
        let mut s = String::new();
        fat12::read_file(disk(), &name, &mut s)?;
        Some(s)
    };
    let board = mtsc_resident::pins::blackpill();
    mtsc_resident::compile_with_board(&main_src, &mut resolver, &board).map_err(|e| {
        let mut m = String::new();
        let _ = write!(m, "{e}");
        m
    })
}

/// FNV-1a hash of the current `MAIN.TS` contents — used to tell a real edit
/// from the OS's incidental FAT writes (mount dirty-bit, access times) so the
/// auto-reload only fires on an actual source change.
fn main_ts_hash() -> u64 {
    let mut s = String::new();
    if fat12::read_file(disk(), b"MAIN    TS ", &mut s).is_none() {
        return 0;
    }
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn make_vm(host: BlackPillHal) -> (Option<Vm<NanBox, BlackPillHal>>, String) {
    let mut host = host;
    host.out.clear();
    host.rx.clear();
    host.rx_pos = 0;
    match build_module() {
        Ok(module) => {
            let cfg = Config { gas_budget: 24, max_frames: 48, handle_capacity: 512 };
            match Vm::new(module, host, cfg) {
                Ok(mut vm) => match vm.start(0) {
                    Ok(()) => (Some(vm), String::from("\r\n---- running MAIN.TS ----\r\n")),
                    Err(t) => err_vm(t),
                },
                Err(t) => err_vm(t),
            }
        }
        Err(e) => {
            let mut m = String::new();
            let _ = write!(m, "\r\ncompile error: {e}\r\n");
            (None, m)
        }
    }
}
fn err_vm(t: mtsc_core::Trap) -> (Option<Vm<NanBox, BlackPillHal>>, String) {
    let mut m = String::new();
    let _ = write!(m, "trap: {t:?}\r\n");
    (None, m)
}

#[entry]
fn main() -> ! {
    {
        use core::mem::MaybeUninit;
        const HEAP_SIZE: usize = 64 * 1024;
        static mut HEAP_MEM: [MaybeUninit<u8>; HEAP_SIZE] = [MaybeUninit::uninit(); HEAP_SIZE];
        // SAFETY: once, before any allocation.
        unsafe { HEAP.init(core::ptr::addr_of_mut!(HEAP_MEM) as usize, HEAP_SIZE) }
    }

    let dp = pac::Peripherals::take().unwrap();

    // Clocks: HSE (25 MHz) → 96 MHz sysclk, exact 48 MHz USB (PLL48).
    let rcc = dp.RCC.constrain();
    let _clocks = rcc
        .cfgr
        .use_hse(HSE_MHZ.MHz())
        .sysclk(96.MHz())
        .pclk1(48.MHz())
        .require_pll48clk()
        .freeze();

    timer_init();
    pwm_init();
    otg_pins_init();

    // Load the persisted drive from flash; if blank, seed the built-in image
    // and persist it so a first boot leaves a valid saved disk.
    if !flash_load_disk() {
        disk()[..DISK_IMG.len().min(DISK_BYTES)]
            .copy_from_slice(&DISK_IMG[..DISK_IMG.len().min(DISK_BYTES)]);
        flash_save_disk();
    }

    // Hand the drive + console to the USB callbacks, then bring up TinyUSB.
    let storage_ptr: *mut (dyn Storage + 'static) = store();
    // SAFETY: `STORE`/`CONSOLE` are 'static and owned by the USB core hereafter.
    unsafe { mtsc_usb::tusb::register(storage_ptr, addr_of_mut!(CONSOLE)) }

    let mut usb = TinyUsb::new();
    usb.init();
    otg_no_vbus_sense(); // connect without external VBUS sensing (post dcd_init)
    // SAFETY: enable the OTG-FS interrupt now that TinyUSB is initialised.
    unsafe { cortex_m::peripheral::NVIC::unmask(Interrupt::OTG_FS) }

    // PC13 is the on-board LED, owned by the running TypeScript program via
    // analogWrite(LED, ..); the loop software-PWMs it from the duty TS sets.
    gpio::set_mode(LED_ENCODED, 1);

    let mut vm: Option<Vm<NanBox, BlackPillHal>> = None;
    let mut started = false;
    let mut last_step_us = now_us();
    let mut last_hash = 0u64; // MAIN.TS hash at the last run (auto-reload guard)

    loop {
        let now = now_us();
        usb.poll();

        // Software-PWM the on-board LED (PC13) from the duty the TypeScript
        // program last set via analogWrite(LED, ..). The breath pattern lives in
        // TS; this just reproduces the requested brightness (also done inside
        // delay(), so the LED keeps fading while a program is delaying).
        service_led_pwm();

        // Deliver host→board serial bytes to `serialReadByte()`.
        let mut scratch = [0u8; 64];
        let count = console().read(&mut scratch);
        if count > 0 {
            if let Some(v) = vm.as_mut() {
                for &b in &scratch[..count] {
                    v.host_mut().push_rx(b);
                }
            }
        }

        // Defer the first on-chip compile until enumeration completes: the
        // compile is the one long blocking step, and blocking before the host
        // has configured us would stall enumeration.
        if !started && usb.mounted() {
            started = true;
            let (nvm, banner) = make_vm(BlackPillHal::new());
            vm = nvm;
            console().write(banner.as_bytes());
            last_hash = main_ts_hash();
        }

        // A settled host save: if MAIN.TS actually changed, persist it and reboot
        // to run it (CircuitPython-style auto-reload). A clean reset re-enumerates
        // USB and re-runs MAIN.TS from the persisted image, so the new behavior +
        // console.log appear without a manual power cycle. Writes that don't change
        // MAIN.TS (the OS's mount dirty-bit / timestamps) are ignored so the board
        // doesn't reset-loop.
        if store().wrote && now.wrapping_sub(store().last_write_us) > 400_000 {
            store().wrote = false;
            if started && main_ts_hash() != last_hash {
                flash_save_disk();
                cortex_m::peripheral::SCB::sys_reset();
            }
        }

        // Step the VM in small slices so USB stays serviced.
        if vm.is_some() && now.wrapping_sub(last_step_us) >= 6_000 {
            last_step_us = now;
            let mut finished = false;
            if let Some(v) = vm.as_mut() {
                match v.run_slice() {
                    Slice::Done(val) => {
                        if val.tag() == Tag::Number {
                            let _ = writeln!(v.host_mut().out, "=> {}\r", val.as_number());
                        }
                        finished = true;
                    }
                    Slice::Trap(t) => {
                        let _ = writeln!(v.host_mut().out, "trap: {t:?}\r");
                        finished = true;
                    }
                    _ => {}
                }
                if !v.host().out.is_empty() {
                    let s = core::mem::take(&mut v.host_mut().out);
                    console().write(s.as_bytes());
                }
            }
            if finished {
                vm = None;
            }
        }
    }
}
