## Why

The "pulsing LED" demo is currently inconsistent and not actually driven by the VM: the Pico breathes via a hardcoded Rust closure in the firmware loop, while the only TypeScript running on the Black Pill is `console.log(777)`. The headline capability of MTSC-1 — *TypeScript running on-chip drives the hardware* — is therefore never demonstrated for the LED, and the two boards behave differently. A single TypeScript program should produce a visible breathing LED on both boards.

## What Changes

- Ship one shared TypeScript breathing program as the default `MAIN.TS` on **both** boards' drives: a continuous duty sweep that calls `analogWrite(LED, duty)`. The pulse logic lives in TypeScript, not in firmware.
- Replace the Black Pill's placeholder `console.log(777); export {};` `MAIN.TS` with that program.
- **BREAKING (spec behavior):** `analogWrite` on the Black Pill's on-board LED (PC13, which has no timer channel) SHALL produce real **software-PWM brightness** instead of a digital on/off threshold, so the same TS program breathes on PC13. The firmware records the last duty written by TS and software-PWMs the pin in its cooperative loop.
- Remove the Rust-level breathing/heartbeat hacks added to both firmwares' main loops; the LED is owned by the running TypeScript program. A minimal "firmware-alive" indicator (if any) must not depend on faking a breath.

## Capabilities

### New Capabilities
- `breathing-led-demo`: The default on-drive TypeScript program that demonstrates a continuous breathing/pulsing on-board LED, identical source on every board, recompiled on-chip and editable from the MSC drive.

### Modified Capabilities
- `stm32-blackpill-hal`: `analogWrite` on the on-board LED (a non-timer pin) changes from a digital threshold to software-PWM brightness, so duty values between 0 and full produce intermediate brightness.

## Impact

- TS/data: `examples/` shared breathing source; the FAT12 disk images for both boards (`tools/mkfatimg.py` inputs) so `MAIN.TS` is the breathing program on each drive.
- Firmware: `ports/stm32/boards/blackpill/src/main.rs` — store TS-set LED duty and software-PWM PC13 in the loop; revert the Rust heartbeat. `ports/raspberrypi/boards/pico/src/main.rs` — revert the `vm.is_none()` Rust heartbeat so the TS program owns GP25.
- Specs: `stm32-blackpill-hal` delta (analogWrite-on-LED behavior); new `breathing-led-demo` spec.
- No engine/VM changes; no new HAL op (reuses `PWM_SET`/`analogWrite`).
