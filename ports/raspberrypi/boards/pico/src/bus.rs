//! I2C0/I2C1, SPI0/SPI1, and UART0/UART1 byte transfers on the RP2040, by bus
//! number, via registers (RP2040 datasheet). The peripheral blocks are driven
//! with raw volatile access (the same idiom as the STM32 sibling and `gpio.rs`)
//! so a bus and its pins can be picked at runtime — the typed `rp2040-hal`
//! drivers fix the pins at construction and cannot.
//!
//! Default pins (used until the script calls a `*Config` built-in):
//!   I2C0  SDA=GP4  SCL=GP5    I2C1  SDA=GP6  SCL=GP7    — 100 kHz
//!   SPI0  SCK=GP18 TX=GP19 RX=GP16   SPI1 SCK=GP10 TX=GP11 RX=GP12 — 1 MHz, mode 0
//!   UART0 TX=GP0  RX=GP1     UART1 TX=GP8  RX=GP9     — 115200 8N1
//!
//! Every wait on a status flag is **time-bounded** (`now_us` + a few ms): a
//! missing or stuck device makes the call return 0 and continue — the board
//! never hangs (rp2040-peripheral-hal task 6.5).
//!
//! NOTE: these register sequences follow the RP2040 datasheet / pico-sdk; they
//! are written here for on-silicon bring-up and cannot be exercised by a
//! host-side test (no real bus on the emulator).

use core::ptr::{read_volatile, write_volatile};

// --- peripheral base addresses (RP2040 datasheet §2.2) -----------------------
const RESETS_BASE: u32 = 0x4000_c000;
const IO_BANK0_BASE: u32 = 0x4001_4000;
const PADS_BANK0_BASE: u32 = 0x4001_c000;
const I2C_BASE: [u32; 2] = [0x4004_4000, 0x4004_8000];
const SPI_BASE: [u32; 2] = [0x4003_c000, 0x4004_0000];
const UART_BASE: [u32; 2] = [0x4003_4000, 0x4003_8000];
const TIMER_RAWL: u32 = 0x4005_4000 + 0x28;

/// Atomic register-alias offset for write-1-to-clear. RP2040 §2.1.2.
const ATOMIC_CLR: u32 = 0x3000;

/// RESETS reset-bit positions for the peripherals we bring up.
const RST_I2C0: u32 = 3;
const RST_SPI0: u32 = 16;
const RST_UART0: u32 = 22;

/// Both `clk_sys` and `clk_peri` are 125 MHz after `init_clocks_and_plls`.
const PERI_HZ: u32 = 125_000_000;

/// IO-bank function-select values (RP2040 §2.19.2).
const FUNC_SPI: u32 = 1;
const FUNC_UART: u32 = 2;
const FUNC_I2C: u32 = 3;

/// Per-bus pin/speed configuration, defaulting to the documented Pico pins.
#[derive(Clone, Copy)]
struct BusCfg {
    a: u8, // i2c sda / spi sck / uart tx
    b: u8, // i2c scl / spi tx  / uart rx
    c: u8, // spi rx (unused for i2c/uart)
    speed: u32,
    ready: bool,
}

static mut I2C_CFG: [BusCfg; 2] = [
    BusCfg { a: 4, b: 5, c: 0, speed: 100_000, ready: false },
    BusCfg { a: 6, b: 7, c: 0, speed: 100_000, ready: false },
];
static mut SPI_CFG: [BusCfg; 2] = [
    BusCfg { a: 18, b: 19, c: 16, speed: 1_000_000, ready: false },
    BusCfg { a: 10, b: 11, c: 12, speed: 1_000_000, ready: false },
];
static mut UART_CFG: [BusCfg; 2] = [
    BusCfg { a: 0, b: 1, c: 0, speed: 115_200, ready: false },
    BusCfg { a: 8, b: 9, c: 0, speed: 115_200, ready: false },
];

#[inline]
fn cfg(table: &'static mut [BusCfg; 2], bus: usize) -> &'static mut BusCfg {
    &mut table[bus]
}
// SAFETY wrappers: single-threaded firmware; no overlapping &mut held across yields.
#[inline]
fn i2c_cfg(bus: usize) -> &'static mut BusCfg {
    // SAFETY: single-threaded access to the static config table.
    unsafe { cfg(&mut *core::ptr::addr_of_mut!(I2C_CFG), bus) }
}
#[inline]
fn spi_cfg(bus: usize) -> &'static mut BusCfg {
    // SAFETY: single-threaded access to the static config table.
    unsafe { cfg(&mut *core::ptr::addr_of_mut!(SPI_CFG), bus) }
}
#[inline]
fn uart_cfg(bus: usize) -> &'static mut BusCfg {
    // SAFETY: single-threaded access to the static config table.
    unsafe { cfg(&mut *core::ptr::addr_of_mut!(UART_CFG), bus) }
}

#[inline]
fn now_us() -> u32 {
    // SAFETY: read-only access to the timer's raw low register.
    unsafe { read_volatile(TIMER_RAWL as *const u32) }
}
#[inline]
fn rd(addr: u32) -> u32 {
    // SAFETY: read one peripheral register.
    unsafe { read_volatile(addr as *const u32) }
}
#[inline]
fn wr(addr: u32, val: u32) {
    // SAFETY: write one peripheral register.
    unsafe { write_volatile(addr as *mut u32, val) }
}

/// Spin until `(rd(addr) & mask) == want_set?mask:0`, but never longer than 5 ms.
/// Returns `true` on the flag, `false` on timeout (so callers bail cleanly).
fn wait_mask(addr: u32, mask: u32, want_set: bool) -> bool {
    let start = now_us();
    loop {
        let bit = (rd(addr) & mask) != 0;
        if bit == want_set {
            return true;
        }
        if now_us().wrapping_sub(start) > 5_000 {
            return false;
        }
    }
}

/// Bring a peripheral out of reset (clear its RESETS bit, wait RESET_DONE).
fn unreset(bit: u32) {
    wr(RESETS_BASE + ATOMIC_CLR, 1 << bit); // RESET (clear → out of reset)
    let _ = wait_mask(RESETS_BASE + 0x8, 1 << bit, true); // RESET_DONE
}

/// Route a pin to a peripheral function and set up its pad (input enable; pulls
/// up for the open-drain I2C lines).
fn route_pin(pin: u8, func: u32, pullup: bool) {
    let ctrl = IO_BANK0_BASE + 0x004 + 8 * pin as u32; // GPIOx_CTRL
    wr(ctrl, func); // FUNCSEL = func (other ctrl fields 0)
    let pad = PADS_BANK0_BASE + 0x04 + 4 * pin as u32; // GPIO pad control
    let mut v = 1 << 6; // IE (input enable)
    v |= 1 << 1; // SCHMITT
    if pullup {
        v |= 1 << 3; // PUE
    }
    wr(pad, v);
}

// --- RP2040 GPIO function table (regular pattern, §2.19.2) --------------------
// I2C: SDA on even pins, SCL on odd; instance = (pin>>1)&1.
// SPI: role = pin%4 → 0 RX, 1 CSn, 2 SCK, 3 TX; instance = (pin>>3)&1.
// UART: role = pin%4 → 0 TX, 1 RX, 2 CTS, 3 RTS; instance = (((pin/4)+1)>>1)&1.

fn i2c_pin_ok(bus: usize, pin: u8, want_sda: bool) -> bool {
    pin <= 29 && ((pin >> 1) & 1) as usize == bus && pin.is_multiple_of(2) == want_sda
}
fn spi_pin_ok(bus: usize, pin: u8, role: u8) -> bool {
    pin <= 29 && ((pin >> 3) & 1) as usize == bus && pin % 4 == role
}
fn uart_pin_ok(bus: usize, pin: u8, role: u8) -> bool {
    pin <= 29 && ((((pin / 4) + 1) >> 1) & 1) as usize == bus && pin % 4 == role
}

// ============================ I2C (DW_apb_i2c) ===============================
// Register offsets within an I2C block.
const IC_CON: u32 = 0x00;
const IC_TAR: u32 = 0x04;
const IC_DATA_CMD: u32 = 0x10;
const IC_FS_SCL_HCNT: u32 = 0x1c;
const IC_FS_SCL_LCNT: u32 = 0x20;
const IC_CLR_TX_ABRT: u32 = 0x54;
const IC_ENABLE: u32 = 0x6c;
const IC_STATUS: u32 = 0x70;
const IC_SDA_HOLD: u32 = 0x7c;
const IC_RAW_INTR_STAT: u32 = 0x34;
const IC_FS_SPKLEN: u32 = 0xa0;

fn i2c_init(bus: usize) {
    let c = *i2c_cfg(bus);
    unreset(RST_I2C0 + bus as u32);
    route_pin(c.a, FUNC_I2C, true); // SDA, open-drain → pull-up
    route_pin(c.b, FUNC_I2C, true); // SCL
    let base = I2C_BASE[bus];

    wr(base + IC_ENABLE, 0);
    // Master, slave disabled, restart enabled, speed=fast, TX_EMPTY_CTRL.
    wr(base + IC_CON, (1 << 0) | (2 << 1) | (1 << 5) | (1 << 6) | (1 << 8));

    // Baud (pico-sdk i2c_set_baudrate): split the period 3:2 low:high.
    let baud = c.speed.max(1);
    let period = (PERI_HZ + baud / 2) / baud;
    let lcnt = period * 3 / 5;
    let hcnt = period - lcnt;
    wr(base + IC_FS_SCL_HCNT, hcnt);
    wr(base + IC_FS_SCL_LCNT, lcnt);
    wr(base + IC_FS_SPKLEN, if lcnt < 16 { 1 } else { lcnt / 16 });
    let sda_hold = if baud < 1_000_000 {
        (PERI_HZ * 3) / 10_000_000 + 1
    } else {
        (PERI_HZ * 3) / 25_000_000 + 1
    };
    wr(base + IC_SDA_HOLD, sda_hold & 0xffff);

    wr(base + IC_ENABLE, 1);
    i2c_cfg(bus).ready = true;
}

fn i2c_ensure(bus: usize) {
    if !i2c_cfg(bus).ready {
        i2c_init(bus);
    }
}

fn i2c_set_target(base: u32, bus: usize, addr7: u8) {
    wr(base + IC_ENABLE, 0); // TAR is writable only while disabled
    wr(base + IC_TAR, (addr7 as u32) & 0x7f);
    wr(base + IC_ENABLE, 1);
    let _ = bus;
}

/// Write one byte to a 7-bit address (single byte + STOP). Aborts cleanly.
pub fn i2c_write(bus: usize, addr7: u8, byte: u8) {
    if bus > 1 {
        return;
    }
    i2c_ensure(bus);
    let base = I2C_BASE[bus];
    i2c_set_target(base, bus, addr7);
    let _ = rd(base + IC_CLR_TX_ABRT); // clear any stale abort
    if !wait_mask(base + IC_STATUS, 1 << 1, true) {
        return; // TFNF: tx FIFO never had room
    }
    wr(base + IC_DATA_CMD, byte as u32 | (1 << 9)); // DAT + STOP
                                                    // Wait for the FIFO to drain or an abort, bounded.
    let start = now_us();
    loop {
        if rd(base + IC_RAW_INTR_STAT) & (1 << 6) != 0 {
            let _ = rd(base + IC_CLR_TX_ABRT); // TX_ABRT → clear, give up
            return;
        }
        if rd(base + IC_STATUS) & (1 << 2) != 0 {
            return; // TFE: transmit FIFO empty (sent)
        }
        if now_us().wrapping_sub(start) > 5_000 {
            return;
        }
    }
}

/// Read one byte from a 7-bit address (single byte + STOP). 0 on error.
pub fn i2c_read(bus: usize, addr7: u8) -> u8 {
    if bus > 1 {
        return 0;
    }
    i2c_ensure(bus);
    let base = I2C_BASE[bus];
    i2c_set_target(base, bus, addr7);
    let _ = rd(base + IC_CLR_TX_ABRT);
    if !wait_mask(base + IC_STATUS, 1 << 1, true) {
        return 0; // TFNF
    }
    wr(base + IC_DATA_CMD, (1 << 8) | (1 << 9)); // CMD=read + STOP
    let start = now_us();
    loop {
        if rd(base + IC_RAW_INTR_STAT) & (1 << 6) != 0 {
            let _ = rd(base + IC_CLR_TX_ABRT);
            return 0; // aborted (no device)
        }
        if rd(base + IC_STATUS) & (1 << 3) != 0 {
            return (rd(base + IC_DATA_CMD) & 0xff) as u8; // RFNE: byte ready
        }
        if now_us().wrapping_sub(start) > 5_000 {
            return 0;
        }
    }
}

// ============================ SPI (PL022 / SSP) ==============================
const SSPCR0: u32 = 0x00;
const SSPCR1: u32 = 0x04;
const SSPDR: u32 = 0x08;
const SSPSR: u32 = 0x0c;
const SSPCPSR: u32 = 0x10;

fn spi_init(bus: usize) {
    let c = *spi_cfg(bus);
    unreset(RST_SPI0 + bus as u32);
    route_pin(c.a, FUNC_SPI, false); // SCK
    route_pin(c.b, FUNC_SPI, false); // TX (MOSI)
    route_pin(c.c, FUNC_SPI, false); // RX (MISO)
    let base = SPI_BASE[bus];

    // Baud (pico-sdk spi_set_baudrate): clk = PERI / (cpsr * (1 + scr)).
    let baud = c.speed.max(1);
    let mut prescale: u32 = 2;
    while prescale <= 254 {
        if PERI_HZ < (prescale + 2) * 256 * baud {
            break;
        }
        prescale += 2;
    }
    let mut postdiv: u32 = 256;
    while postdiv > 1 {
        if PERI_HZ / (prescale * (postdiv - 1)) > baud {
            break;
        }
        postdiv -= 1;
    }
    wr(base + SSPCPSR, prescale);
    // CR0: DSS=8-bit (0b0111), motorola SPI mode 0 (SPO=0,SPH=0), SCR=postdiv-1.
    wr(base + SSPCR0, 0x7 | ((postdiv - 1) << 8));
    wr(base + SSPCR1, 1 << 1); // SSE (enable), master (MS=0)
    spi_cfg(bus).ready = true;
}

fn spi_ensure(bus: usize) {
    if !spi_cfg(bus).ready {
        spi_init(bus);
    }
}

/// Full-duplex one byte; returns the received byte (0 on timeout).
pub fn spi_transfer(bus: usize, byte: u8) -> u8 {
    if bus > 1 {
        return 0;
    }
    spi_ensure(bus);
    let base = SPI_BASE[bus];
    if !wait_mask(base + SSPSR, 1 << 1, true) {
        return 0; // TNF: tx FIFO not full
    }
    wr(base + SSPDR, byte as u32);
    if !wait_mask(base + SSPSR, 1 << 2, true) {
        return 0; // RNE: rx FIFO not empty
    }
    (rd(base + SSPDR) & 0xff) as u8
}

// ============================ UART (PL011) ===================================
const UARTDR: u32 = 0x00;
const UARTFR: u32 = 0x18;
const UARTIBRD: u32 = 0x24;
const UARTFBRD: u32 = 0x28;
const UARTLCR_H: u32 = 0x2c;
const UARTCR: u32 = 0x30;

fn uart_init(bus: usize) {
    let c = *uart_cfg(bus);
    unreset(RST_UART0 + bus as u32);
    route_pin(c.a, FUNC_UART, false); // TX
    route_pin(c.b, FUNC_UART, false); // RX
    let base = UART_BASE[bus];

    // Baud divisor = PERI / (16 * baud), split into 16.6 fixed point.
    let baud = c.speed.max(1);
    let div64 = (8 * PERI_HZ / baud).div_ceil(2); // = round(PERI*64/(16*baud))
    let ibrd = div64 >> 6;
    let fbrd = div64 & 0x3f;
    wr(base + UARTCR, 0); // disable while configuring
    wr(base + UARTIBRD, ibrd);
    wr(base + UARTFBRD, fbrd);
    wr(base + UARTLCR_H, (0b11 << 5) | (1 << 4)); // 8 bits, FIFOs enabled
    wr(base + UARTCR, (1 << 0) | (1 << 8) | (1 << 9)); // UARTEN | TXE | RXE
    uart_cfg(bus).ready = true;
}

fn uart_ensure(bus: usize) {
    if !uart_cfg(bus).ready {
        uart_init(bus);
    }
}

/// Transmit one byte (blocking on FIFO space, bounded).
pub fn uart_write(bus: usize, byte: u8) {
    if bus > 1 {
        return;
    }
    uart_ensure(bus);
    let base = UART_BASE[bus];
    if !wait_mask(base + UARTFR, 1 << 5, false) {
        return; // TXFF clear: room in the tx FIFO
    }
    wr(base + UARTDR, byte as u32);
}

// ============================ config built-ins ===============================
// Each returns true if applied, false if a chosen pin can't carry the function
// (then the previous/default config is kept).

pub fn i2c_config(bus: usize, sda: u8, scl: u8, freq: u32) -> bool {
    if bus > 1 || !i2c_pin_ok(bus, sda, true) || !i2c_pin_ok(bus, scl, false) {
        return false;
    }
    *i2c_cfg(bus) = BusCfg { a: sda, b: scl, c: 0, speed: freq, ready: false };
    i2c_init(bus);
    true
}

pub fn spi_config(bus: usize, sck: u8, tx: u8, rx: u8, freq: u32) -> bool {
    // role: 2 SCK, 3 TX(MOSI), 0 RX(MISO).
    if bus > 1 || !spi_pin_ok(bus, sck, 2) || !spi_pin_ok(bus, tx, 3) || !spi_pin_ok(bus, rx, 0) {
        return false;
    }
    *spi_cfg(bus) = BusCfg { a: sck, b: tx, c: rx, speed: freq, ready: false };
    spi_init(bus);
    true
}

pub fn uart_config(bus: usize, tx: u8, rx: u8, baud: u32) -> bool {
    // role: 0 TX, 1 RX.
    if bus > 1 || !uart_pin_ok(bus, tx, 0) || !uart_pin_ok(bus, rx, 1) {
        return false;
    }
    *uart_cfg(bus) = BusCfg { a: tx, b: rx, c: 0, speed: baud, ready: false };
    uart_init(bus);
    true
}
