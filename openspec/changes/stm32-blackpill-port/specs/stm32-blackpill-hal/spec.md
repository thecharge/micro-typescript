## ADDED Requirements

### Requirement: STM32F411 Black Pill firmware runs on-chip TypeScript
The `blackpill` firmware SHALL enumerate over USB as a CDC serial console and a
mass-storage drive, compile edited TypeScript on-chip, run it on the
cooperatively-stepped VM with the NaN-box value representation, and stream
`console.log` output to the serial console.

#### Scenario: Edit and run on the Black Pill
- **WHEN** the user edits `MAIN.TS` on the Black Pill's drive and saves
- **THEN** the board recompiles it on-chip and runs it, with output on the CDC serial port

#### Scenario: NaN-box on hardware
- **WHEN** a numeric program (e.g. `0.1 + 0.2`) runs on the Black Pill
- **THEN** the result is identical to the Pico/emulator (`0.30000000000000004`), validating cross-representation equivalence on silicon

### Requirement: Full STM32F411 HAL
The firmware SHALL implement, behind the existing HAL ops, GPIO for any pin by
`(port,pin)` (`pinMode`/`digitalWrite`/`digitalRead`), PWM, ADC `analogRead` and
the internal `temperatureC()`, `delay`/`now`, I2C/SPI/UART byte operations, and
`serialReadByte` from USB-CDC input.

#### Scenario: GPIO any pin
- **WHEN** TypeScript runs `pinMode(PC13, 1); digitalWrite(PC13, 0)` (LED is active-low)
- **THEN** the onboard LED turns on

#### Scenario: Read the chip temperature
- **WHEN** TypeScript runs `temperatureC()`
- **THEN** a plausible STM32 die temperature in Celsius is returned

#### Scenario: Host-controlled LED via serial
- **WHEN** the host sends `1`/`0` over serial and the board runs the control program
- **THEN** the LED switches on/off accordingly

### Requirement: DFU flashing
The toolchain SHALL build the Black Pill firmware, convert it to a raw `.bin`,
and flash it over USB DFU with `dfu-util`, with `make` targets and documented
BOOT0 entry.

#### Scenario: Flash over DFU
- **WHEN** the board is in DFU mode (BOOT0 held at reset) and `make blackpill-flash` is run
- **THEN** the firmware is written to `0x08000000` and the board reboots into it
