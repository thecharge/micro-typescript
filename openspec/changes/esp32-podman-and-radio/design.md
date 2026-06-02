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

**D3 — WiFi/BLE on the C61 = the ESP-IDF track (the blocker, and the way through).**
No Rust radio crate supports C61: `esp-wifi` 0.15 / `esp-radio` 0.16–0.17 enable
`esp32, c2, c3, c6, h2, s2, s3` — **not** `c61`. ESP-IDF *does* support C61 (it's
what CircuitPython builds for this board). So functional WiFi/BLE is a **second
firmware profile**: an ESP-IDF application (built in the same Podman image, plus
the IDF) that embeds the MTSC-1 engine and bridges the `wifi`/`bluetooth` HAL ops
to IDF's `esp_wifi`/NimBLE (BLE HID). The esp-hal `no_std` firmware stays the
default for console/TS/WS2812 and reports radio as unavailable. *Alternatives
rejected:* esp-hal `esp-wifi` (no C61); pretending a C6 (espflash refuses the
image — the silicon really is C61).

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
