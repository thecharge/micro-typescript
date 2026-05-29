## 1. VM: dynamic objects

- [x] 1.1 Add named-property storage to `HeapObject::Object` and implement `GET_PROP`/`SET_PROP` by interned string id
- [x] 1.2 Unit-test prop round-trip in the interpreter

## 2. Dialect: functions

- [x] 2.1 Refactor lowering to a shared constant pool + multiple prototypes + function table
- [x] 2.2 Parse `function` declarations; lower calls via `CLOSURE`+`CALL`; params, return, recursion
- [x] 2.3 Emulator tests for functions/recursion

## 3. Dialect: classes & member access

- [x] 3.1 Parse `class` (fields, constructor, methods), `new`, `this`, `obj.prop`, `obj.method()`
- [x] 3.2 Lower classes to dynamic objects with per-instance method closures
- [x] 3.3 Emulator tests for classes

## 4. PWM

- [x] 4.1 Add `PWM_SET` halop + `analogWrite` intrinsic in the compiler
- [x] 4.2 MockHal records PWM writes; emulator test
- [x] 4.3 RP2040 PWM driver on GP25 honoring `PWM_SET`

## 5. Multi-file on the drive

- [x] 5.1 Resident import resolver: read sibling `.ts` from FAT, compile together
- [x] 5.2 Ship `pwmled.ts` (class) + `main.ts` (index loop) in the FAT image
- [x] 5.3 Firmware loads + compiles both, runs the LED pulse loop

## 6. Docs

- [x] 6.1 Top-level `README.md`
- [x] 6.2 `docs/USAGE.md` (flash, edit-on-drive, watch serial, edit brightness)
- [x] 6.3 On-drive `README.TXT` updated for the two-file PWM example

## 7. Verify

- [x] 7.1 Emulator: the two-file PWM program runs and records PWM writes
- [x] 7.2 Hardware: flash, edit brightness on the drive, observe LED + serial
