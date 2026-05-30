## Why

MTSC-1 runs on the RP2040 (Pico) today, but the whole point of the ports
architecture is that the engine, dialect, and toolchain are portable. A second,
*different* chip proves that. The **STM32F411 "Black Pill"** is a great second
target: a Cortex-M4 **with an FPU** (so it uses the NaN-box value representation,
exercising the cross-representation guarantee on real silicon), 512 KB flash /
128 KB RAM, USB OTG, and a stock **DFU** bootloader (flash with `dfu-util`, no
extra hardware). Adding it forces us to make the board pin bindings per-board
(not hard-coded to the Pico) and to implement a full second HAL.

## What Changes

- Add a **`stm32` port** and a **`blackpill` board** under
  `ports/stm32/boards/blackpill`, building for `thumbv7em-none-eabihf` with the
  **NaN-box** value representation.
- Implement the **full STM32F411 HAL** behind the same `HALCALL` ops: GPIO by
  `(port,pin)` for any pin, PWM (the PC13 LED via a timer), ADC + the internal
  **temperature sensor**, `delay`/`now`, I2C/SPI/UART, and `serialReadByte` from
  USB-CDC input.
- Bring up **USB on the STM32** (OTG FS) as a composite **MSC drive + CDC
  serial** (via `synopsys-usb-otg` + `usb-device` + `usbd-storage`/`usbd-serial`),
  reusing the on-chip TypeScript compile-on-save + VM-stepping loop and the
  FAT12 RAM disk.
- **Core/binding change:** make the resident compiler's **board pin constants
  per-board** (a pin map passed in), with STM32 names (`PC13`, `PA0`…, and
  `LED`=PC13) and a `blackpill.d.ts`; add board presets so the **emulator** can
  compile/run a Black-Pill program too.
- Add **STM32 flashing**: build → `llvm-objcopy` → `.bin` → `dfu-util` (DFU via
  BOOT0), plus an optional ST-Link/`probe-rs` path; new `make` targets and docs.
- Encode STM32 pins as `port*16 + pin` so the existing single-argument HAL calls
  carry them; MockHal/emulator stay board-agnostic (they just see the number).

## Capabilities

### New Capabilities
- `stm32-blackpill-hal`: The STM32F411 firmware and HAL — USB MSC+CDC, GPIO/PWM/ADC/temperature/delay/I2C/SPI/UART, on-chip compile, and DFU flashing.
- `board-pin-bindings`: Per-board pin-name constants in the compiler (and emulator presets) plus per-board `.d.ts`, replacing the hard-coded Pico pins.

### Modified Capabilities
<!-- Base HAL/dialect specs live in the foundation + archived changes; this builds on them. -->

## Impact

- New crates/dirs: `ports/stm32/boards/blackpill` (firmware, its own workspace,
  `thumbv7em-none-eabihf`, NaN-box), `board.toml`, `pins.csv`.
- `crates/mtsc-resident`: pin constants become a passed-in map
  (`compile_with_board`); `crates/mtsc-emu`: board presets for tests.
- `ts/types/blackpill.d.ts`, `examples/` (a Black-Pill blink), `Makefile`
  (`blackpill-*` targets), `docs/USAGE.md`/`docs/HAL.md`/`docs/DEVELOPMENT.md`
  (the new board + DFU flashing).
- Verifies the shared crates build for an FPU target and that NaN-box runs on
  hardware (cross-rep equivalence, already host-tested).
- Depends on `stm32f4xx-hal`, `synopsys-usb-otg`, `usb-device`,
  `usbd-storage`/`usbd-serial`, `dfu-util`, `llvm-objcopy` (all available).
