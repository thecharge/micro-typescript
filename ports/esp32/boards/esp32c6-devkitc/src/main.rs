//! ESP32-C6/C61 DevKitC-1 firmware — RISC-V RV32IMAC (no FPU), Class-A profile.
//!
//! Console + program I/O run over **UART0** (GPIO16 TX / GPIO17 RX), exposed on
//! the board's USB-to-UART (CP210x) port — esp-hal has no USB Serial/JTAG driver
//! for this silicon, and the UART path is the reliable one. The firmware compiles
//! a TypeScript program on-chip with `mtsc-resident`, runs it on the `mtsc-core`
//! interpreter (tagged repr — no FPU), and streams `console.log`/result over the
//! UART. TypeScript drives the on-board **WS2812 RGB LED** (GPIO8) via the
//! `neopixel(r, g, b)` built-in. Upload new source over the UART terminated by
//! Ctrl-D (0x04) to recompile + re-run. Flash/monitor with `espflash` over the
//! same UART port.

#![no_std]
#![no_main]

extern crate alloc;

use alloc::string::String;

use core::fmt::Write as _;

use esp_backtrace as _;

use esp_hal::clock::CpuClock;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::main;
use esp_hal::time::Instant;

use mtsc_core::vm::{Config, Host, Slice};
use mtsc_core::{halop, Vm};
use mtsc_value::{Tag, Tagged, ValueRepr};

esp_bootloader_esp_idf::esp_app_desc!();

/// CPU cycles per microsecond at the configured clock (see `CPU_CLOCK`).
const CPU_MHZ: u32 = 160;

/// The baked default program: prove the engine (`0.1 + 0.2`), then breathe the
/// on-board WS2812 through red → green → blue from TypeScript.
const DEFAULT_SRC: &str = "console.log(0.1 + 0.2);\nwhile (true) {\n  neopixel(40, 0, 0); delay(350);\n  neopixel(0, 40, 0); delay(350);\n  neopixel(0, 0, 40); delay(350);\n}\n";

// --- timing -------------------------------------------------------------------

/// The machine cycle counter (`mcycle`), running at the CPU clock.
#[inline(always)]
fn cycles() -> u32 {
    let c: u32;
    // SAFETY: reading the machine cycle CSR.
    unsafe { core::arch::asm!("csrr {0}, mcycle", out(reg) c) };
    c
}

#[inline(always)]
fn busy_cycles(from: u32, n: u32) {
    while cycles().wrapping_sub(from) < n {}
}

/// Milliseconds since boot from the system timer.
fn now_ms() -> u32 {
    Instant::now().duration_since_epoch().as_millis() as u32
}

// --- UART0 raw I/O (esp-println handles TX; we read RX from the FIFO) ----------

fn uart0() -> &'static esp32c61::uart0::RegisterBlock {
    // SAFETY: MMIO register block; single-threaded access.
    unsafe { &*esp32c61::UART0::ptr() }
}

/// Read one byte from UART0, or `None` if the RX FIFO is empty (non-blocking).
fn uart_read_byte() -> Option<u8> {
    let u = uart0();
    if u.status().read().rxfifo_cnt().bits() > 0 {
        Some(u.fifo().read().rxfifo_rd_byte().bits())
    } else {
        None
    }
}

// --- WS2812 on GPIO8 (cycle-timed bit-bang) -----------------------------------

const WS2812_PIN: u32 = 8;

fn gpio() -> &'static esp32c61::gpio::RegisterBlock {
    // SAFETY: MMIO register block.
    unsafe { &*esp32c61::GPIO::ptr() }
}

/// Send one 24-bit colour (already in GRB order, MSB first) to the WS2812.
fn ws2812_send_grb(grb: u32) {
    // WS2812 bit timing at CPU_MHZ; high time per bit + fixed bit period.
    let t0h = (CPU_MHZ * 35) / 100; // 0.35 µs
    let t1h = (CPU_MHZ * 70) / 100; // 0.70 µs
    let period = (CPU_MHZ * 125) / 100; // 1.25 µs
    let set = 1u32 << WS2812_PIN;
    // SAFETY: interrupts are masked in main; tight timed pin toggling.
    for i in (0..24).rev() {
        let high = if (grb >> i) & 1 != 0 { t1h } else { t0h };
        let t0 = cycles();
        gpio().out_w1ts().write(|w| unsafe { w.bits(set) });
        busy_cycles(t0, high);
        gpio().out_w1tc().write(|w| unsafe { w.bits(set) });
        busy_cycles(t0, period);
    }
}

/// `neopixel(r, g, b)` packed as 0xRRGGBB → drive the LED (WS2812 wants GRB).
fn ws2812_set(rgb: u32) {
    let r = (rgb >> 16) & 0xFF;
    let g = (rgb >> 8) & 0xFF;
    let b = rgb & 0xFF;
    let grb = (g << 16) | (r << 8) | b;
    ws2812_send_grb(grb);
    // Latch: hold low > 80 µs.
    let t0 = cycles();
    busy_cycles(t0, CPU_MHZ * 100);
}

// --- the on-device host -------------------------------------------------------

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
            halop::WS2812 => {
                ws2812_set(arg.as_number() as u32);
                Tagged::undefined()
            }
            // Radio is not in this (non-`radio`) firmware profile. Report a named
            // reason on the actions; queries return a "disconnected"/0 sentinel.
            halop::WIFI_CONNECT | halop::BLE_SEND_KEY => {
                self.out.push_str("radio: not available — build the firmware with --features radio\r\n");
                Tagged::undefined()
            }
            halop::WIFI_STATUS | halop::WIFI_IP => Tagged::from_number(0.0),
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
    fn hal_call_str(&mut self, op: u16, arg: &str) -> Tagged {
        // String radio ops: not in this profile. `bleKeyboard` is the action
        // that reports the named reason; the setters quietly no-op.
        match op {
            halop::BLE_HID_START => {
                let _ = arg;
                self.out.push_str("radio: not available — build the firmware with --features radio\r\n");
            }
            _ => { /* wifiSsid/wifiPassword/bleSendText: no-op without radio */ }
        }
        Tagged::undefined()
    }
}

/// Compile `src` on-chip and start a fresh VM. Returns the VM (or `None` on a
/// compile/start error) and a banner/error message to print over the UART.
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
    // Force-retain the ESP-IDF app descriptor (the `esp_app_desc!` macro emits it
    // without `#[used]`, so LTO/--gc-sections would otherwise drop it).
    core::hint::black_box(&ESP_APP_DESC);

    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CPU_CLOCK));
    esp_alloc::heap_allocator!(size: 96 * 1024);

    // Configure GPIO8 (WS2812 data) as a push-pull output via esp-hal (correct
    // IO-MUX + GPIO-matrix setup), then leak it so the pad stays configured;
    // the WS2812 bit-bang toggles it through the raw GPIO registers for speed.
    let led = Output::new(peripherals.GPIO8, Level::Low, OutputConfig::default());
    core::mem::forget(led);

    // Default (non-radio) firmware: pure polling, no interrupts. esp-hal init
    // leaves machine interrupts enabled and routes them into async machinery
    // that faults with no handler, so mask them. The `radio` profile NEEDS
    // interrupts + the esp-rtos scheduler, so it does not mask.
    // SAFETY: single-threaded, interrupt-free in the default build.
    #[cfg(not(feature = "radio"))]
    unsafe {
        core::arch::asm!("csrci mstatus, 0b1000");
    }

    // Radio profile: start the esp-rtos scheduler (TIMG0 + FROM_CPU0 software
    // interrupt) and bring up esp-radio — proves the C61 WiFi/BLE stack links;
    // the async WiFi/BLE tasks build on this next.
    #[cfg(feature = "radio")]
    {
        use esp_hal::interrupt::software::SoftwareInterruptControl;
        use esp_hal::timer::timg::TimerGroup;
        let timg0 = TimerGroup::new(peripherals.TIMG0);
        let sw = SoftwareInterruptControl::new(peripherals.SW_INTERRUPT);
        esp_rtos::start(timg0.timer0, sw.software_interrupt0);
        let (controller, interfaces) =
            esp_radio::wifi::new(peripherals.WIFI, Default::default()).unwrap();
        core::mem::forget((controller, interfaces));
    }

    ws2812_set(0); // start dark

    esp_println::println!("\r\nMTSC-1 ESP32-C61 ready (UART console). Send TS + Ctrl-D (0x04) to run.");

    let mut outbox = String::new();
    let mut src = String::new();

    let (mut vm, banner) = build_vm(DEFAULT_SRC);
    outbox.push_str(&banner);

    loop {
        // Drain UART input: accumulate source; Ctrl-D (0x04) compiles + runs it.
        while let Some(b) = uart_read_byte() {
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

        // Drain output to the UART via esp-println (uart backend).
        if !outbox.is_empty() {
            esp_println::print!("{}", outbox);
            outbox.clear();
        }
    }
}

const CPU_CLOCK: CpuClock = CpuClock::_160MHz;
