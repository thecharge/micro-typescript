#![no_std]
//! The HAL boundary (VM-SPEC §9).
//!
//! [`HalTrait`] is the single async calling convention the VM core reaches
//! through `HALCALL` (per-board impls live in the device crates). [`MockHal`]
//! implements the engine's [`mtsc_core::vm::Host`] with scriptable peripherals
//! and a recorded call/console trace, so identical script code runs on the host
//! and tests can assert on what the script did (§9.4, §10.2).

extern crate alloc;

use alloc::vec::Vec;

use mtsc_core::halop;
use mtsc_core::vm::Host;
use mtsc_value::{Tag, ValueRepr};

/// Re-exported HAL operation selectors (the `HALCALL B` field).
pub mod op {
    pub use mtsc_core::halop::*;
}

/// Pin/bus identifiers as the VM passes them.
pub type PinId = u16;

/// The async hardware abstraction the VM is written against (VM-SPEC §9.1).
///
/// Concrete implementations live per board; only the calling convention and
/// async contract are normative here. All operations are `async` so they unify
/// with the script's `await` and let the CPU sleep on the executor's low-power
/// path (§7.6).
// The async HAL is used by device crates we control; `Send` futures are not
// required across the cooperative single-executor boundary.
#[allow(async_fn_in_trait)]
pub trait HalTrait {
    type Error: core::fmt::Debug;

    async fn gpio_set(&mut self, pin: PinId, level: bool) -> Result<(), Self::Error>;
    async fn gpio_get(&mut self, pin: PinId) -> Result<bool, Self::Error>;
    /// Monotonic milliseconds.
    fn now_ms(&self) -> u64;
}

/// A value observed by `console.log`, kept representation-neutral so the host
/// (std) and device (no_std) can format it differently.
#[derive(Clone, Debug, PartialEq)]
pub enum ConsoleVal {
    Num(f64),
    Bool(bool),
    Undef,
    Null,
    Object(u16),
    Str(alloc::string::String),
}

impl ConsoleVal {
    pub fn from_value<V: ValueRepr>(v: V) -> ConsoleVal {
        match v.tag() {
            Tag::Number => ConsoleVal::Num(v.as_number()),
            Tag::Bool => ConsoleVal::Bool(v.as_bool()),
            Tag::Undef => ConsoleVal::Undef,
            Tag::Null => ConsoleVal::Null,
            Tag::Handle => ConsoleVal::Object(v.as_handle()),
        }
    }
}

/// A scriptable, recording HAL for host/emulator use (VM-SPEC §10.2).
#[derive(Default)]
pub struct MockHal {
    /// Every `HALCALL (op, arg-as-number)` in order — assertable by tests.
    pub calls: Vec<(u16, f64)>,
    /// Every string-argument `HALCALL (op, text)` in order (e.g. `wifiSsid`).
    pub str_calls: Vec<(u16, alloc::string::String)>,
    /// Console output in order.
    pub console: Vec<ConsoleVal>,
    /// Per-pin output level history (pin, level).
    pub gpio_writes: Vec<(PinId, bool)>,
    /// Programmable GPIO input levels (pin, level); first match wins.
    pub gpio_inputs: Vec<(PinId, bool)>,
    /// PWM duty writes `(pin, duty 0..65535)`.
    pub pwm_writes: Vec<(PinId, u16)>,
    /// Programmable ADC readings `(pin, value)`; first match wins.
    pub adc_inputs: Vec<(PinId, u16)>,
    /// I2C byte writes `(bus, addr, byte)`.
    pub i2c_writes: Vec<(u8, u8, u8)>,
    /// Programmable I2C read bytes `(bus, addr, byte)`; first match wins.
    pub i2c_inputs: Vec<(u8, u8, u8)>,
    /// SPI bytes sent `(bus, byte)`.
    pub spi_writes: Vec<(u8, u8)>,
    /// Programmable SPI read bytes `(bus, byte)`; first match wins.
    pub spi_inputs: Vec<(u8, u8)>,
    /// UART bytes written `(port, byte)`.
    pub uart_writes: Vec<(u8, u8)>,
    /// Pin modes set `(pin, mode)`.
    pub pin_modes: Vec<(PinId, u8)>,
    /// Total milliseconds requested via `delay`.
    pub delay_total_ms: u64,
    /// Virtual monotonic clock (ms).
    pub clock_ms: u64,
    /// Programmable chip temperature returned by `temperatureC()`.
    pub temperature_c: f64,
    /// Bytes the "host" has sent; served one at a time by `serialReadByte()`.
    pub serial_input: Vec<u8>,
    /// Read cursor into `serial_input`.
    pub serial_pos: usize,
    /// Recorded I2C configs `(bus, sda, scl, freq)`.
    pub i2c_config: Vec<(u8, u8, u8, u32)>,
    /// Recorded SPI configs `(bus, sck, tx, rx, freq)`.
    pub spi_config: Vec<(u8, u8, u8, u8, u32)>,
    /// Recorded UART configs `(port, tx, rx, baud)`.
    pub uart_config: Vec<(u8, u8, u8, u32)>,
}

impl MockHal {
    pub fn new() -> Self {
        MockHal::default()
    }

    /// Decode the GPIO_SET argument encoding: `pin * 2 + level`.
    fn decode_gpio_set(arg: f64) -> (PinId, bool) {
        let n = arg as i64;
        ((n >> 1) as PinId, (n & 1) != 0)
    }
}

impl<V: ValueRepr> Host<V> for MockHal {
    fn hal_call(&mut self, op: u16, arg: V) -> V {
        let arg_num = if arg.tag() == Tag::Number { arg.as_number() } else { f64::NAN };
        self.calls.push((op, arg_num));
        match op {
            halop::CONSOLE_LOG => {
                self.console.push(ConsoleVal::from_value(arg));
                V::undefined()
            }
            halop::GPIO_SET => {
                let (pin, level) = Self::decode_gpio_set(arg_num);
                self.gpio_writes.push((pin, level));
                V::undefined()
            }
            halop::GPIO_GET => {
                let pin = arg_num as PinId;
                let level = self
                    .gpio_inputs
                    .iter()
                    .find(|(p, _)| *p == pin)
                    .map(|(_, l)| *l)
                    .unwrap_or(false);
                V::from_number(if level { 1.0 } else { 0.0 })
            }
            halop::NOW => V::from_number(self.clock_ms as f64),
            halop::PWM_SET => {
                let n = arg_num as u64; // pin * 65536 + duty
                self.pwm_writes.push(((n >> 16) as PinId, (n & 0xFFFF) as u16));
                V::undefined()
            }
            halop::ADC_READ => {
                let pin = arg_num as PinId;
                let v =
                    self.adc_inputs.iter().find(|(p, _)| *p == pin).map(|(_, v)| *v).unwrap_or(0);
                V::from_number(v as f64)
            }
            halop::I2C_WRITE => {
                let n = arg_num as u64; // bus*65536 + addr*256 + byte
                self.i2c_writes.push((
                    ((n >> 16) & 0xFF) as u8,
                    ((n >> 8) & 0xFF) as u8,
                    (n & 0xFF) as u8,
                ));
                V::undefined()
            }
            halop::I2C_READ => {
                let n = arg_num as u64; // bus*256 + addr
                let (bus, addr) = (((n >> 8) & 0xFF) as u8, (n & 0xFF) as u8);
                let b = self
                    .i2c_inputs
                    .iter()
                    .find(|(bs, a, _)| *bs == bus && *a == addr)
                    .map(|(_, _, b)| *b)
                    .unwrap_or(0);
                V::from_number(b as f64)
            }
            halop::SPI_XFER => {
                let n = arg_num as u64; // bus*256 + byte
                let bus = ((n >> 8) & 0xFF) as u8;
                self.spi_writes.push((bus, (n & 0xFF) as u8));
                let b =
                    self.spi_inputs.iter().find(|(bs, _)| *bs == bus).map(|(_, b)| *b).unwrap_or(0);
                V::from_number(b as f64)
            }
            halop::UART_WRITE => {
                let n = arg_num as u64; // port*256 + byte
                self.uart_writes.push((((n >> 8) & 0xFF) as u8, (n & 0xFF) as u8));
                V::undefined()
            }
            halop::PIN_MODE => {
                let n = arg_num as u64; // pin*8 + mode
                self.pin_modes.push(((n >> 3) as PinId, (n & 0x7) as u8));
                V::undefined()
            }
            halop::DELAY => {
                self.delay_total_ms += arg_num as u64;
                self.clock_ms += arg_num as u64;
                V::undefined()
            }
            halop::TEMP_READ => V::from_number(self.temperature_c),
            halop::SERIAL_READ => {
                if self.serial_pos < self.serial_input.len() {
                    let b = self.serial_input[self.serial_pos];
                    self.serial_pos += 1;
                    V::from_number(b as f64)
                } else {
                    V::from_number(-1.0)
                }
            }
            halop::I2C_CONFIG => {
                let n = arg_num as u64; // bus*2^40 + sda*2^32 + scl*2^24 + freq
                self.i2c_config.push((
                    (n >> 40) as u8,
                    ((n >> 32) & 0xFF) as u8,
                    ((n >> 24) & 0xFF) as u8,
                    (n & 0xFF_FFFF) as u32,
                ));
                V::undefined()
            }
            halop::SPI_CONFIG => {
                let n = arg_num as u64; // bus*2^39 + sck*2^34 + tx*2^29 + rx*2^24 + freq
                self.spi_config.push((
                    (n >> 39) as u8,
                    ((n >> 34) & 0x1F) as u8,
                    ((n >> 29) & 0x1F) as u8,
                    ((n >> 24) & 0x1F) as u8,
                    (n & 0xFF_FFFF) as u32,
                ));
                V::undefined()
            }
            halop::UART_CONFIG => {
                let n = arg_num as u64; // port*2^40 + tx*2^32 + rx*2^24 + baud
                self.uart_config.push((
                    (n >> 40) as u8,
                    ((n >> 32) & 0xFF) as u8,
                    ((n >> 24) & 0xFF) as u8,
                    (n & 0xFF_FFFF) as u32,
                ));
                V::undefined()
            }
            _ => V::undefined(),
        }
    }

    fn console_str(&mut self, s: &str) {
        self.console.push(ConsoleVal::Str(alloc::string::String::from(s)));
    }

    fn hal_call_str(&mut self, op: u16, arg: &str) -> V {
        self.str_calls.push((op, alloc::string::String::from(arg)));
        V::undefined()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mtsc_value::Tagged;

    #[test]
    fn console_log_records_value() {
        let mut hal = MockHal::new();
        let r = Host::<Tagged>::hal_call(&mut hal, op::CONSOLE_LOG, Tagged::from_number(42.0));
        assert_eq!(r.tag(), Tag::Undef);
        assert_eq!(hal.console, alloc::vec![ConsoleVal::Num(42.0)]);
        assert_eq!(hal.calls, alloc::vec![(op::CONSOLE_LOG, 42.0)]);
    }

    #[test]
    fn gpio_set_decodes_pin_and_level() {
        let mut hal = MockHal::new();
        // pin 25, level high → 25*2+1 = 51
        Host::<Tagged>::hal_call(&mut hal, op::GPIO_SET, Tagged::from_number(51.0));
        assert_eq!(hal.gpio_writes, alloc::vec![(25u16, true)]);
    }

    #[test]
    fn gpio_get_reads_programmed_input() {
        let mut hal = MockHal::new();
        hal.gpio_inputs.push((10, true));
        let r = Host::<Tagged>::hal_call(&mut hal, op::GPIO_GET, Tagged::from_number(10.0));
        assert_eq!(r.as_number(), 1.0);
    }
}
