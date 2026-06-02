//! ESP32-C6 DevKitC firmware — RISC-V RV32IMAC (no FPU), Class-A profile.
//!
//! Enumerates over the C6's native USB Serial/JTAG as a CDC console (the C6 has
//! no USB-OTG, so there is no mass-storage drive). It compiles a TypeScript
//! program on-chip with `mtsc-resident`, runs it on the `mtsc-core` interpreter
//! with the **tagged** value representation, and streams `console.log`/result
//! over the CDC. Because there is no editable drive, the host can upload new TS
//! source over the CDC terminated by `Ctrl-D` (0x04); the firmware recompiles
//! and re-runs it. Flash/monitor with `espflash` over the same USB Serial/JTAG.

#![no_std]
#![no_main]

extern crate alloc;

use alloc::string::String;

use core::fmt::Write as _;

use esp_backtrace as _;

use esp_hal::main;
use esp_hal::time::Instant;

use mtsc_core::vm::{Config, Host, Slice};
use mtsc_core::{halop, Vm};
use mtsc_value::{Tag, Tagged, ValueRepr};

// --- USB Serial/JTAG via raw PAC registers (no esp-hal C61 driver yet) ---------
// The ROM leaves the peripheral clocked (it is the flashing console), so EP1
// FIFO access works without further init. Mirrors esp-hal's driver logic.

fn usb() -> &'static esp32c61::usb_device::RegisterBlock {
    // SAFETY: MMIO register block; single-threaded access from the main loop.
    unsafe { &*esp32c61::USB_DEVICE::ptr() }
}

/// Read one byte from the CDC, or `None` if the RX FIFO is empty (non-blocking).
fn usb_read_byte() -> Option<u8> {
    let r = usb();
    if r.ep1_conf().read().serial_out_ep_data_avail().bit_is_set() {
        Some(r.ep1().read().rdwr_byte().bits())
    } else {
        None
    }
}

// ESP-IDF bootloader app descriptor (required so the 2nd-stage bootloader / the
// espflash image header recognise the app).
esp_bootloader_esp_idf::esp_app_desc!();

/// The baked default program: prints a banner, the canonical `0.1 + 0.2`
/// (proving IEEE-754 equivalence on RISC-V), and a small loop sum.
const DEFAULT_SRC: &str = "console.log(0.1 + 0.2);\nlet s = 0;\nlet i = 0;\nwhile (i < 10) { s = s + i; i = i + 1; }\nconsole.log(s);\ns;\n";

/// Milliseconds since boot from the system timer.
fn now_ms() -> u32 {
    Instant::now().duration_since_epoch().as_millis() as u32
}

/// On-device host: buffers console output for draining to the CDC.
struct EspHal {
    out: String,
}
impl EspHal {
    fn new() -> Self {
        EspHal { out: String::new() }
    }
}

impl Host<Tagged> for EspHal {
    fn hal_call(&mut self, op: u16, arg: Tagged) -> Tagged {
        match op {
            halop::CONSOLE_LOG => {
                match arg.tag() {
                    Tag::Number => {
                        let _ = writeln!(self.out, "{}\r", arg.as_number());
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
            halop::NOW => Tagged::from_number(now_ms() as f64),
            halop::DELAY => {
                let ms = arg.as_number() as u32;
                let start = now_ms();
                while now_ms().wrapping_sub(start) < ms {}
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

/// Compile `src` on-chip and start a fresh VM. Returns the VM (or `None` on a
/// compile/start error) and a banner/error message to print over the CDC.
fn build_vm(src: &str) -> (Option<Vm<Tagged, EspHal>>, String) {
    match mtsc_resident::compile(src) {
        Ok(module) => {
            let cfg = Config { gas_budget: 64, max_frames: 64, handle_capacity: 1024 };
            match Vm::new(module, EspHal::new(), cfg) {
                Ok(mut vm) => match vm.start(0) {
                    Ok(()) => (Some(vm), String::from("\r\n---- running ----\r\n")),
                    Err(t) => (None, trap_msg(t)),
                },
                Err(t) => (None, trap_msg(t)),
            }
        }
        Err(e) => {
            let mut m = String::new();
            let _ = write!(m, "\r\ncompile error: {e}\r\n");
            (None, m)
        }
    }
}

fn trap_msg(t: mtsc_core::Trap) -> String {
    let mut m = String::new();
    let _ = write!(m, "trap: {t:?}\r\n");
    m
}

#[main]
fn main() -> ! {
    // Force-retain the ESP-IDF app descriptor (the `esp_app_desc!` macro emits
    // it without `#[used]`, so LTO/--gc-sections would otherwise drop it and
    // espflash rejects the image).
    core::hint::black_box(&ESP_APP_DESC);

    let _peripherals = esp_hal::init(esp_hal::Config::default());
    esp_alloc::heap_allocator!(size: 96 * 1024);

    // This firmware is a pure polling loop — it needs no interrupts. esp-hal's
    // init leaves machine interrupts enabled and routes them into its async
    // machinery; an unhandled peripheral IRQ then faults (observed crash in
    // AtomicWaker::wake). Globally mask machine interrupts (clear mstatus.MIE).
    // SAFETY: disabling interrupts on a single-threaded, interrupt-free firmware.
    unsafe {
        core::arch::asm!("csrci mstatus, 0b1000");
    }

    // esp-hal has no C61 USB Serial/JTAG driver, so nothing keeps the peripheral
    // clock on after init (which would otherwise gate it off, killing the ROM's
    // USB CDC link). Re-enable the clock here WITHOUT resetting the peripheral
    // (esp-hal warns a reset breaks the live USB-JTAG connection).
    {
        // SAFETY: one-time PCR write enabling the USB_DEVICE clock.
        let pcr = unsafe { &*esp32c61::PCR::ptr() };
        pcr.usb_device_conf()
            .modify(|_, w| w.usb_device_clk_en().set_bit().usb_device_rst_en().clear_bit());
    }

    // Disable + clear every USB_DEVICE interrupt. The ROM leaves some enabled;
    // since we don't create esp-hal's driver (it has none for the C61), an
    // unhandled USB IRQ would fire into esp-hal's async waker and fault
    // (observed: crash in AtomicWaker::wake). esp-hal's own `new()` does this.
    {
        let r = usb();
        // SAFETY: masking + clearing the interrupt-enable/clear registers.
        r.int_ena().write(|w| unsafe { w.bits(0) });
        r.int_clr().write(|w| unsafe { w.bits(u32::MAX) });
    }

    esp_println::println!("\r\nMTSC-1 ESP32-C61 ready. Send TS then Ctrl-D (0x04) to run.");

    let mut outbox = String::new();
    let mut src = String::new();

    let (mut vm, banner) = build_vm(DEFAULT_SRC);
    outbox.push_str(&banner);

    let mut hb: u32 = 0;
    loop {
        // Liveness heartbeat (diagnostic): prints continuously so a host that
        // attaches at any time can confirm the firmware is alive + output works.
        hb = hb.wrapping_add(1);
        if hb % 400_000 == 0 {
            esp_println::println!("hb {}", hb / 400_000);
        }

        // Drain CDC input (non-blocking): accumulate source; Ctrl-D (0x04)
        // compiles + runs it.
        while let Some(b) = usb_read_byte() {
            if b == 0x04 {
                let (nvm, banner) = build_vm(&src);
                vm = nvm;
                outbox.push_str(&banner);
                src.clear();
            } else if b != b'\r' {
                src.push(b as char);
            }
        }

        // Step the VM in one bounded slice, harvesting output.
        if let Some(v) = vm.as_mut() {
            match v.run_slice() {
                Slice::Done(val) => {
                    if val.tag() == Tag::Number {
                        let _ = writeln!(v.host_mut().out, "=> {}\r", val.as_number());
                    }
                    let s = core::mem::take(&mut v.host_mut().out);
                    outbox.push_str(&s);
                    vm = None;
                }
                Slice::Trap(t) => {
                    let _ = writeln!(v.host_mut().out, "trap: {t:?}\r");
                    let s = core::mem::take(&mut v.host_mut().out);
                    outbox.push_str(&s);
                    vm = None;
                }
                _ => {
                    if !v.host().out.is_empty() {
                        let s = core::mem::take(&mut v.host_mut().out);
                        outbox.push_str(&s);
                    }
                }
            }
        }

        // Drain output to the CDC via esp-println (jtag-serial backend).
        if !outbox.is_empty() {
            esp_println::print!("{}", outbox);
            outbox.clear();
        }
    }
}
