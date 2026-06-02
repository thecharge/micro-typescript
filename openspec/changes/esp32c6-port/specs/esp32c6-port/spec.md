## ADDED Requirements

### Requirement: ESP32-C6/C61 firmware runs on-chip TypeScript over UART
The `esp32c6-devkitc` firmware SHALL build for `riscv32imac-unknown-none-elf`,
do console + program I/O over **UART0** (GPIO16 TX / GPIO17 RX — the board's
USB-to-UART/CP210x port; the chip's native USB Serial/JTAG has no esp-hal driver
for this silicon), compile a TypeScript program on-chip with `mtsc-resident`,
run it on the `mtsc-core` interpreter using the **tagged** value representation
(no FPU), and stream `console.log` output and the program result over the UART.

#### Scenario: Boots and runs the baked program
- **WHEN** the board is powered and a host opens the UART (CP210x) serial port
- **THEN** the firmware compiles the on-chip TypeScript, runs it, and the console output and result appear on the serial port

#### Scenario: Numeric equivalence on RISC-V
- **WHEN** a numeric program (e.g. `0.1 + 0.2`) runs on the ESP32-C6/C61
- **THEN** the result is identical to the Pico/Black Pill/emulator (`0.30000000000000004`), validating the portable core on a new ISA

### Requirement: TypeScript controls the on-board WS2812 RGB LED
The dialect SHALL provide a built-in `neopixel(r, g, b)` (each 0..255) that
lowers to a single `HALCALL` (op `WS2812`) encoding the colour as `0xRRGGBB`.
The firmware SHALL drive the board's on-board WS2812 (GPIO8) to that colour, so
the LED's colour/pattern is defined in TypeScript.

#### Scenario: TypeScript sets the LED colour
- **WHEN** a TypeScript program calls `neopixel(60, 0, 60)`
- **THEN** the firmware drives the WS2812 on GPIO8 to that colour (magenta)

#### Scenario: neopixel lowers to one HAL call
- **WHEN** source calls `neopixel(255, 128, 64)`
- **THEN** the compiler emits one `HALCALL WS2812` with the argument `255*65536 + 128*256 + 64`

### Requirement: Serial loader for editing the program
Because the C6 has no USB mass-storage, the firmware SHALL accept replacement
TypeScript source over the CDC: the host sends source terminated by a sentinel,
and the firmware recompiles and re-runs it without reflashing. A compile error
SHALL be reported over the CDC (named, not a crash) and leave the previous
program runnable.

#### Scenario: Upload and run new source
- **WHEN** the host sends a new TypeScript program over the CDC followed by the end sentinel
- **THEN** the firmware recompiles it on-chip and runs it, streaming the new output

#### Scenario: Compile error is surfaced, not fatal
- **WHEN** the uploaded source has a dialect/parse error
- **THEN** the firmware prints a named compile error over the CDC and does not hang or reset-loop

### Requirement: Build and flash over USB Serial/JTAG
The toolchain SHALL build the firmware and flash + monitor it over the same USB
Serial/JTAG with `espflash` (no external debug probe), exposed as `make`
targets.

#### Scenario: Flash without a probe
- **WHEN** `make esp32c6-flash` is run with the DevKitC connected on USB-C
- **THEN** `espflash` writes the firmware over USB Serial/JTAG and the board boots into it
