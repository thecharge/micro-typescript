## 1. Shared TypeScript breathing program

- [x] 1.1 Edit `examples/main.ts` to drive the LED by board-pin name: `new PwmLed(LED)`, so the same source resolves to GP25/PC13 per board.
- [x] 1.2 **Pace the sweep with `delay()`** (idiomatic; `delay(8)` per `step=512`, ~2 s breath), clamp duty to `[0,max]`. The earlier `now()`-spin attempt looked constant and was reverted. ≤ one 512 B FAT cluster (392 B).
- [x] 1.3 Confirm `examples/pwmled.ts` (the `PwmLed` class over `analogWrite`) is unchanged and shipped on both drives.

## 2. Both drives ship the identical breathing program

- [x] 2.1 `tools/mkfatimg.py` blackpill profile now uses the same `examples/main.ts` as the Pico (dropped `blackpill-main.ts` as default `MAIN.TS`).
- [x] 2.2 Updated `BLACKPILL_README` to describe the breathing demo.
- [x] 2.3 Regenerated both images; `MAIN.TS` (447 B) and `PWMLED.TS` each ≤ one 512 B cluster.

## 3. Black Pill firmware: software-PWM the on-board LED

- [x] 3.1 Added `LED_DUTY: AtomicU16` + `LED_PWM_ACTIVE: AtomicBool`.
- [x] 3.2 `pwm_apply` LED branch stores duty + sets active flag (no longer thresholds); PA0/other paths unchanged.
- [x] 3.3 `GPIO_SET` clears the active flag for the LED pin (so `digitalWrite(LED)`/serial host-control still works).
- [x] 3.4 Factored a `service_led_pwm()` helper (`(now_us % 4000) < duty*4000/65536`, active-low, ~250 Hz); the main loop calls it.
- [x] 3.5 **`delay()` calls `service_led_pwm()` inside its busy-wait** so a delay-paced LED keeps fading instead of freezing (the fix that lets the breathing program use `delay()`).
- [x] 3.6 Removed the Rust blink/breath heartbeat block and the unused `led`/`last_blink_us`.

## 4. Pico firmware: TS owns the LED

- [x] 4.1 Removed the Rust breathing closure; GP25 driven solely by the TS program's `analogWrite` (hardware PWM).
- [x] 4.2 Regenerated `ports/raspberrypi/boards/pico/disk.img` with the `LED` breathing `MAIN.TS`.

## 5. Build, flash, verify

- [x] 5.1 `make firmware` and `make blackpill-firmware` build clean; clippy clean for the changed code (2 pre-existing `fat12.rs` warnings unrelated).
- [x] 5.2 Emulator proof: `crates/mtsc-emu/tests/breathing_led.rs` runs each board's real `disk.img` through `run_volume` and asserts a **smooth, delay-paced** fade — full range, no jump > one step, ≥60 distinct levels, and `delay_total_ms ≈ steps × 8 ms` (each step is held). Both pass; full `mtsc-emu` suite green. (The `now()`-tick scaffolding from the prior attempt was reverted.)
- [~] 5.3 **Deploy via the drive, not reflash** (D5 — persistence keeps the old image otherwise). **Pico**: firmware flashed; write the new `MAIN.TS` to `MTSCPY-PICO` → auto-reload. **Black Pill**: needs a DFU flash (for the `delay()`-PWM fix) + NRST, then write `MAIN.TS` to `MTSCPY-PILL`. Hardware steps require the user (DFU/NRST).
- [ ] 5.4 Confirm the visible breath on both boards, and that editing `step`/`delay` on the drive changes the speed. (User, on hardware.)

## 6. Docs & spec hygiene

- [x] 6.1 Updated `BLACKPILL_README` (was "blinks the on-board LED"); no Rust-heartbeat claims remain in firmware comments.
- [ ] 6.2 Run full `mtsc ci`; `openspec validate ts-breathing-led` already passes.
