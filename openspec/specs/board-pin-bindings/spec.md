# board-pin-bindings Specification

## Purpose
TBD - created by archiving change stm32-blackpill-port. Update Purpose after archive.
## Requirements
### Requirement: Per-board pin-name constants
The resident compiler SHALL resolve board pin names (e.g. `LED`, `PC13`, `PA0`)
from a per-board pin map passed in at compile time, rather than a single
hard-coded set. `compile_with_board(src, resolver, &BoardPins)` SHALL be the
entry point; `compile` SHALL behave as today (numbers only / empty map).

#### Scenario: Black Pill pins resolve to its encoding
- **WHEN** a program is compiled with the Black-Pill board map and uses `LED` and `PC13`
- **THEN** both resolve to the Black Pill's encoding (PC13 = port C, pin 13)

#### Scenario: Pico pins unchanged
- **WHEN** a program is compiled with the Pico board map and uses `LED`
- **THEN** `LED` resolves to 25 as before

#### Scenario: Unknown name without a map is a named error
- **WHEN** a program uses `LED` compiled with no board map
- **THEN** it fails with `undefined variable 'LED'` (not a silent default)

### Requirement: Emulator board presets and developer types
The emulator SHALL expose board presets (`pico`, `blackpill`) so a program for a
given board compiles and runs on the host, and the project SHALL ship a
`blackpill.d.ts` declaring the Black Pill pin names alongside the HAL built-ins.

#### Scenario: Run a Black-Pill program on the emulator
- **WHEN** a Black-Pill program using `digitalWrite(LED, 0)` is run on the emulator with the `blackpill` preset
- **THEN** it compiles and the HAL call is recorded for the LED's encoded pin

#### Scenario: Editor sees Black Pill pins
- **WHEN** a developer includes `blackpill.d.ts`
- **THEN** `PC13`, `PA0`, …, and `LED` are typed

