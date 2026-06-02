## Why

The ESP32 port works (UART console, on-chip TS, WS2812 from TypeScript) but two things are missing: the esp toolchain runs on host-installed tools instead of a reproducible **Podman** container (undocumented), and the headline radio features — **WiFi** and **Bluetooth (BLE HID)** — have no TypeScript surface or firmware. This change adds the container workflow and the radio capability, and expands the TypeScript capability set so a program can use WiFi/BLE/NeoPixel.

## What Changes

- **Containerized esp build/flash (Podman).** A `ports/esp32/Containerfile` pins the RISC-V Rust toolchain + `espflash`; `make esp32c6-image/build/flash/monitor` run inside the container (the device is passed through with `--device`). Host targets remain as `*-host` fallbacks. Documented in the port README.
- **TypeScript capability expansion.** New dialect built-ins with `.d.ts` and tier classification: `neopixel(r,g,b)` (Core — delivered), and the `wifi` and `bluetooth` namespaces (scan/connect/status; BLE-HID send) as recognized capabilities with named diagnostics where a target can't provide them.
- **WiFi + BLE HID.** Implemented on the `no_std` **esp-hal / Embassy** stack: `esp-radio` 0.18 supports the C61 (it takes the chip from `esp-hal` and ships `esp-wifi-sys-esp32c61`), with the `esp-rtos` scheduler; WiFi via esp-radio + `embassy-net`, BLE HID via esp-radio's `bt-hci` + `trouble-host`. The TypeScript `wifi.*`/`bluetooth.*` ops bridge to it. This means the radio profile is an Embassy-async firmware (the prior "masked-interrupts polling loop" model is replaced for that profile). (An earlier draft wrongly said C61 had no Rust radio support — that was based on stale `esp-radio` 0.16/0.17 feature lists.)

## Capabilities

### New Capabilities
- `containerized-esp-build`: reproducible Podman build/flash for the ESP32 ports, with device pass-through.
- `device-radio`: the TypeScript `wifi`/`bluetooth` API surface and its availability/diagnostics, plus the WiFi/BLE-HID firmware track.

## Impact

- `ports/esp32/Containerfile`; Makefile `esp32c6-*` targets become container-first; port README documents both.
- Dialect: `wifi`/`bluetooth` built-ins in `mtsc-resident` (`lower.rs`/`dialect.rs`), new `halop`s, `.d.ts`.
- A second ESP32 firmware profile (ESP-IDF) for the radio track — does not affect the Cortex-M ports or the host engine.
- DIALECT spec gains the `wifi`/`bluetooth` surface; PORTS spec gains the ESP-IDF radio profile + the C61 radio constraint.
