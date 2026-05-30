//! I2C1 / SPI1 / USART1 byte transfers on the default Black-Pill pins, via
//! registers (RM0383). Standard blocking sequences. Each bus is brought up the
//! first time it is used.
//!
//!   USART1  PA9 (TX)  / PA10 (RX)  — 115200 8N1
//!   SPI1    PA5 (SCK) / PA6 (MISO) / PA7 (MOSI) — master, mode 0
//!   I2C1    PB6 (SCL) / PB7 (SDA)  — 100 kHz standard mode
//!
//! NOTE: these standard register sequences are written from the reference
//! manual; they are exercised on first silicon at bring-up (no host-side test
//! can cover a real bus).

use core::ptr::{read_volatile, write_volatile};

const RCC_AHB1ENR: u32 = 0x4002_3800 + 0x30;
const RCC_APB1ENR: u32 = 0x4002_3800 + 0x40;
const RCC_APB2ENR: u32 = 0x4002_3800 + 0x44;

const GPIOA_BASE: u32 = 0x4002_0000;
const GPIOB_BASE: u32 = 0x4002_0400;

const USART1_BASE: u32 = 0x4001_1000;
const SPI1_BASE: u32 = 0x4001_3000;
const I2C1_BASE: u32 = 0x4000_5400;

const PCLK2_HZ: u32 = 96_000_000; // APB2: USART1, SPI1
const PCLK1_HZ: u32 = 48_000_000; // APB1: I2C1

static mut UART_READY: bool = false;
static mut SPI_READY: bool = false;
static mut I2C_READY: bool = false;

fn rmw(addr: u32, clear: u32, set: u32) {
    // SAFETY: read-modify-write of one peripheral register; single-threaded.
    unsafe {
        let p = addr as *mut u32;
        write_volatile(p, (read_volatile(p) & !clear) | set);
    }
}

/// Set a GPIO pin to alternate-function `af` (2-bit MODER=10, 4-bit AFR nibble).
fn set_af(base: u32, pin: u8, af: u32, open_drain: bool) {
    let sh2 = (pin as u32) * 2;
    rmw(base + 0x00, 0b11 << sh2, 0b10 << sh2); // MODER → alternate
    if open_drain {
        rmw(base + 0x04, 0, 1 << pin); // OTYPER → open-drain
    }
    // OSPEEDR high speed.
    rmw(base + 0x08, 0b11 << sh2, 0b11 << sh2);
    let afr = base + if pin < 8 { 0x20 } else { 0x24 };
    let sh4 = ((pin as u32) % 8) * 4;
    rmw(afr, 0xF << sh4, af << sh4);
}

// --- USART1 (AF7) -------------------------------------------------------------

fn uart_init() {
    // SAFETY: one-time clock + pin + USART config.
    unsafe {
        if UART_READY {
            return;
        }
        rmw(RCC_AHB1ENR, 0, 1); // GPIOAEN
        rmw(RCC_APB2ENR, 0, 1 << 4); // USART1EN
        set_af(GPIOA_BASE, 9, 7, false); // PA9 TX
        set_af(GPIOA_BASE, 10, 7, false); // PA10 RX
                                          // BRR = PCLK2 / baud (oversampling by 16).
        write_volatile((USART1_BASE + 0x08) as *mut u32, PCLK2_HZ / 115_200);
        // CR1: UE | TE | RE.
        write_volatile((USART1_BASE + 0x0C) as *mut u32, (1 << 13) | (1 << 3) | (1 << 2));
        UART_READY = true;
    }
}

/// Write one byte to USART1 (blocking on TXE).
pub fn uart_write(byte: u8) {
    uart_init();
    // SAFETY: poll SR.TXE then write DR.
    unsafe {
        while read_volatile((USART1_BASE + 0x00) as *const u32) & (1 << 7) == 0 {}
        write_volatile((USART1_BASE + 0x04) as *mut u32, byte as u32);
    }
}

// --- SPI1 (AF5) ---------------------------------------------------------------

fn spi_init() {
    // SAFETY: one-time clock + pin + SPI config.
    unsafe {
        if SPI_READY {
            return;
        }
        rmw(RCC_AHB1ENR, 0, 1); // GPIOAEN
        rmw(RCC_APB2ENR, 0, 1 << 12); // SPI1EN
        set_af(GPIOA_BASE, 5, 5, false); // SCK
        set_af(GPIOA_BASE, 6, 5, false); // MISO
        set_af(GPIOA_BASE, 7, 5, false); // MOSI
                                         // CR1: MSTR | BR=fPCLK/64 (0b101<<3) | SSM | SSI | SPE. Mode 0.
        let cr1 = (1 << 2) | (0b101 << 3) | (1 << 9) | (1 << 8) | (1 << 6);
        write_volatile((SPI1_BASE + 0x00) as *mut u32, cr1);
        SPI_READY = true;
    }
}

/// Full-duplex transfer one byte on SPI1; returns the received byte.
pub fn spi_transfer(byte: u8) -> u8 {
    spi_init();
    // SAFETY: wait TXE, write DR, wait RXNE, read DR.
    unsafe {
        while read_volatile((SPI1_BASE + 0x08) as *const u32) & (1 << 1) == 0 {} // TXE
        write_volatile((SPI1_BASE + 0x0C) as *mut u32, byte as u32);
        while read_volatile((SPI1_BASE + 0x08) as *const u32) & (1 << 0) == 0 {} // RXNE
        (read_volatile((SPI1_BASE + 0x0C) as *const u32) & 0xFF) as u8
    }
}

// --- I2C1 (AF4) ---------------------------------------------------------------

fn i2c_init() {
    // SAFETY: one-time clock + pin + I2C config for 100 kHz standard mode.
    unsafe {
        if I2C_READY {
            return;
        }
        rmw(RCC_AHB1ENR, 0, 1 << 1); // GPIOBEN
        rmw(RCC_APB1ENR, 0, 1 << 21); // I2C1EN
        set_af(GPIOB_BASE, 6, 4, true); // SCL open-drain
        set_af(GPIOB_BASE, 7, 4, true); // SDA open-drain
                                        // Reset then configure.
        write_volatile((I2C1_BASE + 0x00) as *mut u32, 1 << 15); // CR1 SWRST
        write_volatile((I2C1_BASE + 0x00) as *mut u32, 0);
        write_volatile((I2C1_BASE + 0x04) as *mut u32, PCLK1_HZ / 1_000_000); // CR2 FREQ MHz
                                                                              // Standard mode 100 kHz: CCR = PCLK1 / (2*100k).
        write_volatile((I2C1_BASE + 0x1C) as *mut u32, PCLK1_HZ / 200_000);
        // TRISE = FREQ + 1.
        write_volatile((I2C1_BASE + 0x20) as *mut u32, PCLK1_HZ / 1_000_000 + 1);
        write_volatile((I2C1_BASE + 0x00) as *mut u32, 1); // CR1 PE
        I2C_READY = true;
    }
}

fn i2c_sr1() -> u32 {
    // SAFETY: read SR1.
    unsafe { read_volatile((I2C1_BASE + 0x14) as *const u32) }
}
fn i2c_clear_addr() {
    // SAFETY: clear ADDR by reading SR1 then SR2.
    unsafe {
        let _ = read_volatile((I2C1_BASE + 0x14) as *const u32);
        let _ = read_volatile((I2C1_BASE + 0x18) as *const u32);
    }
}

/// Write one data byte to a 7-bit I2C address (START, addr+W, data, STOP).
pub fn i2c_write(addr7: u8, byte: u8) {
    i2c_init();
    // SAFETY: standard I2C master-transmit sequence (RM0383 §18.6.3).
    unsafe {
        write_volatile((I2C1_BASE + 0x00) as *mut u32, 1 | (1 << 8)); // PE | START
        while i2c_sr1() & (1 << 0) == 0 {} // SB
        write_volatile((I2C1_BASE + 0x10) as *mut u32, ((addr7 as u32) << 1) & 0xFE); // DR addr+W
        while i2c_sr1() & (1 << 1) == 0 {} // ADDR
        i2c_clear_addr();
        while i2c_sr1() & (1 << 7) == 0 {} // TXE
        write_volatile((I2C1_BASE + 0x10) as *mut u32, byte as u32);
        while i2c_sr1() & (1 << 2) == 0 {} // BTF
        write_volatile((I2C1_BASE + 0x00) as *mut u32, 1 | (1 << 9)); // PE | STOP
    }
}

/// Read one data byte from a 7-bit I2C address (single-byte read with NACK).
pub fn i2c_read(addr7: u8) -> u8 {
    i2c_init();
    // SAFETY: standard single-byte master-receive sequence (RM0383 §18.6.3).
    unsafe {
        write_volatile((I2C1_BASE + 0x00) as *mut u32, 1 | (1 << 8)); // PE | START
        while i2c_sr1() & (1 << 0) == 0 {} // SB
        write_volatile((I2C1_BASE + 0x10) as *mut u32, ((addr7 as u32) << 1) | 1); // addr+R
        while i2c_sr1() & (1 << 1) == 0 {} // ADDR
                                           // Single byte: clear ACK, set STOP, then clear ADDR.
        write_volatile((I2C1_BASE + 0x00) as *mut u32, 1); // PE, ACK=0
        i2c_clear_addr();
        write_volatile((I2C1_BASE + 0x00) as *mut u32, 1 | (1 << 9)); // PE | STOP
        while i2c_sr1() & (1 << 6) == 0 {} // RXNE
        (read_volatile((I2C1_BASE + 0x10) as *const u32) & 0xFF) as u8
    }
}
