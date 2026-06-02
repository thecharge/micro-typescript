## ADDED Requirements

### Requirement: ESP32-C6 firmware runs on-chip TypeScript over CDC
The `esp32c6-devkitc` firmware SHALL build for `riscv32imac-unknown-none-elf`,
enumerate over the C6's native USB Serial/JTAG as a CDC console, compile a
TypeScript program on-chip with `mtsc-resident`, run it on the `mtsc-core`
interpreter using the **tagged** value representation (the C6 has no FPU), and
stream `console.log` output and the program result over the CDC.

#### Scenario: Boots and runs the baked program
- **WHEN** the board is powered and a host opens its USB Serial/JTAG CDC port
- **THEN** the firmware compiles the on-chip TypeScript, runs it, and the console output and result appear on the serial port

#### Scenario: Numeric equivalence on RISC-V
- **WHEN** a numeric program (e.g. `0.1 + 0.2`) runs on the ESP32-C6
- **THEN** the result is identical to the Pico/Black Pill/emulator (`0.30000000000000004`), validating the portable core on a new ISA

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
