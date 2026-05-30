## Why

Two changes are software-complete but carry one open item each that needs a
**physical board** and, in some cases, a bus device or logic analyzer:

- `stm32-blackpill-port` (archived) — task 8.2 on-silicon acceptance.
- `rp2040-peripheral-hal` (active) — tasks 3.3, 5.2, 6.6 hardware checks.

Right now "verified on hardware" is informal: there is no single, written,
repeatable acceptance procedure with explicit pass/fail criteria, and the
deferred STM32 item is orphaned in the archive. This change captures the
on-silicon acceptance for **both boards** as one normative checklist so that
anyone with the hardware can execute it, sign off, and record the result — and
so the project can honestly state what has and has not been proven on silicon.

This is a **verification** change, not new runtime behavior: the firmware and
HAL already exist. It exists so the remaining hardware work is clear, atomic,
and in one place.

## What Changes

- Add a `hardware-acceptance` capability that defines, per board, the exact
  acceptance steps (flash, edit-and-run on the drive, GPIO, ADC/temperature,
  PWM, bus no-hang, serial control demo) and the requirement that each run is
  **recorded** (board, firmware commit, date, pass/fail per step).
- Provide an atomic, per-step task checklist (`tasks.md`) that an operator with
  a board ticks off; each task is a single observable outcome.
- On completion: record results in the board memory/notes, tick
  `rp2040-peripheral-hal` 3.3/5.2/6.6, and archive this change. The STM32 result
  closes the orphaned 8.2.

## Capabilities

### New Capabilities
- `hardware-acceptance`: A written, repeatable on-silicon acceptance procedure with explicit pass/fail criteria and a recorded result, for the Pico (RP2040) and the Black Pill (STM32F411).

## Impact

- New `openspec/changes/hardware-acceptance/` (this change).
- No source changes — firmware/HAL already implemented. On pass, updates the
  `rp2040-peripheral-hal` checkboxes and the board memory notes.
- **Blocked until hardware is available** (see `tasks.md` for the exact
  hardware/instrument each step needs). Nothing here can be completed on the
  emulator; the emulator already covers the *functional* behavior.
