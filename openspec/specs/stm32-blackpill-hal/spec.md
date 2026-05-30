# stm32-blackpill-hal Specification

## Purpose
TBD - created by archiving change stm32-blackpill-port. Update Purpose after archive.
## Requirements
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

#### Scenario: Editable USB drive
- **WHEN** the board is plugged in
- **THEN** a mass-storage drive labelled `MTSCBP` appears with an editable `MAIN.TS`, and a CDC serial console appears, from the one composite USB device

### Requirement: STM32 pin encoding
A pin SHALL be carried to the HAL as a single number encoded as `port * 16 + pin`
(port A = 0, B = 1, …), so the existing single-argument HAL calls work unchanged.
The firmware SHALL split that number back into a port and a bit. The on-board LED
`PC13` SHALL therefore encode to `2 * 16 + 13 = 45`, and SHALL be active-low
(driving it to `0` turns the LED on).

#### Scenario: PC13 encodes to 45
- **WHEN** a program uses the `LED` (or `PC13`) name on the Black Pill
- **THEN** the HAL receives `45`, which the firmware splits into port C, bit 13

#### Scenario: Active-low LED
- **WHEN** TypeScript runs `digitalWrite(LED, 0)`
- **THEN** the on-board LED turns on (and `digitalWrite(LED, 1)` turns it off)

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
- **THEN** a plausible STM32 die temperature in Celsius is returned (internal sensor IN18, STM32 V25/slope formula)

#### Scenario: PWM on a timer pin, threshold elsewhere
- **WHEN** TypeScript runs `analogWrite(PA0, duty)` (PA0 = TIM2_CH1)
- **THEN** PA0 outputs a real PWM signal at that duty; on a non-timer pin such as the LED, `analogWrite` instead thresholds the duty to a digital on/off level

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

