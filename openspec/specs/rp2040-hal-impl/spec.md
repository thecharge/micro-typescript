# rp2040-hal-impl Specification

## Purpose
TBD - created by archiving change rp2040-peripheral-hal. Update Purpose after archive.
## Requirements
### Requirement: Real GPIO on any pin
The RP2040 firmware SHALL implement `pinMode`, `digitalWrite`, and
`digitalRead` for any GPIO 0–29, driving the actual pin via the chip's GPIO
registers. `pinMode` SHALL support output, input, and input-with-pull-up.

#### Scenario: Drive an output pin high then low
- **WHEN** TypeScript on the board runs `pinMode(15, 1); digitalWrite(15, 1)` then `digitalWrite(15, 0)`
- **THEN** GPIO 15 is configured as an output and physically goes high then low

#### Scenario: Read an input pin
- **WHEN** TypeScript runs `pinMode(14, 2); let v = digitalRead(14);`
- **THEN** GPIO 14 is an input with pull-up and `v` reflects the pin's actual level (0 or 1)

### Requirement: Real ADC and temperature sensor
The firmware SHALL implement `analogRead(pin)` for GP26–GP29 (ADC channels 0–3),
returning the 12-bit reading (0–4095), and SHALL provide `temperatureC()`
reading the internal temperature sensor (channel 4) and returning degrees
Celsius.

#### Scenario: Read an analog input
- **WHEN** TypeScript runs `let v = analogRead(26);`
- **THEN** `v` is the ADC reading of GP26 in the range 0–4095

#### Scenario: Read the chip temperature
- **WHEN** TypeScript runs `let t = temperatureC();`
- **THEN** `t` is the RP2040 die temperature in Celsius (a plausible room-to-warm value)

### Requirement: Real delay and clock
The firmware SHALL implement `delay(ms)` using the hardware timer and `now()`
returning monotonic milliseconds.

#### Scenario: Delay waits
- **WHEN** TypeScript runs `let a = now(); delay(50); let b = now();`
- **THEN** `b - a` is at least 50

### Requirement: Real I2C, SPI, and UART
The firmware SHALL implement `i2cWriteByte`/`i2cReadByte` (buses 0 and 1),
`spiTransfer` (buses 0 and 1), and `uartWriteByte` (ports 0 and 1) on the
RP2040's I2C/SPI/UART peripherals on configurable pins (see the configurable-buses capability), with Pico
defaults until configured. A bus error SHALL NOT hang the board (it returns 0 and continues).

#### Scenario: I2C write then read
- **WHEN** TypeScript runs `i2cWriteByte(0, 60, 1); let b = i2cReadByte(0, 60);`
- **THEN** the bytes are clocked out/in on I2C0 and `b` is the byte read (or 0 if no device acknowledges)

#### Scenario: SPI transfer
- **WHEN** TypeScript runs `let r = spiTransfer(0, 255);`
- **THEN** `0xFF` is clocked out of SPI0 and `r` is the byte received

#### Scenario: UART write
- **WHEN** TypeScript runs `uartWriteByte(0, 65)`
- **THEN** the byte `65` ('A') is transmitted on UART0

### Requirement: Single peripheral-owning host
The firmware SHALL route every HAL operation through one host type that owns the
RP2040 peripherals, so read operations return real values synchronously and the
same host survives a recompile-on-save.

#### Scenario: Reads return real values
- **WHEN** a program calls `digitalRead`/`analogRead`/`i2cReadByte`/`spiTransfer`/`temperatureC`
- **THEN** each returns the value sampled from the real peripheral, not a placeholder

#### Scenario: Peripherals survive an edit
- **WHEN** the user edits `MAIN.TS` and saves (the VM is rebuilt)
- **THEN** the same initialized peripherals continue to work for the new program

