## Why

The board must let a developer control hardware (LED brightness via PWM) from **editable TypeScript on the MSC drive**, written as idiomatic TS — a `class` over a built-in PWM API in one file, and an index file that imports it and loops setting brightness. Today the dialect has no functions, classes, member access, multi-file imports, or PWM, so the LED is driven by hardcoded Rust. This change makes the LED a TypeScript-controlled, editable artifact.

## What Changes

- Add **functions** (declaration, call, parameters, return, recursion) to the resident compiler and host front-end.
- Add a **dynamic object model** to the VM: `GET_PROP`/`SET_PROP` by interned name, enabling member access without a static type map.
- Add **classes**: `class`, fields, `constructor`, methods, `new`, `this`, and `obj.method()` dispatch (methods stored as per-instance closures).
- Add **multi-file modules**: `import { X } from "./file"` resolved by reading sibling `.ts` files from the FAT drive and compiling them together.
- Add a **built-in PWM API** (`analogWrite(pin, duty)` intrinsic → `HALCALL PWM_SET`) and a real RP2040 PWM implementation driving GP25 (the LED).
- Ship **two editable TypeScript files** on the MTSCPY drive: `pwmled.ts` (a `PwmLed` class over the PWM API) and `main.ts` (the index: a `while` loop that pulses the LED brightness). Editing either changes the LED behavior.
- Add **documentation**: a top-level `README.md`, a `docs/USAGE.md` guide (flash, edit-on-drive, watch serial), and an on-drive `README.TXT`.

## Capabilities

### New Capabilities
- `pwm-hal`: The PWM HAL operation and RP2040 LED PWM driver controllable from TypeScript.
- `ts-dialect-oop`: Functions, dynamic objects (`GET_PROP`/`SET_PROP`), classes (`new`/`this`/methods), member access, and multi-file imports in the dialect.

### Modified Capabilities
<!-- The base specs live in the unarchived mtsc1-vm-foundation change; tracked there. -->

## Impact

- `crates/mtsc-core` (VM: dynamic objects, prop opcodes), `crates/mtsc-resident` (functions, classes, imports), `crates/mtsc-hal` (PWM op), `crates/mtsc-emu` (PWM mock + tests), `ports/raspberrypi/boards/pico` (RP2040 PWM, two-file load from FAT), `tools/mkfatimg.py` (two files), `examples/`, docs.
