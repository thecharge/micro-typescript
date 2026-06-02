## Context

The ESP32 port (esp-hal `no_std`, RISC-V) has a working UART console, on-chip
TypeScript, and WS2812. Two gaps: the toolchain ran on host tools (no container,
undocumented), and there's no WiFi/BLE. The bench silicon is an **ESP32-C61**
(espflash detects `esp32c61` and refuses a `c6` image).

## Goals / Non-Goals

**Goals:** reproducible Podman build/flash (documented); a TypeScript `wifi`/
`bluetooth`/`neopixel` capability surface; a realistic, honest path to functional
WiFi/BLE HID on the C61.

**Non-Goals:** faking radio on a stack that doesn't support the chip; rewriting
the Cortex-M ports.

## Decisions

**D1 — Podman is the canonical esp toolchain.** `ports/esp32/Containerfile` pins
Rust 1.96 + the `riscv32imac` target + `espflash`. `make esp32c6-build/flash/
monitor` run in the container over the bind-mounted repo; flash/monitor pass the
UART through with `--device` + `--group-add keep-groups`. Host `*-host` targets
remain for quick iteration. *Verified:* the container builds the firmware (21 s)
and flashes the board over `/dev/ttyUSB0`.

**D2 — TypeScript capability surface, capability-gated.** `neopixel(r,g,b)` is a
Core HAL built-in (delivered). `wifi.*` / `bluetooth.*` are defined in the
`.d.ts` and recognized by the dialect; on a build without a radio they produce a
**named** diagnostic/runtime reason (DIALECT §8), never a silent failure. This
keeps the TS surface honest about availability per target.

**D3 — WiFi/BLE on the C61 = the no_std esp-radio/Embassy stack (CORRECTED).**
An earlier draft claimed no Rust radio crate supports the C61; that was wrong —
it relied on `esp-radio` 0.16/0.17 *feature* lists. **`esp-radio` 0.18 takes the
chip from `esp-hal` (which supports `esp32c61`) and ships `esp-wifi-sys-esp32c61`
as a dependency**, so WiFi on the C61 is supported in `no_std` Rust. BLE comes via
`esp-radio`'s `bt-hci` + **`trouble-host`** (which has a HID service). So the
radio firmware stays on the **esp-hal / Embassy** stack (no ESP-IDF needed):
`esp-radio::init` + **`esp-rtos`** (the preemptive scheduler esp-radio requires) +
`embassy` executor; `wifi.*` over `esp-radio`'s WiFi + `embassy-net`;
`bluetooth.*` (BLE HID) over `trouble-host`. Reference: `CarlKCarlK/device-envoy`
lists the C61 with WiFi on exactly this stack.

This **replaces** the firmware's "no interrupts / masked `mstatus`" model: esp-radio
needs interrupts + the `esp-rtos` scheduler, so the radio profile is an
Embassy-async firmware (the console/TS/WS2812 logic moves into an async task).

**Stack versions (verified from the crate graph):** `esp-hal` 1.1.1 + `esp-rtos`
0.3 (has an `esp32c61` feature; provides the scheduler **and** the embassy
executor/time integration, replacing `esp-hal-embassy`) + `embassy-executor`
0.10 + `esp-radio` 0.18 (`esp-wifi-sys-esp32c61`) + `embassy-net` (WiFi) +
`trouble-host` 0.6 (BLE HID). NB: `esp-hal-embassy` 0.9 is **not** usable here —
it has no `esp32c61` feature and pins `embassy-executor` 0.7, which conflicts
with esp-rtos/esp-radio (0.10). The WS2812 bit-bang moves inside a
`critical_section` (interrupts can no longer be masked globally).

**D4 — String-carrying HAL ops for radio.** `wifi.connect(ssid, pw)` /
`bluetooth.sendText(s)` need string arguments, which the current number-only
`HALCALL` can't carry. The radio track adds a small string-passing HAL path
(handle/pointer-based) — designed with the ESP-IDF profile, since that's where
the strings are consumed.

## Risks / Trade-offs

- **ESP-IDF track is a large, separate build** (IDF SDK in the container, a C/Rust
  shim) → staged behind the (delivered) container + TS surface; the no_std
  firmware keeps shipping the non-radio features.
- **C61 Rust radio may land later** → if `esp-wifi`/`esp-radio` add C61, the
  esp-hal profile can host radio and the IDF track becomes optional. The TS API
  is identical either way.

## Migration Plan

1. (Done) Containerfile + container-first make targets + README; TS `neopixel`.
2. Add the `wifi`/`bluetooth` `.d.ts` surface + dialect diagnostics.
3. ESP-IDF radio profile in the container; bridge the HAL ops; implement WiFi
   join + BLE-HID keyboard; verify on the C61.

## Open Questions

- ESP-IDF + Rust integration shape for the radio profile (IDF component wrapping
  the engine vs. Rust `std` esp-idf-hal) — resolved when starting D3.
