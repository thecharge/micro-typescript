//! Radio profile (`--features radio`): WiFi SoftAP whose **webpage is a
//! TypeScript program running on the MTSC VM**, not hardcoded Rust.
//!
//! The firmware is only plumbing: it starts the open AP `MTSC-C61` + a DHCP
//! server + an HTTP server, and runs the `mtsc-core` interpreter. A baked
//! TypeScript program (`PROGRAM`) builds the page HTML with `httpServe(html)`,
//! reads the request's `?rgb=` value with `httpParam()`, and drives the WS2812
//! with `neopixel(r,g,b)`. Connect to `MTSC-C61` and open `http://192.168.2.1/`.

use core::cell::RefCell;
use core::net::Ipv4Addr;
use core::str::FromStr;
use core::sync::atomic::{AtomicI32, Ordering};

use alloc::string::String;

use critical_section::Mutex;
use embassy_executor::Spawner;
use embassy_net::tcp::TcpSocket;
use embassy_net::{IpListenEndpoint, Ipv4Cidr, Runner, Stack, StackResources, StaticConfigV4};
use embassy_time::{Duration, Instant, Timer};
use esp_hal::clock::CpuClock;
use esp_hal::gpio::{Level, Output, OutputConfig};
use esp_hal::interrupt::software::SoftwareInterruptControl;
use esp_hal::rng::Rng;
use esp_hal::timer::timg::TimerGroup;
use esp_println::println;
use esp_radio::wifi::ap::AccessPointConfig;
use esp_radio::wifi::{Config, ControllerConfig, Interface};

use mtsc_core::vm::{Config as VmConfig, Host, Slice};
use mtsc_core::{halop, Vm};
use mtsc_value::{Tag, Tagged, ValueRepr};

macro_rules! mk_static {
    ($t:ty, $val:expr) => {{
        static CELL: static_cell::StaticCell<$t> = static_cell::StaticCell::new();
        CELL.uninit().write(($val))
    }};
}

const GW_IP: &str = "192.168.2.1";
const AP_SSID: &str = "MTSC-C61";
const WS_PIN: u32 = 8;
const CPU_MHZ: u32 = 160;

/// The TypeScript program that defines the page and drives the LED. The firmware
/// runs this on the VM; `httpServe`/`httpParam`/`neopixel` are HAL built-ins.
/// The radio page IS this TypeScript program, run on the MTSC VM (see the file).
const PROGRAM: &str = include_str!("radio_prog.ts");

/// `?rgb=` from the last request (0xRRGGBB), or -1 (consumed by `httpParam`).
static RGB_PARAM: AtomicI32 = AtomicI32::new(-1);
/// The HTML body the TypeScript program last set via `httpServe`. Shared between
/// the (sync) VM and the (async) HTTP task; every `critical_section` access is a
/// pointer-only `Option` swap — NEVER alloc/copy with interrupts off, or
/// esp-radio asserts and resets the chip.
static PAGE: Mutex<RefCell<Option<String>>> = Mutex::new(RefCell::new(None));

// --- WS2812 on GPIO8 (cycle-timed bit-bang in a critical section) -------------

#[inline(always)]
fn mcycle() -> u32 {
    let c: u32;
    // SAFETY: reading the machine cycle CSR.
    unsafe { core::arch::asm!("csrr {0}, mcycle", out(reg) c) };
    c
}

fn ws2812_set(rgb: u32) {
    let (r, g, b) = ((rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF);
    let grb = (g << 16) | (r << 8) | b;
    let set = 1u32 << WS_PIN;
    let (t0h, t1h, period) =
        ((CPU_MHZ * 35) / 100, (CPU_MHZ * 70) / 100, (CPU_MHZ * 125) / 100);
    // SAFETY: MMIO GPIO toggling. Interrupts are NOT masked here: esp-radio/WiFi
    // asserts (and resets the chip) if interrupt latency is too high, so we never
    // disable interrupts. A WiFi IRQ may occasionally glitch one frame; we send
    // the frame twice so the WS2812 latches a clean one in the common case.
    let gpio = unsafe { &*esp32c61::GPIO::ptr() };
    for _ in 0..2 {
        for i in (0..24).rev() {
            let high = if (grb >> i) & 1 != 0 { t1h } else { t0h };
            let t = mcycle();
            gpio.out_w1ts().write(|w| unsafe { w.bits(set) });
            while mcycle().wrapping_sub(t) < high {}
            gpio.out_w1tc().write(|w| unsafe { w.bits(set) });
            while mcycle().wrapping_sub(t) < period {}
        }
        let t = mcycle();
        while mcycle().wrapping_sub(t) < CPU_MHZ * 100 {} // >80us latch between frames
    }
}

fn parse_rgb(req: &str) -> Option<u32> {
    let s = &req[req.find("rgb=")? + 4..];
    let hex: String = s.chars().take_while(|c| c.is_ascii_hexdigit()).take(6).collect();
    u32::from_str_radix(&hex, 16).ok()
}

// --- the on-device host: bridges the HAL ops to the radio plumbing ------------

struct RadioHal;
impl Host<Tagged> for RadioHal {
    fn hal_call(&mut self, op: u16, arg: Tagged) -> Tagged {
        match op {
            halop::CONSOLE_LOG => {
                if arg.tag() == Tag::Number {
                    println!("{}", arg.as_number());
                }
                Tagged::undefined()
            }
            halop::WS2812 => {
                ws2812_set(arg.as_number() as u32);
                Tagged::undefined()
            }
            halop::HTTP_PARAM => {
                Tagged::from_number(RGB_PARAM.swap(-1, Ordering::Relaxed) as f64)
            }
            halop::NOW => Tagged::from_number(Instant::now().as_millis() as f64),
            // delay() must not busy-wait here (it would block the executor); the
            // main loop yields cooperatively instead.
            halop::DELAY => Tagged::undefined(),
            _ => Tagged::undefined(),
        }
    }
    fn hal_call_str(&mut self, op: u16, arg: &str) -> Tagged {
        if op == halop::HTTP_SERVE {
            // Allocate the new page OUTSIDE the critical section; only swap the
            // pointer with interrupts off; drop the old one outside too.
            let new = String::from(arg);
            let old = critical_section::with(|cs| PAGE.borrow(cs).borrow_mut().replace(new));
            drop(old);
        }
        Tagged::undefined()
    }
    fn console_str(&mut self, s: &str) {
        println!("{}", s);
    }
}

#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    core::hint::black_box(&crate::ESP_APP_DESC);

    let peripherals = esp_hal::init(esp_hal::Config::default().with_cpu_clock(CpuClock::max()));
    // WiFi consumes a large chunk of heap; use the reclaimed bootloader RAM plus
    // a generous main heap so the VM + the TypeScript-built page fit.
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 64 * 1024);
    esp_alloc::heap_allocator!(size: 64 * 1024);

    let led = Output::new(peripherals.GPIO8, Level::Low, OutputConfig::default());
    core::mem::forget(led);
    ws2812_set(0x000010); // dim blue until the program drives it

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    let sw_int = SoftwareInterruptControl::new(peripherals.SW_INTERRUPT);
    esp_rtos::start(timg0.timer0, sw_int.software_interrupt0);

    println!("\r\nMTSC-1 ESP32-C61 (radio): SoftAP `{AP_SSID}`, page served by TypeScript.");

    let (mut controller, interfaces) =
        esp_radio::wifi::new(peripherals.WIFI, ControllerConfig::default()).unwrap();
    controller
        .set_config(&Config::AccessPoint(AccessPointConfig::default().with_ssid(AP_SSID)))
        .unwrap();
    core::mem::forget(controller);
    let device = interfaces.access_point;

    let gw = Ipv4Addr::from_str(GW_IP).unwrap();
    let net_config = embassy_net::Config::ipv4_static(StaticConfigV4 {
        address: Ipv4Cidr::new(gw, 24),
        gateway: Some(gw),
        dns_servers: Default::default(),
    });
    let rng = Rng::new();
    let seed = (rng.random() as u64) << 32 | rng.random() as u64;
    let (stack, runner) = embassy_net::new(
        device,
        net_config,
        mk_static!(StackResources<3>, StackResources::<3>::new()),
        seed,
    );

    spawner.spawn(net_task(runner).unwrap());
    spawner.spawn(run_dhcp(stack, GW_IP).unwrap());
    spawner.spawn(http_server(stack).unwrap());

    stack.wait_config_up().await;
    println!("Connect to WiFi `{AP_SSID}`, then open http://{GW_IP}/");

    // Run the TypeScript program on the VM, stepping in batches and yielding so
    // the network/HTTP tasks run.
    let module = match mtsc_resident::compile(PROGRAM) {
        Ok(m) => m,
        Err(e) => {
            println!("compile error: {e}");
            loop {
                Timer::after(Duration::from_secs(1)).await;
            }
        }
    };
    let cfg = VmConfig { gas_budget: 64, max_frames: 64, handle_capacity: 1024 };
    let mut vm = Vm::new(module, RadioHal, cfg).unwrap();
    vm.start(0).unwrap();
    loop {
        for _ in 0..24 {
            match vm.run_slice() {
                Slice::Trap(t) => {
                    println!("trap: {t:?}");
                    Timer::after(Duration::from_secs(1)).await;
                }
                Slice::Done(_) => {}
                _ => {}
            }
        }
        Timer::after(Duration::from_micros(300)).await;
    }
}

#[embassy_executor::task]
async fn http_server(stack: Stack<'static>) {
    let mut rx = [0u8; 1536];
    let mut tx = [0u8; 1536];
    loop {
        let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
        socket.set_timeout(Some(Duration::from_secs(10)));
        if socket.accept(IpListenEndpoint { addr: None, port: 80 }).await.is_err() {
            continue;
        }
        let mut req = [0u8; 512];
        let mut n = 0;
        loop {
            if n == req.len() {
                break;
            }
            match socket.read(&mut req[n..]).await {
                Ok(0) => break,
                Ok(len) => {
                    n += len;
                    if core::str::from_utf8(&req[..n]).unwrap_or("").contains("\r\n\r\n") {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        use embedded_io_async::Write;
        if let Some(rgb) = parse_rgb(core::str::from_utf8(&req[..n]).unwrap_or("")) {
            // A command (the page sends it via fetch()): set the param for the TS
            // program and reply tiny — no full page, no reload, no heap churn.
            RGB_PARAM.store(rgb as i32, Ordering::Relaxed);
            let _ = socket
                .write_all(b"HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nok")
                .await;
        } else {
            // Root load: serve the page the TypeScript program built. Take it out
            // by pointer swap (interrupts off only for the swap), write headers +
            // body separately (no alloc under the lock), then put it back.
            let page = critical_section::with(|cs| PAGE.borrow(cs).borrow_mut().take());
            let _ = socket
                .write_all(b"HTTP/1.0 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n")
                .await;
            if let Some(body) = page {
                let _ = socket.write_all(body.as_bytes()).await;
                let stale = critical_section::with(|cs| {
                    let mut slot = PAGE.borrow(cs).borrow_mut();
                    if slot.is_none() {
                        *slot = Some(body);
                        None
                    } else {
                        Some(body) // VM produced a newer page; drop ours (outside CS)
                    }
                });
                drop(stale);
            } else {
                let _ = socket.write_all(b"<html><body>starting TypeScript...</body></html>").await;
            }
        }
        let _ = socket.flush().await;
        Timer::after(Duration::from_millis(100)).await;
        socket.close();
        Timer::after(Duration::from_millis(100)).await;
        socket.abort();
    }
}

#[embassy_executor::task]
async fn run_dhcp(stack: Stack<'static>, gw_ip: &'static str) {
    use core::net::SocketAddrV4;

    use edge_dhcp::io::{self, DEFAULT_SERVER_PORT};
    use edge_dhcp::server::{Server, ServerOptions};
    use edge_nal::UdpBind;
    use edge_nal_embassy::{Udp, UdpBuffers};

    let ip = Ipv4Addr::from_str(gw_ip).unwrap();
    let mut buf = [0u8; 1500];
    let mut gw_buf = [Ipv4Addr::UNSPECIFIED];
    let buffers = UdpBuffers::<3, 1024, 1024, 10>::new();
    let unbound = Udp::new(stack, &buffers);
    let mut sock = unbound
        .bind(core::net::SocketAddr::V4(SocketAddrV4::new(
            Ipv4Addr::UNSPECIFIED,
            DEFAULT_SERVER_PORT,
        )))
        .await
        .unwrap();
    loop {
        let _ = io::server::run(
            &mut Server::<_, 64>::new_with_et(ip),
            &ServerOptions::new(ip, Some(&mut gw_buf)),
            &mut sock,
            &mut buf,
        )
        .await;
        Timer::after(Duration::from_millis(500)).await;
    }
}

#[embassy_executor::task]
async fn net_task(mut runner: Runner<'static, Interface<'static>>) {
    runner.run().await
}
