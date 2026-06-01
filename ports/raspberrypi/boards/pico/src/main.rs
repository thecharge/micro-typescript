//! RP2040 (Raspberry Pi Pico) firmware — Class-A silicon (Cortex-M0+, no FPU).
//!
//! USB Mass-Storage drive (MTSCPY) + CDC serial. Edit `MAIN.TS` (and friends)
//! on the drive; the board compiles the TypeScript on-chip and runs it, with a
//! **real HAL**: GPIO (any pin), PWM (LED), ADC + temperature sensor, delay/now,
//! and `serialReadByte` for host→board commands. `console.log` → serial.
//! `Ctrl-B` (0x02) reboots to BOOTSEL. I2C/SPI/UART transfers run on real
//! buses (any bus by number, configurable pins via `i2cConfig`/`spiConfig`/
//! `uartConfig`); a missing device times out and returns 0 (see `bus.rs`).

#![no_std]
#![no_main]

extern crate alloc;

use panic_halt as _;

use core::fmt::Write as _;

use alloc::string::String;
use alloc::vec::Vec;

use embedded_hal_0_2::PwmPin as _;
use rp_pico::entry;
use rp_pico::hal::{
    adc::Adc, clocks::init_clocks_and_plls, pac, pwm::Slices, usb::UsbBus, watchdog::Watchdog, Sio,
};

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
use mtsc_value::{Tag, Tagged, ValueRepr};

mod adc;
mod bus;
mod fat12;
mod gpio;
mod storage;

#[global_allocator]
static HEAP: Heap = Heap::empty();

#[link_section = ".boot2"]
#[used]
pub static BOOT2_FIRMWARE: [u8; 256] = rp2040_boot2::BOOT_LOADER_W25Q080;

static DISK_IMG: &[u8] = include_bytes!("../disk.img");
const DISK_BYTES: usize = 65536;
const SECTOR: usize = 512;
const BLOCKS: u32 = (DISK_BYTES / SECTOR) as u32;
const CTRL_BOOT: u8 = 0x02;

static mut DISK: [u8; DISK_BYTES] = [0u8; DISK_BYTES];

#[inline]
fn disk() -> &'static mut [u8] {
    // SAFETY: single-threaded; no overlapping &mut held across yields.
    unsafe { &mut *core::ptr::addr_of_mut!(DISK) }
}

/// Microseconds since boot (32-bit, wraps ~71 min) read from the timer.
#[inline]
fn now_us() -> u32 {
    // SAFETY: read-only access to the timer's raw low register.
    unsafe { (*pac::TIMER::ptr()).timerawl().read().bits() }
}

/// Set the LED PWM duty by writing the channel-4 B compare register directly
/// (the slice is configured + enabled once at boot).
fn pwm_set_led(duty: u16) {
    // SAFETY: write one PWM channel compare register.
    unsafe {
        (*pac::PWM::ptr()).ch(4).cc().modify(|_, w| w.b().bits(duty));
    }
}

/// The on-device host: tiny (no owned peripherals — everything is via registers
/// or the timer), so it moves trivially across recompiles.
struct PicoHal {
    out: String,
    rx: Vec<u8>,
    rx_pos: usize,
}
impl PicoHal {
    fn new() -> Self {
        PicoHal { out: String::new(), rx: Vec::new(), rx_pos: 0 }
    }
    fn push_rx(&mut self, b: u8) {
        self.rx.push(b);
    }
}

impl Host<Tagged> for PicoHal {
    fn hal_call(&mut self, op: u16, arg: Tagged) -> Tagged {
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
                Tagged::undefined()
            }
            halop::PWM_SET => {
                pwm_set_led((n as u64 & 0xFFFF) as u16);
                Tagged::undefined()
            }
            halop::PIN_MODE => {
                let v = n as u64;
                gpio::set_mode((v >> 3) as u8, (v & 0x7) as u8);
                Tagged::undefined()
            }
            halop::GPIO_SET => {
                let v = n as u64;
                gpio::write((v >> 1) as u8, (v & 1) != 0);
                Tagged::undefined()
            }
            halop::GPIO_GET => Tagged::from_number(if gpio::read(n as u8) { 1.0 } else { 0.0 }),
            halop::ADC_READ => Tagged::from_number(adc::analog_read(n as u8) as f64),
            halop::TEMP_READ => Tagged::from_number(adc::read_temperature_c()),
            halop::NOW => Tagged::from_number((now_us() / 1000) as f64),
            halop::DELAY => {
                let ms = n as u32;
                let start = now_us();
                while now_us().wrapping_sub(start) < ms.saturating_mul(1000) {}
                Tagged::undefined()
            }
            halop::SERIAL_READ => {
                if self.rx_pos < self.rx.len() {
                    let b = self.rx[self.rx_pos];
                    self.rx_pos += 1;
                    Tagged::from_number(b as f64)
                } else {
                    Tagged::from_number(-1.0)
                }
            }
            halop::I2C_WRITE => {
                let v = n as u64; // bus*65536 + addr*256 + byte
                bus::i2c_write(
                    ((v >> 16) & 0xFF) as usize,
                    ((v >> 8) & 0xFF) as u8,
                    (v & 0xFF) as u8,
                );
                Tagged::undefined()
            }
            halop::I2C_READ => {
                let v = n as u64; // bus*256 + addr
                Tagged::from_number(
                    bus::i2c_read(((v >> 8) & 0xFF) as usize, (v & 0xFF) as u8) as f64
                )
            }
            halop::SPI_XFER => {
                let v = n as u64; // bus*256 + byte
                Tagged::from_number(
                    bus::spi_transfer(((v >> 8) & 0xFF) as usize, (v & 0xFF) as u8) as f64
                )
            }
            halop::UART_WRITE => {
                let v = n as u64; // port*256 + byte
                bus::uart_write(((v >> 8) & 0xFF) as usize, (v & 0xFF) as u8);
                Tagged::undefined()
            }
            halop::I2C_CONFIG => {
                let v = n as u64; // bus*2^40 + sda*2^32 + scl*2^24 + freq
                bus::i2c_config(
                    (v >> 40) as usize,
                    ((v >> 32) & 0xFF) as u8,
                    ((v >> 24) & 0xFF) as u8,
                    (v & 0xFF_FFFF) as u32,
                );
                Tagged::undefined()
            }
            halop::SPI_CONFIG => {
                let v = n as u64; // bus*2^39 + sck*2^34 + tx*2^29 + rx*2^24 + freq
                bus::spi_config(
                    (v >> 39) as usize,
                    ((v >> 34) & 0x1F) as u8,
                    ((v >> 29) & 0x1F) as u8,
                    ((v >> 24) & 0x1F) as u8,
                    (v & 0xFF_FFFF) as u32,
                );
                Tagged::undefined()
            }
            halop::UART_CONFIG => {
                let v = n as u64; // port*2^40 + tx*2^32 + rx*2^24 + baud
                bus::uart_config(
                    (v >> 40) as usize,
                    ((v >> 32) & 0xFF) as u8,
                    ((v >> 24) & 0xFF) as u8,
                    (v & 0xFF_FFFF) as u32,
                );
                Tagged::undefined()
            }
            _ => Tagged::undefined(),
        }
    }
    fn console_str(&mut self, s: &str) {
        self.out.push_str(s);
        self.out.push_str("\r\n");
    }
}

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
    let board = mtsc_resident::pins::pico();
    mtsc_resident::compile_with_board(&main_src, &mut resolver, &board).map_err(|e| {
        let mut m = String::new();
        let _ = write!(m, "{e}");
        m
    })
}

/// Build a fresh VM (reusing the host so peripherals/state carry over).
/// FNV-1a hash of MAIN.TS — tells a real edit from the OS's incidental FAT
/// writes (mount dirty-bit) so auto-reload only fires on an actual change.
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

fn make_vm(host: PicoHal) -> (Option<Vm<Tagged, PicoHal>>, String) {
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

fn err_vm(t: mtsc_core::Trap) -> (Option<Vm<Tagged, PicoHal>>, String) {
    let mut m = String::new();
    let _ = write!(m, "trap: {t:?}\r\n");
    (None, m)
}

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
    b[16..32].copy_from_slice(b"Pico Disk       ");
    b[32..36].copy_from_slice(b"1.0 ");
    b
}
fn sense_response() -> [u8; 18] {
    let mut b = [0u8; 18];
    b[0] = 0x70;
    b[7] = 10;
    b
}

#[entry]
fn main() -> ! {
    {
        use core::mem::MaybeUninit;
        const HEAP_SIZE: usize = 110 * 1024;
        static mut HEAP_MEM: [MaybeUninit<u8>; HEAP_SIZE] = [MaybeUninit::uninit(); HEAP_SIZE];
        // SAFETY: once, before any allocation.
        unsafe { HEAP.init(core::ptr::addr_of_mut!(HEAP_MEM) as usize, HEAP_SIZE) }
    }
    // Load the persisted drive from flash via the shared mtsc-fs BlockDevice; if
    // the region is blank/invalid, seed the built-in image in RAM only (no
    // flash write at boot — that earlier bricked the board; persistence happens
    // on save). The disk lives at flash +1 MiB, clear of the firmware.
    {
        let mut flash = storage::FlashBlock::new();
        let d = disk();
        let mut blk = [0u8; SECTOR];
        let mut ok = true;
        for lba in 0..BLOCKS {
            if mtsc_fs::BlockDevice::read_block(&mut flash, lba, &mut blk).is_ok() {
                let off = lba as usize * SECTOR;
                d[off..off + SECTOR].copy_from_slice(&blk);
            } else {
                ok = false;
                break;
            }
        }
        // Validate it's OUR image (our MAIN.TS is present) — a bare 0x55AA FAT
        // signature isn't enough, since the flash region can hold leftover data
        // from a prior CircuitPython/other install. If it isn't ours, seed the
        // built-in image in RAM (the next save persists it over the leftover).
        let mut probe = String::new();
        let ours = ok && fat12::read_file(d, b"MAIN    TS ", &mut probe).is_some();
        if !ours {
            d[..DISK_IMG.len().min(DISK_BYTES)]
                .copy_from_slice(&DISK_IMG[..DISK_IMG.len().min(DISK_BYTES)]);
        }
    }

    let mut pac = pac::Peripherals::take().unwrap();
    let mut watchdog = Watchdog::new(pac.WATCHDOG);
    let clocks = init_clocks_and_plls(
        rp_pico::XOSC_CRYSTAL_FREQ,
        pac.XOSC,
        pac.CLOCKS,
        pac.PLL_SYS,
        pac.PLL_USB,
        &mut pac.RESETS,
        &mut watchdog,
    )
    .ok()
    .unwrap();

    // Enable the 1 MHz timer tick (12 MHz xtal / 12) so the timer counts µs.
    // SAFETY: configures the watchdog tick generator once.
    unsafe {
        (*pac::WATCHDOG::ptr()).tick().write(|w| w.cycles().bits(12).enable().set_bit());
    }

    let sio = Sio::new(pac.SIO);
    let pins = rp_pico::Pins::new(pac.IO_BANK0, pac.PADS_BANK0, sio.gpio_bank0, &mut pac.RESETS);

    // PWM on GP25 (LED) = slice 4 channel B, configured once then driven by reg.
    let pwm_slices = Slices::new(pac.PWM, &mut pac.RESETS);
    let mut pwm = pwm_slices.pwm4;
    pwm.set_ph_correct();
    pwm.enable();
    pwm.channel_b.output_to(pins.led);
    pwm.channel_b.set_duty(0);

    // Bring the ADC out of reset / enable it; reads happen via registers.
    let _adc = Adc::new(pac.ADC, &mut pac.RESETS);

    let usb_bus = UsbBusAllocator::new(UsbBus::new(
        pac.USBCTRL_REGS,
        pac.USBCTRL_DPRAM,
        clocks.usb_clock,
        true,
        &mut pac.RESETS,
    ));
    let mut scsi = Scsi::new(&usb_bus, 64, 0, [0u8; 512]).expect("scsi");
    let mut serial = SerialPort::new(&usb_bus);
    let mut usb_dev = UsbDeviceBuilder::new(&usb_bus, UsbVidPid(0x16c0, 0x27dd))
        .strings(&[StringDescriptors::default()
            .manufacturer("MTSC-1")
            .product("MTSC-1 Pico")
            .serial_number("MTSC0001")])
        .unwrap()
        .composite_with_iads()
        .build();

    let mut io = Io::default();
    let mut dirty = false;
    let mut last_write_us = now_us();
    let mut last_step_us = now_us();

    // Defer the first on-chip compile until USB is configured: the multi-second
    // compile would otherwise block enumeration, so the MSC drive mounted only
    // intermittently. (Same fix the STM32 port uses.)
    let mut vm: Option<Vm<Tagged, PicoHal>> = None;
    let mut started = false;
    let mut last_hash = 0u64;
    let mut outbox = String::new();
    let mut out_off = 0usize;

    loop {
        let now = now_us();
        let polled = usb_dev.poll(&mut [&mut scsi, &mut serial]);

        // Continuous breathing heartbeat on the LED until the program starts
        // (then the program drives it) — there is always a pulsing light.
        if !started {
            let phase = (now / 8) % 131_072;
            let duty = if phase < 65_536 { phase } else { 131_071 - phase } as u16;
            pwm_set_led(duty);
        }

        if !started && usb_dev.state() == UsbDeviceState::Configured {
            started = true;
            let (nvm, banner) = make_vm(PicoHal::new());
            vm = nvm;
            outbox.push_str(&banner);
            last_hash = main_ts_hash();
        }
        if polled {
            let mut scratch = [0u8; 64];
            if let Ok(count) = serial.read(&mut scratch) {
                for &b in &scratch[..count] {
                    if b == CTRL_BOOT {
                        rp_pico::hal::rom_data::reset_to_usb_boot(0, 0);
                    } else if let Some(v) = vm.as_mut() {
                        v.host_mut().push_rx(b); // deliver to serialReadByte()
                    }
                }
            }
        }

        let _ = scsi.poll(|mut cmd: Command<ScsiCommand, Scsi<BulkOnly<UsbBus, [u8; 512]>>>| {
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
                    // Deliver the FULL requested length: disk bytes where
                    // present, zeros past the end — keeps the data-phase residue
                    // exact so no short packet is sent (some hosts hang on one)
                    // and the command always completes. See fix-msc-read-overrun.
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
                    // Consume the FULL requested length; store disk bytes where
                    // present, sink (discard) any bytes past the end.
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

        // On a settled save: if MAIN.TS actually changed, persist it to flash
        // (shared mtsc-fs BlockDevice) and reboot to run it (auto-reload). A
        // clean reset reloads the persisted image, recompiles, and runs — so the
        // edit survives a power cycle and takes effect without manual steps.
        // Incidental writes (the OS mount dirty-bit) don't change MAIN.TS, so
        // they don't trigger a reset-loop.
        if dirty && now.wrapping_sub(last_write_us) > 400_000 {
            dirty = false;
            if started && main_ts_hash() != last_hash {
                let mut flash = storage::FlashBlock::new();
                let _ = mtsc_fs::BlockDevice::write_all(&mut flash, disk());
                cortex_m::peripheral::SCB::sys_reset();
            }
        }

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
                    outbox.push_str(&s);
                }
            }
            if finished {
                // Keep the host (and its peripherals) for the next program.
                vm = None;
            }
        }

        if out_off < outbox.len() {
            let bytes = outbox.as_bytes();
            if let Ok(n) = serial.write(&bytes[out_off..]) {
                out_off += n;
            }
        } else if !outbox.is_empty() {
            outbox.clear();
            out_off = 0;
        }
    }
}
