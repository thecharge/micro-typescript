//! STM32F411 "Black Pill" firmware — Class-B silicon (Cortex-M4F, has FPU).
//!
//! USB OTG-FS composite: a Mass-Storage drive (MTSCBP) + CDC serial. Edit
//! `MAIN.TS` on the drive; the board compiles the TypeScript on-chip (using the
//! Black-Pill pin map, so `LED`/`PC13`/`PA0` resolve) and runs it on the VM with
//! the **NaN-box** value representation, with a real HAL: GPIO (any pin by
//! port+pin), PWM on a timer pin (PA0/TIM2_CH1), the on-board LED (PC13,
//! active-low) on/off, ADC + internal temperature sensor, delay/now, and
//! `serialReadByte` for host→board commands. `console.log` → serial.

#![no_std]
#![no_main]
// Register code writes `BASE + 0x00` to name the offset of a field at offset 0,
// and the USB-MSC poll closure has an irreducibly nested type — both are clear
// in context.
#![allow(clippy::identity_op, clippy::type_complexity)]

extern crate alloc;

use panic_halt as _;

use core::fmt::Write as _;
use core::ptr::{read_volatile, write_volatile};

use alloc::string::String;
use alloc::vec::Vec;

use cortex_m_rt::entry;
use stm32f4xx_hal::otg_fs::{UsbBus, USB};
use stm32f4xx_hal::pac;
use stm32f4xx_hal::prelude::*;

use usb_device::class_prelude::UsbBusAllocator;
use usb_device::device::{StringDescriptors, UsbDeviceState};
use usb_device::prelude::{UsbDeviceBuilder, UsbVidPid};
use usbd_serial::SerialPort;
use usbd_storage::subclass::scsi::{Scsi, ScsiCommand};
use usbd_storage::subclass::Command;
use usbd_storage::transport::bbb::BulkOnly;

use embedded_alloc::LlffHeap as Heap;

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

static DISK_IMG: &[u8] = include_bytes!("../disk.img");
const DISK_BYTES: usize = 32768;
const SECTOR: usize = 512;
const BLOCKS: u32 = (DISK_BYTES / SECTOR) as u32;

static mut DISK: [u8; DISK_BYTES] = [0u8; DISK_BYTES];
/// USB OTG-FS endpoint memory (words). 4 endpoints on the F411.
static mut EP_MEMORY: [u32; 320] = [0; 320];

const LED_ENCODED: u8 = 45; // PC13 (on-board LED, active-low)
const PWM_PIN_ENCODED: u8 = 0; // PA0 = TIM2_CH1

/// External crystal (HSE) frequency, in MHz. The WeAct Black Pill spec uses a
/// **25 MHz** HSE (and a 32.768 kHz LSE for the RTC, unused here). USB needs an
/// *exact* 48 MHz clock derived from this, so it MUST match the board. A
/// mismatch shows up as `device descriptor read/64, error -110` on the host.
const HSE_MHZ: u32 = 25;

/// USB mode select. The STM32F411 OTG-FS has only **4 IN endpoints**, and a
/// composite MSC+CDC needs all four at once (EP0 + CDC-notify + CDC-data +
/// MSC-data), which breaks EP0 on this silicon. So this board picks ONE:
///
/// * `false` (default) → **MSC drive only** (`MTSCBP`): edit `MAIN.TS` on the
///   drive, the board recompiles + runs it on save. No serial console.
/// * `true` → **CDC serial only** ([`run_cdc`]): `console.log` + host control
///   over `/dev/ttyACM`, program runs on-chip, but no editable drive.
const CDC_ONLY: bool = cfg!(feature = "cdc-only");

#[inline]
fn disk() -> &'static mut [u8] {
    // SAFETY: single-threaded; no overlapping &mut held across yields.
    unsafe { &mut *core::ptr::addr_of_mut!(DISK) }
}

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

/// Configure PA0 as TIM2_CH1 PWM output (~1.4 kHz, 16-bit duty).
fn pwm_init() {
    // SAFETY: one-time setup of PA0 alternate function and TIM2 channel 1.
    unsafe {
        // GPIOA clock + PA0 to AF1 (TIM2_CH1).
        let ahb1 = (0x4002_3800 + 0x30) as *mut u32;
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

/// `analogWrite(pin, duty)`: PA0 → real PWM; the LED (PC13, active-low) and any
/// other pin → on/off threshold via GPIO.
fn pwm_apply(pin: u8, duty: u16) {
    if pin == PWM_PIN_ENCODED {
        pwm_set_ch1(duty);
    } else if pin == LED_ENCODED {
        gpio::set_mode(pin, 1); // output
        gpio::write(pin, duty == 0); // active-low: duty>0 → drive low → LED on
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
                gpio::write((v >> 1) as u8, (v & 1) != 0);
                NanBox::undefined()
            }
            halop::GPIO_GET => NanBox::from_number(if gpio::read(n as u8) { 1.0 } else { 0.0 }),
            halop::ADC_READ => NanBox::from_number(adc::analog_read(n as u8) as f64),
            halop::TEMP_READ => NanBox::from_number(adc::read_temperature_c()),
            halop::NOW => NanBox::from_number((now_us() / 1000) as f64),
            halop::DELAY => {
                let ms = n as u32;
                let start = now_us();
                while now_us().wrapping_sub(start) < ms.saturating_mul(1000) {}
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

/// FNV-1a hash of the current `MAIN.TS` + `PWMLED.TS` bytes on the RAM disk.
/// Used to recompile only when the *source actually changes* — the host writes
/// FAT metadata (e.g. the dirty bit) on mount, and recompiling on every such
/// write would needlessly restart (or, on a failed compile, kill) the VM.
fn source_hash() -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    let mut acc = |s: &str| {
        for b in s.bytes() {
            h ^= b as u32;
            h = h.wrapping_mul(0x0100_0193);
        }
    };
    let mut main_src = String::new();
    if fat12::read_file(disk(), b"MAIN    TS ", &mut main_src).is_some() {
        acc(&main_src);
    }
    let mut pwm_src = String::new();
    if fat12::read_file(disk(), b"PWMLED  TS ", &mut pwm_src).is_some() {
        acc(&pwm_src);
    }
    h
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

// --- USB-MSC (SCSI) -----------------------------------------------------------

#[derive(Default)]
struct Io {
    read_active: bool,
    read_off: usize,
    read_end: usize,
    write_active: bool,
    write_off: usize,
    write_end: usize,
}

fn inquiry_response() -> [u8; 36] {
    let mut b = [0u8; 36];
    b[1] = 0x80;
    b[2] = 0x04;
    b[3] = 0x02;
    b[4] = 31;
    b[8..16].copy_from_slice(b"MTSC-1  ");
    b[16..32].copy_from_slice(b"BlackPill Disk  ");
    b[32..36].copy_from_slice(b"1.0 ");
    b
}
fn sense_response() -> [u8; 18] {
    let mut b = [0u8; 18];
    b[0] = 0x70;
    b[7] = 10;
    b
}

/// CDC-only runtime: the STM32F411 OTG-FS has only 4 IN endpoints, and the
/// composite MSC+CDC needs all four at once (EP0 + CDC-notify + CDC-data +
/// MSC-data), which breaks EP0 on this silicon. So when `DIAG_CDC_ONLY` is set
/// we bring up **CDC serial only** (3 endpoints) and run the embedded `MAIN.TS`
/// on-chip: the LED breathes via PWM, `console.log` streams to the serial port,
/// and `serialReadByte()` receives host bytes. The drive (MSC) is unavailable
/// in this mode — edit the program by reflashing or over serial. Never returns.
fn run_cdc(usb_bus: &UsbBusAllocator<UsbBus<USB>>) -> ! {
    let mut serial = SerialPort::new(usb_bus);
    let mut usb_dev = UsbDeviceBuilder::new(usb_bus, UsbVidPid(0x16c0, 0x27dd))
        .strings(&[StringDescriptors::default()
            .manufacturer("MTSC-1")
            .product("MTSC-1 BlackPill")
            .serial_number("MTSCBP01")])
        .unwrap()
        .device_class(usbd_serial::USB_CLASS_CDC)
        .build();

    let mut vm: Option<Vm<NanBox, BlackPillHal>> = None;
    let mut started = false;
    let mut outbox = String::new();
    let mut out_off = 0usize;
    let mut last_step = now_us();

    loop {
        let now = now_us();
        let polled = usb_dev.poll(&mut [&mut serial]);

        // Compile + start the embedded MAIN.TS once the host has enumerated us.
        if !started && usb_dev.state() == UsbDeviceState::Configured {
            started = true;
            let (nvm, banner) = make_vm(BlackPillHal::new());
            vm = nvm;
            outbox.push_str(&banner);
            // One-time OTG diagnostic (no ST-Link needed). `cid` is the OTG core
            // id the USB crate uses to decide VBUS-sense config; `gccfg` is the
            // live setting (bit21 = NOVBUSSENS for F429-like / VBDEN for
            // F446-like). This tells us whether VBUS sensing is left enabled.
            // SAFETY: read-only access to two OTG-FS global registers.
            let cid = unsafe { read_volatile(0x5000_003C as *const u32) };
            let gccfg = unsafe { read_volatile(0x5000_0038 as *const u32) };
            let _ = write!(outbox, "OTG cid={cid:#010x} gccfg={gccfg:#010x}\r\n");
        }

        if polled {
            let mut scratch = [0u8; 64];
            if let Ok(count) = serial.read(&mut scratch) {
                for &b in &scratch[..count] {
                    if let Some(v) = vm.as_mut() {
                        v.host_mut().push_rx(b); // deliver to serialReadByte()
                    }
                }
            }
        }

        if vm.is_some() && now.wrapping_sub(last_step) >= 6_000 {
            last_step = now;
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
                    outbox.push_str(&s);
                }
            }
            if finished {
                vm = None;
            }
        }

        if out_off < outbox.len() {
            if let Ok(c) = serial.write(&outbox.as_bytes()[out_off..]) {
                out_off += c;
            }
        } else if !outbox.is_empty() {
            outbox.clear();
            out_off = 0;
        }
    }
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
    disk()[..DISK_IMG.len().min(DISK_BYTES)]
        .copy_from_slice(&DISK_IMG[..DISK_IMG.len().min(DISK_BYTES)]);

    let dp = pac::Peripherals::take().unwrap();

    // Clocks: HSE (8 or 25 MHz, see HSE_MHZ) → 96 MHz sysclk, exact 48 MHz USB.
    let rcc = dp.RCC.constrain();
    let clocks = rcc
        .cfgr
        .use_hse(HSE_MHZ.MHz())
        .sysclk(96.MHz())
        .pclk1(48.MHz())
        .require_pll48clk()
        .freeze();

    timer_init();
    pwm_init();

    // USB OTG-FS on PA11 (DM) / PA12 (DP).
    let gpioa = dp.GPIOA.split();
    let usb = USB::new(
        (dp.OTG_FS_GLOBAL, dp.OTG_FS_DEVICE, dp.OTG_FS_PWRCLK),
        (gpioa.pa11, gpioa.pa12),
        &clocks,
    );
    // SAFETY: EP_MEMORY is used only here to back the single USB bus.
    let usb_bus: UsbBusAllocator<UsbBus<USB>> =
        UsbBus::new(usb, unsafe { &mut *core::ptr::addr_of_mut!(EP_MEMORY) });

    if CDC_ONLY {
        run_cdc(&usb_bus); // never returns
    }

    // MSC-only: just the mass-storage class (EP0 + bulk IN/OUT = 2 endpoints),
    // well within the F411's budget. No CDC/serial in this mode.
    let mut scsi = Scsi::new(&usb_bus, 64, 0, [0u8; 512]).expect("scsi");
    let mut usb_dev = UsbDeviceBuilder::new(&usb_bus, UsbVidPid(0x16c0, 0x27dd))
        .strings(&[StringDescriptors::default()
            .manufacturer("MTSC-1")
            .product("MTSC-1 BlackPill")
            .serial_number("MTSCBP01")])
        .unwrap()
        .build();

    let mut io = Io::default();
    let mut dirty = false;
    let mut last_write_us = now_us();
    let mut last_step_us = now_us();

    // Defer the first on-chip compile until USB is fully enumerated: the
    // compile is the one long blocking step, and blocking before the host has
    // read our descriptors makes enumeration fail (descriptor read timeout).
    let mut vm: Option<Vm<NanBox, BlackPillHal>> = None;
    let mut started = false;
    let mut src_hash: u32 = 0;

    loop {
        let now = now_us();
        usb_dev.poll(&mut [&mut scsi]);

        // Once the host has configured us, run the initial compile (once).
        if !started && usb_dev.state() == UsbDeviceState::Configured {
            started = true;
            let (nvm, _banner) = make_vm(BlackPillHal::new());
            vm = nvm;
            src_hash = source_hash();
        }

        let _ =
            scsi.poll(|mut cmd: Command<ScsiCommand, Scsi<BulkOnly<UsbBus<USB>, [u8; 512]>>>| {
                let d = disk();
                match &cmd.kind {
                    ScsiCommand::TestUnitReady => cmd.pass(),
                    ScsiCommand::Inquiry { .. } => {
                        let _ = cmd.try_write_data_all(&inquiry_response());
                        cmd.pass();
                    }
                    ScsiCommand::RequestSense { .. } => {
                        let _ = cmd.try_write_data_all(&sense_response());
                        cmd.pass();
                    }
                    ScsiCommand::ReadCapacity10 => {
                        let mut b = [0u8; 8];
                        b[0..4].copy_from_slice(&(BLOCKS - 1).to_be_bytes());
                        b[4..8].copy_from_slice(&(SECTOR as u32).to_be_bytes());
                        let _ = cmd.try_write_data_all(&b);
                        cmd.pass();
                    }
                    ScsiCommand::ReadFormatCapacities { .. } => {
                        let mut b = [0u8; 12];
                        b[3] = 8;
                        b[4..8].copy_from_slice(&BLOCKS.to_be_bytes());
                        b[8] = 0x02;
                        let bl = (SECTOR as u32).to_be_bytes();
                        b[9..12].copy_from_slice(&bl[1..]);
                        let _ = cmd.try_write_data_all(&b);
                        cmd.pass();
                    }
                    ScsiCommand::ModeSense6 { .. } => {
                        let b = [0x03u8, 0, 0, 0];
                        let _ = cmd.try_write_data_all(&b);
                        cmd.pass();
                    }
                    ScsiCommand::ModeSense10 { .. } => {
                        let b = [0u8, 6, 0, 0, 0, 0, 0, 0];
                        let _ = cmd.try_write_data_all(&b);
                        cmd.pass();
                    }
                    ScsiCommand::Read { lba, len } => {
                        if !io.read_active {
                            io.read_off = *lba as usize * SECTOR;
                            io.read_end = io.read_off + *len as usize * SECTOR;
                            io.read_active = true;
                        }
                        // Deliver the FULL requested length: real disk bytes
                        // where present, zeros past the end. This keeps the data
                        // phase residue exact (reaches 0) so we never send a
                        // short packet that some hosts hang on (usbd-storage
                        // bbb.rs note), and the command always completes. A read
                        // past the 32 KB disk (kernel partition probe / read-
                        // ahead) returns zeros instead of stalling. See
                        // fix-msc-read-overrun.
                        if io.read_off < io.read_end {
                            let r = if io.read_off < d.len() {
                                let e = io.read_end.min(d.len());
                                cmd.write_data(&d[io.read_off..e])
                            } else {
                                let zeros = [0u8; SECTOR];
                                let want = (io.read_end - io.read_off).min(SECTOR);
                                cmd.write_data(&zeros[..want])
                            };
                            if let Ok(n) = r {
                                io.read_off += n;
                            }
                        }
                        if io.read_off >= io.read_end {
                            io.read_active = false;
                            cmd.pass();
                        }
                    }
                    ScsiCommand::Write { lba, len } => {
                        if !io.write_active {
                            io.write_off = *lba as usize * SECTOR;
                            io.write_end = io.write_off + *len as usize * SECTOR;
                            io.write_active = true;
                        }
                        // Consume the FULL requested length so the data phase
                        // completes; store real disk bytes where present, sink
                        // (discard) any bytes past the end of the 32 KB disk.
                        if io.write_off < io.write_end {
                            let r = if io.write_off < d.len() {
                                let e = io.write_end.min(d.len());
                                cmd.read_data(&mut d[io.write_off..e])
                            } else {
                                let mut sink = [0u8; SECTOR];
                                let want = (io.write_end - io.write_off).min(SECTOR);
                                cmd.read_data(&mut sink[..want])
                            };
                            if let Ok(n) = r {
                                io.write_off += n;
                            }
                        }
                        if io.write_off >= io.write_end {
                            io.write_active = false;
                            dirty = true;
                            last_write_us = now;
                            cmd.pass();
                        }
                    }
                    _ => cmd.fail(),
                }
            });

        // Host saved a file: recompile + rerun ONLY when the source actually
        // changed (ignore the host's FAT-metadata writes), and only swap in the
        // new program if it compiles — otherwise keep the running VM alive.
        if dirty && now.wrapping_sub(last_write_us) > 400_000 {
            dirty = false;
            let h = source_hash();
            if h != src_hash {
                let (nvm, _banner) = make_vm(BlackPillHal::new());
                if nvm.is_some() {
                    pwm_set_ch1(0);
                    vm = nvm;
                    src_hash = h;
                }
            }
        }

        if vm.is_some() && now.wrapping_sub(last_step_us) >= 6_000 {
            last_step_us = now;
            let mut finished = false;
            if let Some(v) = vm.as_mut() {
                match v.run_slice() {
                    Slice::Done(_) | Slice::Trap(_) => finished = true,
                    _ => {}
                }
                // No serial sink in MSC mode: drop console output so the
                // buffer can't grow without bound on a logging program.
                v.host_mut().out.clear();
            }
            if finished {
                vm = None;
            }
        }
    }
}
