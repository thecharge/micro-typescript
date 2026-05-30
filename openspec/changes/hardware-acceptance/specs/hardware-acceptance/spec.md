## ADDED Requirements

### Requirement: Recorded on-silicon acceptance per board
Each supported board SHALL have a recorded on-silicon acceptance result before
the project claims it is "verified on hardware". The record SHALL identify the
board variant, the firmware git commit, the date, and a pass/fail for each
acceptance step. A board with no recorded result SHALL be described as
"builds / host-verified, hardware pending", never as "verified on hardware".

#### Scenario: Result is recorded
- **WHEN** an operator completes the acceptance checklist for a board
- **THEN** a result block (board variant, firmware commit, date, per-step pass/fail, notes) is recorded and the board's docs/memory are updated to match

#### Scenario: No silent overclaim
- **WHEN** a board has no recorded acceptance result
- **THEN** the README and specs describe it as host-verified with hardware pending, not as verified on silicon

### Requirement: Black Pill (STM32F411) acceptance procedure
The Black Pill acceptance SHALL prove, on a physical board: DFU flashing, the
editable USB drive, on-chip compile-and-run, the active-low LED, real PWM on
PA0, ADC and internal temperature, and that the I2C/SPI/UART calls do not hang.

#### Scenario: Flash and run
- **WHEN** the operator enters DFU (BOOT0 + reset), runs `make blackpill-flash`, then edits `MAIN.TS` on the `MTSCBP` drive and saves
- **THEN** the board recompiles on-chip and runs, with `console.log` output on the serial console

#### Scenario: LED, PWM, and sensors
- **WHEN** the acceptance program drives `digitalWrite(LED, 0)`, `analogWrite(PA0, …)`, `analogRead(...)`, and `temperatureC()`
- **THEN** the LED lights (active-low), PA0 shows a PWM signal, and the ADC/temperature values are plausible

### Requirement: Pico (RP2040) acceptance procedure
The Pico acceptance SHALL prove, on a physical board: GPIO on a non-LED pin,
`analogRead`/`temperatureC`, that `now()` deltas reflect `delay`, and that the
I2C/SPI/UART buses transfer (with a device/analyzer) or at least never hang
(without one), including after an `i2cConfig`/`spiConfig`/`uartConfig` call.

#### Scenario: GPIO, ADC, and timing
- **WHEN** the acceptance program blinks and reads a non-LED GPIO, reads an ADC pin and `temperatureC()`, and measures `now()` around a `delay(50)`
- **THEN** the pin toggles and reads correctly, the readings are plausible, and the `now()` delta is at least 50 ms

#### Scenario: Buses never hang
- **WHEN** the acceptance program runs `i2cWriteByte`/`i2cReadByte`, `spiTransfer`, and `uartWriteByte` (on default and reconfigured pins) with no device attached
- **THEN** every call returns within its timeout and the program keeps running (a missing device yields 0, never a hang)
