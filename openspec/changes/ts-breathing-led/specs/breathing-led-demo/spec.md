## ADDED Requirements

### Requirement: Shared TypeScript breathing-LED program
The default `MAIN.TS` shipped on every board's MSC drive SHALL be a TypeScript program that continuously breathes the on-board LED by sweeping a PWM duty value up and down via `analogWrite(LED, duty)`. The breathing logic SHALL live entirely in TypeScript (no firmware-side heartbeat substitutes for it), use the `LED` board-pin name (resolved per board by the on-chip compiler), and be byte-for-byte identical across boards.

#### Scenario: Same source, both boards
- **WHEN** the identical breathing `MAIN.TS` is present on the Pico drive and on the Black Pill drive
- **THEN** each board compiles it on-chip and the on-board LED visibly fades up and down in a continuous loop

#### Scenario: The TypeScript program owns the LED
- **WHEN** the breathing program is running
- **THEN** the LED brightness is driven by the program's `analogWrite` calls, not by any firmware-internal heartbeat

#### Scenario: Editable from the drive
- **WHEN** the user edits the breathing `MAIN.TS` on the drive (e.g. changes the sweep step or peak duty) and saves
- **THEN** the board recompiles on-chip and the LED breathes at the new speed/brightness without a manual power cycle

### Requirement: The breath is paced to be human-visible
The breathing program SHALL hold each brightness step for a fixed wall-clock time
using `delay()` so a full fade takes on the order of a second or more, rather than
racing through the whole range in microseconds (an imperceptible blur). The board
firmware SHALL keep the on-board LED driven at the held brightness across the
delay (see the `stm32-blackpill-hal` requirement on `delay()` servicing the LED's
software PWM); a hardware-PWM LED (the Pico's GP25) holds its duty across the
delay inherently.

#### Scenario: A full fade is slow enough to see
- **WHEN** the breathing program runs on a board
- **THEN** the LED takes roughly a second or more to go from dark to full and back, producing a visible breath rather than a constant blur

#### Scenario: Each step is held, not raced
- **WHEN** the program sweeps the duty
- **THEN** every brightness step is held for the program's `delay()` interval, so the total delayed time is proportional to the number of steps (the LED dwells at each level)

#### Scenario: Same period on a fast or slow board
- **WHEN** the same program runs on either board
- **THEN** the breath period is governed by the `delay()` totals, so it looks the same on both

### Requirement: Breathing uses the board LED name and PWM intrinsic
The breathing program SHALL reference the LED through the dialect `LED` pin constant and drive brightness through the built-in `analogWrite(pin, duty)` intrinsic, so the same source resolves to GP25 on the Pico and PC13 on the Black Pill without per-board edits.

#### Scenario: LED name resolves per board
- **WHEN** the program uses `LED` and runs on the Pico
- **THEN** the compiler resolves `LED` to GP25 and the PWM drives that pin; on the Black Pill the same `LED` resolves to PC13
