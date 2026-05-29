## Why

The board can drive PWM from TypeScript, but the rest of the hardware (GPIO
read/write, ADC, I2C, SPI, UART, delay) is not reachable from TypeScript, there
is no `.d.ts` for editor help, and the documentation is thin. A developer needs
the **whole HAL** callable from TS, types for their editor, and clear,
example-driven docs to actually build things.

## What Changes

- Expand the **HAL trait** to the full surface: GPIO configure/set/get, ADC
  read, PWM, I2C byte write/read, SPI transfer, UART byte write, delay, `now`.
- Add **TypeScript built-ins** for every HAL operation: `pinMode`,
  `digitalWrite`, `digitalRead`, `analogWrite`, `analogRead`, `delay`,
  `i2cWriteByte`, `i2cReadByte`, `spiTransfer`, `uartWriteByte`.
- Make **MockHal** record/serve every operation; surface the traces in the
  emulator result; add an emulator test for each HAL built-in.
- Add **strings**: string literals print via `console.log`, and `+`
  concatenates (with number/bool coercion).
- Ship a developer **`mtsc.d.ts`** declaring every built-in + a per-board pins
  module, plus a `tsconfig` for editor support.
- Implement the RP2040 device side for GPIO/PWM/ADC (real) and I2C/SPI/UART
  (recorded; wiring to silicon is follow-up), all behind the HAL trait.
- Write **extensive, plain-language documentation** with **mermaid diagrams**:
  a simple README, an architecture overview, a HAL reference with an example
  per peripheral, the development process, and the full dialect reference.
- Add a `.gitignore` and per-HAL example `.ts` files.

## Capabilities

### New Capabilities
- `hal-builtins`: The full set of HAL operations exposed as TypeScript built-ins, with MockHal + emulator coverage and the developer `.d.ts`.
- `ts-strings`: String literals, `console.log` of strings, and string `+` concatenation with coercion.
- `developer-docs`: Plain-language, diagram-rich documentation (README, architecture, HAL reference with per-peripheral examples, dev process, dialect).

## Impact

- `crates/mtsc-core` (HAL op ids, string concat + console string path), `crates/mtsc-hal` (full trait + MockHal), `crates/mtsc-resident` (HAL built-ins, string literal lowering), `crates/mtsc-emu` (traces + tests), `ports/raspberrypi/boards/pico` (device HAL impls), `tools/` (.d.ts emit), `examples/`, `docs/`, `.gitignore`, `README.md`.
