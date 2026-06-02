## 1. Containerized esp build/flash (Podman)

- [x] 1.1 `ports/esp32/Containerfile` pinning Rust 1.96 + `riscv32imac` + `espflash`.
- [x] 1.2 Make targets `esp32c6-image/build/flash/monitor` run in the container (bind-mount repo; `--device` + `--group-add keep-groups` for the UART); `*-host` fallbacks kept.
- [x] 1.3 **Verified:** `make esp32c6-build` compiles the firmware in the container (21 s); `make esp32c6-flash` flashes the C61 over `/dev/ttyUSB0` from the container.
- [x] 1.4 Document the workflow in the port README.

## 2. TypeScript capability surface

- [x] 2.1 `neopixel(r,g,b)` Core built-in + `.d.ts` + emulator test (delivered in `esp32c6-port`).
- [ ] 2.2 Add the `wifi` API to `.d.ts` (`connect`, `status`, `ip`) and recognize it in the dialect.
- [ ] 2.3 Add the `bluetooth` API to `.d.ts` (`startHid`, `sendKey`/`sendText`) and recognize it in the dialect.
- [ ] 2.4 On a no-radio build, `wifi.*`/`bluetooth.*` produce a **named** unavailability diagnostic/runtime reason (DIALECT §8); add negative conformance tests.

## 3. WiFi / BLE HID firmware (ESP-IDF track for the C61)

- [ ] 3.1 ESP-IDF profile in the Podman image (add the IDF SDK / `esp-idf` build) for `esp32c61`.
- [ ] 3.2 Host the MTSC-1 engine in an ESP-IDF app; bridge the radio HAL ops (string-carrying path, D4).
- [ ] 3.3 `wifi.connect/status/ip` over IDF `esp_wifi`; verify joining a network from TypeScript.
- [ ] 3.4 `bluetooth.startHid/sendText` as a BLE-HID keyboard over NimBLE; verify a paired host receives keystrokes.

## 4. Specs & docs

- [ ] 4.1 DIALECT spec: add the `wifi`/`bluetooth`/`neopixel` surface + availability rules.
- [ ] 4.2 PORTS spec: add the ESP-IDF radio profile and the C61 Rust-radio constraint.
- [x] 4.3 `openspec validate esp32-podman-and-radio`.
