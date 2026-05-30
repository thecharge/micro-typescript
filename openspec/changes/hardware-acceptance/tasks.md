# Atomic on-silicon acceptance. Each box is one observable outcome. **Every task
# here is BLOCKED until a physical board is on the bench** — see the equipment
# note on each. Nothing here is doable on the emulator (the emulator already
# covers the functional behavior).

## 1. Black Pill (STM32F411) — needs: 1 Black Pill + USB cable

- [ ] 1.1 Enter DFU (hold BOOT0, tap NRST, release BOOT0); `dfu-util -l` lists `0483:df11`.
- [ ] 1.2 `make blackpill-flash` completes; the board reboots and the `MTSCBP` drive + a serial port appear. (If nothing enumerates, set `HSE_HZ` in `main.rs` to the board's crystal — 25 vs 8 MHz — and reflash.)
- [ ] 1.3 `make blackpill-monitor` shows the running `MAIN.TS` banner/output.
- [ ] 1.4 Edit `MAIN.TS` on the drive, save; the board recompiles on-chip and the new output appears (compile-and-run on silicon).
- [ ] 1.5 `digitalWrite(LED, 0)` lights the on-board LED; `digitalWrite(LED, 1)` turns it off (active-low confirmed).
- [ ] 1.6 `analogWrite(PA0, duty)` produces a PWM signal on PA0 (LED breathes if wired, or scope/meter shows duty change).
- [ ] 1.7 `analogRead(PA1)` (or another ADC pin) tracks an applied voltage; `temperatureC()` returns a plausible die temperature.
- [ ] 1.8 Run `examples/host/blackpill-control.js`: sending `1`/`0`/`t` switches the LED and prints temperature (USB-CDC two-way path).
- [ ] 1.9 With no I2C/SPI/UART device attached, the bus calls return and the loop keeps running (no hang). With a device/analyzer (needs: I2C sensor or logic analyzer), confirm one real transfer.
- [ ] 1.10 `0.1 + 0.2` prints `0.30000000000000004` on silicon (NaN-box cross-representation on hardware).

## 2. Pico (RP2040) — needs: 1 Pico + USB cable

- [ ] 2.1 Hold BOOTSEL, plug in (or `make reflash`); `make flash` copies the UF2; the `MTSCPY` drive + serial port appear.
- [ ] 2.2 Blink a non-LED GPIO (`pinMode`/`digitalWrite` on e.g. GP15) — verify with an LED+resistor or a meter (needs: LED/resistor or meter).
- [ ] 2.3 Read a GPIO input (`pinMode(pin,2); digitalRead(pin)`) — tie the pin high/low and confirm 1/0.
- [ ] 2.4 `analogRead(26)` tracks an applied voltage (0–4095); `temperatureC()` returns a plausible value.
- [ ] 2.5 Measure `now()` around `delay(50)` — the delta is ≥ 50 ms (closes rp2040-peripheral-hal 5.2).
- [ ] 2.6 (closes rp2040-peripheral-hal 3.3) GPIO blink + read above pass on real pins.
- [ ] 2.7 With no bus device attached, `i2cReadByte`/`spiTransfer`/`uartWriteByte` return within timeout and the loop keeps running (no hang) — on default pins.
- [ ] 2.8 After `i2cConfig`/`spiConfig`/`uartConfig` to valid pins, the bus calls still run and don't hang; an invalid pin in a config call is rejected and the previous pins keep working.
- [ ] 2.9 (closes rp2040-peripheral-hal 6.6) With a device/analyzer (needs: I2C sensor, SPI/UART loopback jumper, or logic analyzer), confirm one real I2C/SPI/UART transfer.
- [ ] 2.10 Run `examples/host/control.js`: `1`/`0`/`t`/`a` drive the LED and print temperature/ADC (two-way serial demo on silicon).

## 3. Record & close

- [ ] 3.1 Record each board's result (board variant, firmware git commit, date, per-step pass/fail, notes) in the board memory notes.
- [ ] 3.2 Tick `rp2040-peripheral-hal` tasks 3.3, 5.2, 6.6; update README/HAL.md if any "hardware pending" wording can now be dropped.
- [ ] 3.3 Archive this change (`openspec archive hardware-acceptance`) and note the closed STM32 8.2 in the archived `stm32-blackpill-port` follow-up.
