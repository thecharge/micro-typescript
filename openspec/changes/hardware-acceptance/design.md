## Context

The engine, HAL, USB drive, and bus drivers for both boards are implemented and
pass on the host/emulator. What is unproven is real-silicon behavior: clock/USB
bring-up timing, real pin levels, real ADC/temperature values, and real bus
timing. No host test can cover these.

## Goals / Non-Goals

**Goals:**
- One repeatable acceptance procedure, per board, with explicit pass/fail.
- Atomic steps an operator ticks off with only a board (plus, for buses, a
  cheap I2C/SPI/UART device or a logic analyzer).
- A recorded result (board, firmware commit, date) so "verified" is auditable.

**Non-Goals:**
- New runtime behavior, new HAL ops, or firmware refactors.
- Long-term reliability (soak/OTA/HIL-farm) — that is foundation task 18.3.
- Automating the checklist on a board farm — manual sign-off is enough here.

## Decisions

### D1. One change for both boards
The hardware work for both boards is the same category and needs the same
resource (a board on a bench). Consolidating avoids an orphaned STM32 follow-up
and gives the operator a single document. **Alternative:** per-board changes —
rejected as redundant.

### D2. Minimum equipment, stated per step
Most steps need only the board and the USB cable. The bus steps need a target:
either a known I2C device (e.g. a common sensor at a known address), a SPI
loopback (MOSI→MISO jumper) for `spiTransfer`, a UART loopback (TX→RX jumper),
or a logic analyzer. Where no device is available, the **no-hang** check (the
call returns and the loop keeps running) is the minimum bar.

### D3. Record, don't just tick
Each board gets a recorded result block (board variant, firmware git commit,
date, per-step pass/fail, notes). This is the artifact that lets the README and
specs claim "verified on silicon" honestly.

## Risks / Trade-offs

- [Black Pill crystal variant (25 vs 8 MHz)] → step 1 explicitly covers the
  `HSE_HZ` fix if USB does not enumerate.
- [No bus device on hand] → the no-hang check is always possible; full
  read/write verification is marked "needs device/analyzer" and may stay open.

## Migration Plan

Execute `tasks.md` with a board. On pass: tick `rp2040-peripheral-hal`
3.3/5.2/6.6, record both boards' results in memory, archive this change.

## Open Questions

- Is a logic analyzer available, or only loopback jumpers? Affects how fully the
  bus steps can be signed off (vs. no-hang only).
