//! RP2040 (Raspberry Pi Pico) firmware — Class-A silicon (Cortex-M0+, no FPU).
//!
//! Presents a **USB Mass-Storage drive (MTSCPY)** with two editable TypeScript
//! files — `PWMLED.TS` (a `PwmLed` class over the built-in `analogWrite` PWM
//! API) and `MAIN.TS` (the index: a `while` loop that sets LED brightness).
//! Editing/saving either file makes the board re-read both off the FAT,
//! **compile the TypeScript on-chip** (`mtsc-resident`, multi-file), and run it
//! by *stepping the VM cooperatively* so a `while(true)` loop pulses the LED on
//! **real PWM (GP25)** while USB stays responsive. `console.log` goes to the
//! CDC serial console. `Ctrl-B` (0x02) reboots to BOOTSEL.

#![no_std]
#![no_main]

extern crate alloc;

use panic_halt as _;

use core::fmt::Write as _;

use alloc::string::String;

use embedded_hal_0_2::PwmPin as _; // brings Channel::set_duty into scope

use rp_pico::entry;
use rp_pico::hal::{
    clocks::init_clocks_and_plls, pac, pwm::Slices, usb::UsbBus, watchdog::Watchdog, Sio, Timer,
};

use usb_device::class_prelude::UsbBusAllocator;
use usb_device::device::StringDescriptors;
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

mod fat12;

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

/// Host bridge: captures `console.log` and the latest PWM duty.
struct DeviceHost {
    out: String,
    pwm_duty: u16,
    pwm_dirty: bool,
}
impl DeviceHost {
    fn new() -> Self {
        DeviceHost { out: String::new(), pwm_duty: 0, pwm_dirty: false }
    }
}
impl Host<Tagged> for DeviceHost {
    fn hal_call(&mut self, op: u16, arg: Tagged) -> Tagged {
        match op {
            halop::CONSOLE_LOG => match arg.tag() {
                Tag::Number => {
                    let _ = writeln!(self.out, "{}\r", arg.as_number());
                }
                Tag::Bool => {
                    let _ = writeln!(self.out, "{}\r", arg.as_bool());
                }
                Tag::Undef => self.out.push_str("undefined\r\n"),
                Tag::Null => self.out.push_str("null\r\n"),
                Tag::Handle => self.out.push_str("[object]\r\n"),
            },
            halop::PWM_SET => {
                // arg = pin * 65536 + duty; we drive only the LED (GP25).
                let n = arg.as_number() as u64;
                self.pwm_duty = (n & 0xFFFF) as u16;
                self.pwm_dirty = true;
            }
            // GPIO/ADC/I2C/SPI/UART/delay are emulator-complete; on this board
            // only PWM is wired to silicon so far. Read ops return 0 so programs run.
            halop::GPIO_GET | halop::ADC_READ | halop::I2C_READ | halop::SPI_XFER => {
                return Tagged::from_number(0.0);
            }
            _ => {}
        }
        Tagged::undefined()
    }
    fn console_str(&mut self, s: &str) {
        self.out.push_str(s);
        self.out.push_str("\r\n");
    }
}

/// Map an import path like `"./pwmled"` to an 8.3 FAT name `PWMLED  TS`.
fn path_to_83(path: &str) -> Option<[u8; 11]> {
    let base = path.rsplit('/').next().unwrap_or(path);
    let stem = base.split('.').next().unwrap_or(base);
    if stem.is_empty() || stem.len() > 8 {
        return None;
    }
    let mut n = [b' '; 11];
    for (i, ch) in stem.bytes().enumerate() {
        n[i] = ch.to_ascii_uppercase();
    }
    n[8] = b'T';
    n[9] = b'S';
    n[10] = b' ';
    Some(n)
}

/// Compile MAIN.TS (+ imports) from the FAT into a runnable module.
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
    mtsc_resident::compile_with_resolver(&main_src, &mut resolver).map_err(|e| {
        let mut m = String::new();
        let _ = write!(m, "{e}");
        m
    })
}

/// Build a fresh VM for the current MAIN.TS, plus a banner line.
fn make_vm() -> (Option<Vm<Tagged, DeviceHost>>, String) {
    match build_module() {
        Ok(module) => {
            let cfg = Config { gas_budget: 24, max_frames: 48, handle_capacity: 512 };
            match Vm::new(module, DeviceHost::new(), cfg) {
                Ok(mut vm) => match vm.start(0) {
                    Ok(()) => (Some(vm), String::from("\r\n---- running MAIN.TS ----\r\n")),
                    Err(t) => {
                        let mut m = String::new();
                        let _ = write!(m, "start trap: {t:?}\r\n");
                        (None, m)
                    }
                },
                Err(t) => {
                    let mut m = String::new();
                    let _ = write!(m, "vm init trap: {t:?}\r\n");
                    (None, m)
                }
            }
        }
        Err(e) => {
            let mut m = String::new();
            let _ = write!(m, "\r\ncompile error: {e}\r\n");
            (None, m)
        }
    }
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
    disk()[..DISK_IMG.len().min(DISK_BYTES)]
        .copy_from_slice(&DISK_IMG[..DISK_IMG.len().min(DISK_BYTES)]);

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

    let timer = Timer::new(pac.TIMER, &mut pac.RESETS, &clocks);
    let sio = Sio::new(pac.SIO);
    let pins = rp_pico::Pins::new(pac.IO_BANK0, pac.PADS_BANK0, sio.gpio_bank0, &mut pac.RESETS);

    // PWM on GP25 (the onboard LED) = PWM slice 4, channel B.
    let pwm_slices = Slices::new(pac.PWM, &mut pac.RESETS);
    let mut pwm = pwm_slices.pwm4;
    pwm.set_ph_correct();
    pwm.enable();
    pwm.channel_b.output_to(pins.led);
    pwm.channel_b.set_duty(0);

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
    let mut last_write_us = timer.get_counter().ticks();
    let mut last_step_us = timer.get_counter().ticks();

    let (mut vm, banner) = make_vm();
    let mut outbox = banner;
    let mut out_off = 0usize;

    loop {
        let now = timer.get_counter().ticks();
        let polled = usb_dev.poll(&mut [&mut scsi, &mut serial]);
        if polled {
            let mut scratch = [0u8; 64];
            if let Ok(n) = serial.read(&mut scratch) {
                if scratch[..n].iter().any(|&c| c == CTRL_BOOT) {
                    rp_pico::hal::rom_data::reset_to_usb_boot(0, 0);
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
                    let end = io.read_end.min(d.len());
                    if io.read_off < end {
                        if let Ok(n) = cmd.write_data(&d[io.read_off..end]) {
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
                    let end = io.write_end.min(d.len());
                    if io.write_off < end {
                        if let Ok(n) = cmd.read_data(&mut d[io.write_off..end]) {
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

        // Compile-on-save: rebuild the VM after writes settle.
        if dirty && now.wrapping_sub(last_write_us) > 400_000 {
            dirty = false;
            pwm.channel_b.set_duty(0);
            let (nvm, banner) = make_vm();
            vm = nvm;
            outbox.push_str(&banner);
        }

        // Step the running program at a human-visible cadence so a breathe loop
        // is observable; apply the latest PWM duty and drain console output.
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
                if v.host().pwm_dirty {
                    let duty = v.host().pwm_duty;
                    pwm.channel_b.set_duty(duty);
                    v.host_mut().pwm_dirty = false;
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

        // Stream console output to the serial port.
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
