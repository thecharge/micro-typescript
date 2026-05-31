## 1. New ops + dialect built-ins + emulator (host-only, no hardware)

- [x] 1.1 Add HAL op ids in `mtsc-core/src/halop.rs`: `TEMP_READ`, `SERIAL_READ`, `I2C_CONFIG`, `SPI_CONFIG`, `UART_CONFIG`
- [x] 1.2 Add built-ins in `mtsc-resident` (`hal_builtin` table): `temperatureC()`, `serialReadByte()`, `i2cConfig(bus,sda,scl,freq)`, `spiConfig(bus,sck,tx,rx,freq)`, `uartConfig(port,tx,rx,baud)` with the packed multi-field encodings (2^40/2^39/… as in design D7)
- [x] 1.3 MockHal: programmable temperature, an input-byte queue for `serialReadByte`, and recorded bus configs `(bus, pins…, freq)`; decode all new ops
- [x] 1.4 Emulator: expose temperature input, serial-input queue, and recorded configs in `EmuResult`/`MockHal`
- [x] 1.5 Emulator tests: `temperatureC`, `serialReadByte` (returns byte then -1), and each `*Config` records the right pins/speed
- [x] 1.6 Add `temperatureC`, `serialReadByte`, `i2cConfig`, `spiConfig`, `uartConfig` to `ts/types/mtsc.d.ts`

## 2. PicoHal: one peripheral-owning host

- [x] 2.1 Create `PicoHal` (firmware) implementing `Host<Tagged>` owning timer/adc/pwm/gpio/i2c0/i2c1/spi0/spi1/uart0/uart1, a serial-RX buffer, and the console buffer
- [x] 2.2 Move firmware from the recording `DeviceHost` to `PicoHal`; carry the same host across recompiles (move host out of old VM into the new one)
- [x] 2.3 Keep PWM identical (LED still breathes) — regression check on hardware

## 3. GPIO (any pin) via registers

- [x] 3.1 A small `gpio` module: `set_mode(pin, mode)`, `write(pin, level)`, `read(pin)` via SIO/PADS/IO-bank registers, with `// SAFETY:` notes
- [x] 3.2 Wire `PIN_MODE`/`GPIO_SET`/`GPIO_GET` in `PicoHal`
- [x] 3.3 Hardware check: blink a non-LED pin; read a pin. **VERIFIED on silicon 2026-05-30** — drove GP20 high/low and read back `hi=1`/`lo=0`; `digitalRead(16)` with pull-up = `1`. (hardware-acceptance 2.2/2.3/2.6)

## 4. ADC + temperature

- [x] 4.1 Init `rp2040_hal::Adc`; `ADC_READ(pin)` maps GP26–29 → ch0–3, one-shot read (0–4095)
- [x] 4.2 `TEMP_READ` reads channel 4, converts to Celsius (datasheet formula)
- [x] 4.3 Hardware check: `analogRead` and `temperatureC` over serial

## 5. delay / now

- [x] 5.1 `DELAY(ms)` busy-waits on the timer; `NOW` returns ms
- [x] 5.2 Hardware check: `now()` deltas reflect `delay`. **VERIFIED on silicon 2026-05-30** — `now()` around `delay(50)` returned a delta of `50`. (hardware-acceptance 2.5)

## 6. I2C / SPI / UART + configurable pins

- [x] 6.1 Init I2C0/I2C1 at defaults; wire `I2C_WRITE`/`I2C_READ` (bus from arg) — `bus.rs` DW_apb_i2c single-byte write/read, master, 100 kHz default, TAR set per transfer.
- [x] 6.2 Init SPI0/SPI1 at defaults; wire `SPI_XFER` — `bus.rs` PL022 full-duplex byte, mode 0, 1 MHz default (pico-sdk prescale/SCR math).
- [x] 6.3 Init UART0/UART1 at defaults; wire `UART_WRITE` — `bus.rs` PL011 TX, 115200 8N1 default (16.6 fixed-point IBRD/FBRD).
- [x] 6.4 Implement `I2C_CONFIG`/`SPI_CONFIG`/`UART_CONFIG`: set the chosen pins' IO-bank function and (re)init the bus; reject pins that cannot carry the function (log, keep previous) — `i2c_config`/`spi_config`/`uart_config` validate the pin against the RP2040 function table (`*_pin_ok`) and keep the previous config on rejection.
- [x] 6.5 Bus errors return 0 and never hang — every status-flag wait is bounded by `now_us` (5 ms); a stuck/missing device returns 0 (reads) or no-ops (writes) and the loop continues.
- [x] 6.6 Hardware check where a device/analyzer is available; otherwise confirm no hang. **VERIFIED on silicon 2026-05-30 (no-hang bar)** — with no device attached, `i2cReadByte`/`spiTransfer` returned `0`, `uartWriteByte` returned, and the program ran to completion on default and `i2cConfig`-reconfigured pins. A real-transfer-with-device check remains open (needs a sensor/analyzer; hardware-acceptance 2.9).

## 7. Host↔board serial commands

- [x] 7.1 Buffer USB-serial RX in `PicoHal` (excluding the BOOTSEL control byte); implement `SERIAL_READ` returning next byte or -1
- [x] 7.2 Board demo `examples/board/control.ts`: loop on `serialReadByte()` — `1`/`0` LED on/off (PWM), `t` print `temperatureC()`, `a` print `analogRead(A0)`
- [x] 7.3 Host demo `examples/host/control.js`: Node serial program sending a command char and printing the reply; usable interactively and as `node control.js 1`
- [x] 7.4 Emulator test: feed input bytes to MockHal, run the board loop, assert LED/console reactions

## 8. Examples (one per peripheral) + docs

- [x] 8.1 Ensure `examples/hal/01..07` exist (digital, pwm, adc, button, i2c, spi, uart) and add `08-temperature.ts`
- [x] 8.2 Add config examples: `examples/hal/09-i2c-config.ts`, `10-spi-config.ts`, `11-uart-config.ts`
- [x] 8.3 Update `docs/HAL.md`: configurable-pins section per bus, temperature, `serialReadByte`, and the "what runs where" table (mark implemented)
- [x] 8.4 Update `docs/USAGE.md` with the host↔board control demo (how to run the Node program)
- [x] 8.5 Update `ports/.../pico/board.toml` to mark GPIO/ADC/I2C/SPI/UART implemented

## 9. Verify

- [x] 9.1 Host: `make test` green; emulator covers temperature, serialReadByte, configs, and the control loop
- [x] 9.2 Firmware builds; `make uf2` succeeds
- [x] 9.3 Hardware: flash; exercise GPIO, ADC/temperature, delay, configured I2C/SPI/UART, and the Node↔board control demo (LED on/off + sensor read) over serial
