## Context

MTSC-1 compiles TypeScript on-chip and runs it on a cooperatively-stepped VM; `analogWrite(pin, duty)` lowers to `HALCALL PWM_SET`. The Pico's on-board LED (GP25) is on a real PWM slice, so a TS duty sweep already breathes it — but the current visible breath actually comes from a hardcoded Rust closure in the firmware loop, and the Pico's TS program was incidental. The Black Pill's on-board LED is PC13, which has **no timer channel**, so `analogWrite(LED, …)` only thresholded to on/off and its `MAIN.TS` was a placeholder (`console.log(777)`). Net: no board demonstrates a *TypeScript-driven* breathing LED, and the two diverge.

Constraints: `no_std` engine; no panic/unwrap in firmware paths; the VM is stepped in ~6 ms slices inside a loop that also polls USB; `delay()` busy-waits inside the HAL call.

## Goals / Non-Goals

**Goals:**
- One byte-identical TypeScript `MAIN.TS` breathes the on-board LED on both boards, recompiled on-chip and editable from the drive.
- The breathing pattern is defined in TypeScript via `analogWrite(LED, duty)`; firmware provides only a *working* `analogWrite`, not the pattern.
- `analogWrite(LED, …)` on PC13 yields real brightness via software PWM.
- Remove the Rust heartbeat hacks from both firmwares.

**Non-Goals:**
- No engine/VM changes, no new HAL opcode (reuse `PWM_SET`).
- No hardware PWM rewiring of PC13 (it has no timer); no external LED.
- Not changing the Pico's existing real-PWM path for GP25.

## Decisions

**D1 — Pulse logic lives in a shared `MAIN.TS` (+ `pwmled.ts`).** Ship the same `MAIN.TS` (a duty sweep 0→65535→0 calling `analogWrite(LED, duty)`) plus the `PwmLed` module on both drives. Using `LED` (not a numeric pin) lets the on-chip compiler resolve GP25 vs PC13 per board from the board pin map, so the source is identical. *Alternative considered:* inline single-file `MAIN.TS` with no import — rejected because the `PwmLed` module already exists, exercises on-chip modules/OOP, and keeping both files identical across drives is the point.

**D2 — Black Pill `analogWrite(LED)` = software PWM.** `PWM_SET` for the PC13-encoded pin stores the duty in a static (`AtomicU16`/`static mut`) instead of doing an on/off threshold. The main loop, every iteration, drives PC13 from that stored duty using a timestamp-based comparator: `lit = (now_us % CARRIER) < duty * CARRIER / 65536`, written active-low. Timestamp comparison (not edge counting) makes it robust to the loop's variable iteration rate; carrier ~250 Hz is above flicker fusion. *Alternatives:* (a) a hardware timer ISR doing PWM on PC13 — PC13 isn't a timer output, would need a spare timer + GPIO toggle in ISR, more complexity and IRQ surface; (b) keep threshold and breathe a different pin (PA0, real PWM) — rejected because the *on-board* LED is what the user sees and the demo must use it.

**D3 — Remove both Rust heartbeats; TS owns the LED.** Delete the Pico `if vm.is_none()` breathing closure (GP25 reverts to being driven solely by the TS program's `analogWrite`) and the Black Pill loop's blink/Rust-breath. No firmware-side breath substitute. Before the program starts (brief enumeration window) the LED is simply off; the running TS program is the liveness indicator. This satisfies the proposal's "must not fake a breath."

**D4 — Pace with `delay()` (idiomatic), and make `delay()` keep the LED alive.**
The breathing program holds each brightness step with `delay(ms)` — the natural
way to write it, and the user's explicit preference. The earlier "no `delay()`"
attempt (pacing with a `now()` busy-spin) produced a constant-looking light and
was a mistake. The objection that `delay()` busy-waits and freezes the Black
Pill's software PWM is resolved in firmware: the Black Pill's `delay()` handler
calls the same `service_led_pwm()` the main loop does, so the LED is reproduced
at its held brightness for the whole delay. The Pico needs nothing here — GP25's
hardware PWM holds its duty across the busy-wait. *Trade-off:* a busy-wait
`delay()` still starves USB polling for its duration; with short steps (~8 ms)
the drive stays usable. A fully cooperative `delay()` (yield to the main loop,
resume after the deadline) is the spec-pure fix and is noted as follow-up.

**D5 — Deploy by writing to the drive, not by reflashing.** Both boards persist
their drive image to internal flash and, on boot, *load the persisted image*
(seeding the firmware-baked image only when flash is blank/foreign). So
reflashing firmware does **not** change `MAIN.TS` — the old program persists
(this is why the Black Pill kept `console.log(777)`). Deployment therefore writes
the new `MAIN.TS` to the mounted MSC drive; the firmware's hash-change detector
then persists it and auto-reloads. Flashing firmware is only for firmware-logic
changes (here, the Black Pill `delay()` fix).

## Risks / Trade-offs

- **Software PWM jitter if the loop stalls** (e.g. a long compile, flash save, or `delay()`): PC13 brightness wobbles or holds. → Keep the breathing program `delay()`-free; flash save only happens on a debounced real edit; the compile runs before the program loop. Acceptable for a demo-class indicator.
- **Breath speed is throughput-dependent**, not wall-clock. → Choose a step size that breathes at a pleasant rate at the current ~6 ms slice cadence; it's user-editable from the drive (a feature, not a defect).
- **Two-file drive (MAIN.TS + pwmled.ts) must stay in sync across both disk images.** → Generate both drives from the same source files in `tools/mkfatimg.py`; one source of truth in `examples/`.
- **Reverting the Pico heartbeat means a brief dark LED during enumeration.** → Acceptable; enumeration is ~1 s and the spec assigns LED ownership to the TS program.

## Migration Plan

1. Land shared TS source + both disk images, firmware changes behind the existing `PWM_SET` op (no protocol change).
2. Build both firmwares; flash Pico (UF2) and Black Pill (DFU).
3. Rollback = `git revert` of this change; no persisted on-device state depends on it (drives reseed from the baked image on next blank/foreign flash).

## Open Questions

- Final breath step/peak values for a pleasant ~1–2 s cycle at the current slice cadence — tune on hardware during apply.
