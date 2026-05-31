## Why

Today the HAL is complete on the emulator, but on the RP2040 only PWM is wired
to real silicon — `digitalWrite`/`digitalRead`/`pinMode`, `analogRead` (ADC),
`delay`, I2C, SPI, and UART run but do nothing to the chip (reads return 0).
A developer editing `MAIN.TS` on the drive cannot yet blink an arbitrary pin,
read a real sensor, or talk to an I2C/SPI/UART device. This change makes every
HAL operation actually drive the RP2040, plus adds the RP2040 extras that have
no HAL yet (the onboard temperature sensor and millisecond `now`).

## What Changes

- Implement **real GPIO** on the RP2040 for *any* pin: `pinMode`
  (input / output / input-pull-up), `digitalWrite`, `digitalRead`, using the
  SIO/PADS/IO-bank registers so a single driver covers all 30 pins (not a fixed
  typed pin).
- Implement **real ADC**: `analogRead` reads GP26–GP29 (channels 0–3) and the
  internal **temperature sensor** (channel 4) via a new `temperatureC()`
  built-in.
- Implement **real `delay(ms)`** and `now()` using the RP2040 timer.
- Implement **real I2C** (`i2c0`/`i2c1`), honoring `i2cWriteByte`/`i2cReadByte`.
- Implement **real SPI** (`spi0`/`spi1`), honoring `spiTransfer`.
- Implement **real UART** (`uart0`/`uart1`), honoring `uartWriteByte`.
- **Configurable bus pins from TypeScript (a must):** add `i2cConfig`,
  `spiConfig`, and `uartConfig` built-ins so the script chooses each bus's pins
  and speed at runtime; the firmware sets the chosen pins' function and
  (re)initializes the bus. Buses also have sensible Pico defaults if never
  configured. Multiple values are packed into the single HAL-call argument.
- Add a **host↔board command channel**: a `serialReadByte()` built-in so the
  TypeScript program can read bytes the host sends over the USB serial port
  (returns -1 when none), enabling interactive programs.
- Route HAL calls through a single device **`PicoHal`** that **owns** the
  peripherals, so reads (`digitalRead`, `analogRead`, `i2cReadByte`,
  `spiTransfer`, `temperatureC`, `serialReadByte`) return real values directly.
- Add the `temperatureC` and `serialReadByte` built-ins to the dialect +
  `mtsc.d.ts`, emulator mocks, and update `board.toml`/docs.
- Ship **one runnable example per peripheral**, and one **advanced
  host↔board demo**: a Node program on the host that sends single-character
  commands over the serial port and a board program that reads them and acts —
  `1`/`0` switch the LED on/off, `t` returns the chip temperature, `a` returns
  an ADC reading — proving two-way UART/serial communication end to end.

## Capabilities

### New Capabilities
- `rp2040-hal-impl`: The real RP2040 implementations of GPIO, ADC (incl. temperature), delay/now, I2C, SPI, and UART behind the HAL, callable from on-drive TypeScript.
- `configurable-buses`: TypeScript built-ins to choose each I2C/SPI/UART bus's pins and speed at runtime (`i2cConfig`/`spiConfig`/`uartConfig`), with Pico defaults.
- `host-serial-commands`: A `serialReadByte()` built-in plus a host Node program that exchange commands over the USB serial port (the advanced two-way demo).

### Modified Capabilities
<!-- Base specs (pwm-hal, hal-builtins) become published specs when their
     changes are archived; this change builds on them. -->

## Impact

- `ports/raspberrypi/boards/pico` (the firmware: a `PicoHal` peripheral owner;
  GPIO via SIO/PADS registers; ADC; I2C/SPI/UART init + runtime pin/function
  reconfiguration; delay/now; buffering USB-serial RX for `serialReadByte`).
- `crates/mtsc-core/src/halop.rs` (`TEMP_READ`, `SERIAL_READ`, `I2C_CONFIG`,
  `SPI_CONFIG`, `UART_CONFIG` ops).
- `crates/mtsc-resident` (`temperatureC`, `serialReadByte`, `i2cConfig`,
  `spiConfig`, `uartConfig` built-ins), `crates/mtsc-hal` (MockHal: temperature,
  serial-input queue, recorded bus configs), `crates/mtsc-emu` (tests).
- `ts/types/mtsc.d.ts`, `examples/hal/*` (one per peripheral + config),
  `examples/host/control.js` (Node demo) + `examples/board/control.ts`,
  `ports/.../pico/board.toml`, `docs/HAL.md`, `docs/USAGE.md`.
- Depends on `rp2040-hal` peripherals already pulled in via `rp-pico`.
