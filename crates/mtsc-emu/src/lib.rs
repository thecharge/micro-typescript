//! Host emulator (VM-SPEC §10): compile MTSC-TS source and run it on the *same*
//! VM core as the device, with a [`MockHal`] capturing console output and the
//! HAL call trace. "Passes on the emulator" ⇒ "behaves identically on device"
//! for everything but real peripheral timing (§10.1).

use mtsc_core::vm::{Config, Slice};
use mtsc_core::Vm;
use mtsc_hal::{ConsoleVal, MockHal};
use mtsc_value::{Tag, Tagged, ValueRepr};

/// The observable outcome of running a program.
#[derive(Debug, Clone, PartialEq)]
pub struct EmuResult {
    /// Numeric value the entry returned (if it returned a number).
    pub result: Option<f64>,
    /// `console.log` output, formatted JS-style.
    pub console: Vec<String>,
    /// The raw HAL call trace `(op, arg-as-number)`.
    pub hal_calls: Vec<(u16, f64)>,
    /// String-argument HAL calls `(op, text)` (e.g. `wifiSsid`, `bleSendText`).
    pub str_calls: Vec<(u16, String)>,
    /// GPIO writes `(pin, level)`.
    pub gpio_writes: Vec<(u16, bool)>,
    /// PWM duty writes `(pin, duty)`.
    pub pwm_writes: Vec<(u16, u16)>,
    /// Pin modes set `(pin, mode)`.
    pub pin_modes: Vec<(u16, u8)>,
    /// I2C byte writes `(bus, addr, byte)`.
    pub i2c_writes: Vec<(u8, u8, u8)>,
    /// SPI bytes sent `(bus, byte)`.
    pub spi_writes: Vec<(u8, u8)>,
    /// UART bytes written `(port, byte)`.
    pub uart_writes: Vec<(u8, u8)>,
    /// Recorded I2C configs `(bus, sda, scl, freq)`.
    pub i2c_config: Vec<(u8, u8, u8, u32)>,
    /// Recorded SPI configs `(bus, sck, tx, rx, freq)`.
    pub spi_config: Vec<(u8, u8, u8, u8, u32)>,
    /// Recorded UART configs `(port, tx, rx, baud)`.
    pub uart_config: Vec<(u8, u8, u8, u32)>,
    /// Total milliseconds requested via `delay`.
    pub delay_total_ms: u64,
    /// Total opcodes executed.
    pub ops: u64,
    /// A trap message, if the program trapped.
    pub trap: Option<String>,
}

/// Format a value the way `console.log` would render it (JS-ish).
pub fn format_console(v: &ConsoleVal) -> String {
    match v {
        ConsoleVal::Num(n) => format_number(*n),
        ConsoleVal::Bool(b) => b.to_string(),
        ConsoleVal::Undef => "undefined".to_string(),
        ConsoleVal::Null => "null".to_string(),
        ConsoleVal::Object(h) => format!("[object #{h}]"),
        ConsoleVal::Str(s) => s.clone(),
    }
}

fn format_number(n: f64) -> String {
    if n.is_nan() {
        "NaN".to_string()
    } else if n.is_infinite() {
        if n > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        }
    } else {
        // Rust's default f64 formatting is shortest round-trip, matching JS for
        // integers and the canonical `0.1 + 0.2` case.
        format!("{n}")
    }
}

/// A board whose pin-name constants (e.g. `LED`, `PC13`) a program may use.
/// `None` is "no board" — only numeric pins resolve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Board {
    /// Raspberry Pi Pico (RP2040): `LED`=25, `A0`=26…
    Pico,
    /// STM32F411 "Black Pill": `LED`=PC13=45, `PA0`=0, `PC13`=45…
    BlackPill,
}

impl Board {
    fn pins(self) -> mtsc_resident::BoardPins {
        match self {
            Board::Pico => mtsc_resident::pins::pico(),
            Board::BlackPill => mtsc_resident::pins::blackpill(),
        }
    }
}

/// Compile and run MTSC-TS source, returning the observable outcome.
pub fn run_source(src: &str) -> Result<EmuResult, String> {
    run_source_on(src, MockHal::new())
}

/// Compile and run with a pre-programmed [`MockHal`] (e.g. ADC/I2C inputs set).
pub fn run_source_on(src: &str, hal: MockHal) -> Result<EmuResult, String> {
    let module = mtsc_resident::compile(src).map_err(|e| format!("compile error: {e}"))?;
    run_module(module, hal)
}

/// Compile and run a program *for a specific board*, so its pin-name constants
/// (e.g. a Black-Pill program using `digitalWrite(LED, 0)`) resolve to that
/// board's encoding. The HAL trace records the encoded pin number.
pub fn run_source_for(src: &str, board: Board, hal: MockHal) -> Result<EmuResult, String> {
    let module = mtsc_resident::compile_with_board(src, &mut |_| None, &board.pins())
        .map_err(|e| format!("compile error: {e}"))?;
    run_module(module, hal)
}

/// Run a board program under both value representations, returning whether they
/// are observationally identical (VM-SPEC §6.4).
pub fn run_source_both_for(
    src: &str,
    board: Board,
) -> Result<(EmuResult, EmuResult, bool), String> {
    let module = mtsc_resident::compile_with_board(src, &mut |_| None, &board.pins())
        .map_err(|e| format!("compile error: {e}"))?;
    let tagged = run_module_v::<mtsc_value::Tagged>(module.clone(), MockHal::new())?;
    let nanbox = run_module_v::<mtsc_value::NanBox>(module, MockHal::new())?;
    let same = tagged.result == nanbox.result
        && tagged.console == nanbox.console
        && tagged.pwm_writes == nanbox.pwm_writes
        && tagged.gpio_writes == nanbox.gpio_writes
        && tagged.trap == nanbox.trap;
    Ok((tagged, nanbox, same))
}

/// One per-instruction trace entry: `(proto index, pc, opcode)`.
pub type TraceEntry = (u32, u32, u8);

/// Compile and run with per-instruction tracing enabled (VM-SPEC §10.2.3),
/// returning the outcome and the trace (bounded by `cap`).
pub fn run_source_traced(src: &str, cap: usize) -> Result<(EmuResult, Vec<TraceEntry>), String> {
    let module = mtsc_resident::compile(src).map_err(|e| format!("compile error: {e}"))?;
    let mut vm: Vm<Tagged, MockHal> =
        Vm::new(module, MockHal::new(), Config::default()).map_err(|t| format!("init: {t:?}"))?;
    vm.enable_trace(cap);
    vm.start(0).map_err(|t| format!("start: {t:?}"))?;
    let mut result = None;
    let mut total_ops = 0u64;
    let mut trap = None;
    for _ in 0..1_000_000u64 {
        let step = vm.run_slice();
        total_ops += vm.ops_last_slice();
        match step {
            Slice::Done(v) => {
                if v.tag() == Tag::Number {
                    result = Some(v.as_number());
                }
                break;
            }
            Slice::Yielded => {}
            Slice::Awaiting(_) => {
                trap = Some("await".into());
                break;
            }
            Slice::Trap(t) => {
                trap = Some(format!("{t:?}"));
                break;
            }
        }
    }
    let trace = vm.trace().to_vec();
    let hal = vm.host();
    let res = EmuResult {
        result,
        console: hal.console.iter().map(format_console).collect(),
        hal_calls: hal.calls.clone(),
        str_calls: hal.str_calls.clone(),
        gpio_writes: hal.gpio_writes.clone(),
        pwm_writes: hal.pwm_writes.clone(),
        pin_modes: hal.pin_modes.clone(),
        i2c_writes: hal.i2c_writes.clone(),
        spi_writes: hal.spi_writes.clone(),
        uart_writes: hal.uart_writes.clone(),
        i2c_config: hal.i2c_config.clone(),
        spi_config: hal.spi_config.clone(),
        uart_config: hal.uart_config.clone(),
        delay_total_ms: hal.delay_total_ms,
        ops: total_ops,
        trap,
    };
    Ok((res, trace))
}

/// Run the same program under **both** value representations (NaN-box and
/// tagged) and return the two outcomes plus whether they are observationally
/// identical (VM-SPEC §6.4). Used to enforce cross-representation equivalence.
pub fn run_source_both(src: &str) -> Result<(EmuResult, EmuResult, bool), String> {
    let module = mtsc_resident::compile(src).map_err(|e| format!("compile error: {e}"))?;
    let tagged = run_module_v::<mtsc_value::Tagged>(module.clone(), MockHal::new())?;
    let nanbox = run_module_v::<mtsc_value::NanBox>(module, MockHal::new())?;
    let same = tagged.result == nanbox.result
        && tagged.console == nanbox.console
        && tagged.pwm_writes == nanbox.pwm_writes
        && tagged.gpio_writes == nanbox.gpio_writes
        && tagged.trap == nanbox.trap;
    Ok((tagged, nanbox, same))
}

/// Compile and run a multi-file program: `main` plus a set of importable
/// modules keyed by their import path (e.g. `"./pwmled"`).
pub fn run_files(main: &str, modules: &[(&str, &str)]) -> Result<EmuResult, String> {
    let mut resolver =
        |path: &str| modules.iter().find(|(p, _)| *p == path).map(|(_, src)| src.to_string());
    let module = mtsc_resident::compile_with_resolver(main, &mut resolver)
        .map_err(|e| format!("compile error: {e}"))?;
    run_module(module, MockHal::new())
}

/// Map an import path (e.g. `"./pwmled"`) to its 8.3 FAT name (`b"PWMLED  TS "`),
/// matching the on-device resolver so the emulator reads imports from the same
/// FAT volume the firmware would.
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

/// Run the `MAIN.TS` stored on a persistent [`Volume`](mtsc_fs::Volume),
/// resolving `import`s from the same volume, for the given board. This exercises
/// the exact on-device path — storage → on-chip compile → VM — so a host test
/// can prove the edit → persist → recompile → run loop end to end.
pub fn run_volume<B: mtsc_fs::BlockDevice>(
    vol: &mtsc_fs::Volume<B>,
    board: Board,
) -> Result<EmuResult, String> {
    let mut main = String::new();
    vol.read_file(b"MAIN    TS ", &mut main).ok_or_else(|| "MAIN.TS not found".to_string())?;
    let mut resolver = |path: &str| -> Option<String> {
        let name = path_to_83(path)?;
        let mut s = String::new();
        vol.read_file(&name, &mut s)?;
        Some(s)
    };
    let module = mtsc_resident::compile_with_board(&main, &mut resolver, &board.pins())
        .map_err(|e| format!("compile error: {e}"))?;
    run_module(module, MockHal::new())
}

/// Run a module under the default (tagged) representation.
fn run_module(module: mtsc_core::Module, hal: MockHal) -> Result<EmuResult, String> {
    run_module_v::<Tagged>(module, hal)
}

/// Run a module under a chosen value representation `V` (VM-SPEC §6: the engine
/// is generic over the representation; both MUST be observationally identical).
fn run_module_v<V: ValueRepr>(
    module: mtsc_core::Module,
    hal: MockHal,
) -> Result<EmuResult, String> {
    let cfg = Config::default();
    let mut vm: Vm<V, MockHal> =
        Vm::new(module, hal, cfg).map_err(|t| format!("vm init trap: {t:?}"))?;
    vm.start(0).map_err(|t| format!("start trap: {t:?}"))?;

    let mut result = None;
    let mut total_ops = 0u64;
    let mut trap = None;
    // Bounded slices so a runaway script can't hang the emulator.
    const MAX_SLICES: u64 = 1_000_000;
    let mut slices = 0u64;
    loop {
        let step = vm.run_slice();
        total_ops += vm.ops_last_slice();
        match step {
            Slice::Done(v) => {
                if v.tag() == Tag::Number {
                    result = Some(v.as_number());
                }
                break;
            }
            Slice::Yielded => {
                slices += 1;
                if slices > MAX_SLICES {
                    trap = Some("exceeded slice budget (non-terminating?)".to_string());
                    break;
                }
            }
            Slice::Awaiting(_) => {
                trap = Some("await with no host future".to_string());
                break;
            }
            Slice::Trap(t) => {
                trap = Some(format!("{t:?}"));
                break;
            }
        }
    }

    let hal = vm.host();
    let console = hal.console.iter().map(format_console).collect();
    Ok(EmuResult {
        result,
        console,
        hal_calls: hal.calls.clone(),
        str_calls: hal.str_calls.clone(),
        gpio_writes: hal.gpio_writes.clone(),
        pwm_writes: hal.pwm_writes.clone(),
        pin_modes: hal.pin_modes.clone(),
        i2c_writes: hal.i2c_writes.clone(),
        spi_writes: hal.spi_writes.clone(),
        uart_writes: hal.uart_writes.clone(),
        i2c_config: hal.i2c_config.clone(),
        spi_config: hal.spi_config.clone(),
        uart_config: hal.uart_config.clone(),
        delay_total_ms: hal.delay_total_ms,
        ops: total_ops,
        trap,
    })
}
