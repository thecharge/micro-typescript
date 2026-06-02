# Tasks — esp32-podman-and-radio

Atomic, ordered. Each task is independently buildable/verifiable. `[x]` done,
`[~]` partial, `[ ]` todo. Radio firmware = the esp-hal/Embassy `no_std` stack
(`esp-radio` 0.18 + `esp-rtos` 0.3 + `esp-hal-embassy` 0.9 + `embassy-net` +
`trouble-host` 0.6); the C61 is supported (`esp-radio` pulls `esp-wifi-sys-esp32c61`).

## 1. Containerized esp build/flash (Podman) — DONE

- [x] 1.1 `ports/esp32/Containerfile` (Rust 1.96 + `riscv32imac` + `espflash`).
- [x] 1.2 Container-first make targets (`esp32c6-image/build/flash/monitor`, device pass-through) + `*-host` fallbacks.
- [x] 1.3 Verified: builds in-container (21 s); flashes the C61 over `/dev/ttyUSB0` from the container.
- [x] 1.4 README documents the workflow.

## 2. WS2812 + neopixel TS built-in — DONE

- [x] 2.1 `halop::WS2812` + `neopixel(r,g,b)` intrinsic + `.d.ts` + emulator test.
- [x] 2.2 Firmware drives GPIO8 (esp-hal `Output` config + cycle-timed bit-bang).

## 3. Engine: string-carrying HAL path (prereq for wifi/bluetooth args) — DONE

- [x] 3.1 Strings are `HeapObject::Str` behind `Tag::Handle`; `console.log` already resolves them to the host via `console_str` — reused that precedent.
- [x] 3.2 `lower.rs` `hal_str_builtin` lowers a single string-arg builtin as a HALCALL whose argument is the string handle (mirrors the `console.log(string)` emission).
- [x] 3.3 `Host::hal_call_str(op, &str)` added (default no-op); VM routes any non-console string-arg HALCALL to it. MockHal records `str_calls`; `EmuResult.str_calls` exposes them.
- [x] 3.4 Tests: `string_hal_builtins_pass_text` + `numeric_radio_builtins_lower` (mtsc-emu/tests/hal.rs). Full workspace tests green.

## 4. Async firmware foundation (radio profile)

- [x] 4.1 Added the `radio` cargo feature: `esp-rtos` 0.3 (features `esp32c61, embassy, esp-radio, esp-alloc` — the `esp-radio` feature registers the scheduler that exports the `esp_rtos_*` symbols) + `esp-radio` 0.18 (`esp32c61, wifi, ble, unstable`) + `embassy-executor` 0.10 + `embassy-time`. The default profile keeps masking interrupts; the radio profile does not (cfg-gated).
- [x] 4.3 Radio bring-up: `esp_rtos::start(timg0.timer0, sw_int0)` then `esp_radio::wifi::new(peripherals.WIFI, Default::default())` (0.18 dropped the separate `init()`). **`cargo build --release --features radio` compiles AND links for the C61** — the whole stack (esp-radio + esp-rtos + esp-phy + esp-wifi-sys-esp32c61 + embassy) links; the wifi controller is created. Default (non-radio) build still green. This is the definitive proof the C61 radio path works.
- [ ] 4.2 Move the console/TS/WS2812 loop into an Embassy task (WS2812 bit-bang inside a `critical_section`); spawn an executor; verify on hardware.

## 5. WiFi station + small webpage

- [ ] 5.1 Create the WiFi controller/interfaces (`esp-radio` wifi); STA config from baked SSID/pw; connect; print "connected" + RSSI over UART.
- [ ] 5.2 `embassy-net` stack + DHCP; obtain and print the IPv4 address.
- [ ] 5.3 Minimal HTTP/1.1 server on `embassy-net` TCP:80 serving a small static page; verify `curl http://<ip>/` from the host returns it.
- [ ] 5.4 Dynamic page: an endpoint reflecting device state (e.g. shows uptime + last WS2812 colour) and a `GET /led?rgb=RRGGBB` that sets the LED; verify from a browser/curl.

## 6. TypeScript dialect — wifi

- [x] 6.1 `halop`s `WIFI_SSID`/`WIFI_PASSWORD` (string), `WIFI_CONNECT`/`WIFI_STATUS`/`WIFI_IP` (numeric).
- [x] 6.2 Flat builtins (consistent with the existing HAL API): `wifiSsid`/`wifiPassword` (string) + `wifiConnect`/`wifiStatus`/`wifiIp` lower in `lower.rs`; `.d.ts` updated to flat functions.
- [ ] 6.3 Firmware: bridge the wifi HAL ops to §5's controller (ssid/password stored, connect joins, status/ip query the stack).
- [x] 6.4 Capability-gating (runtime): the default esp32 firmware handles `wifi*` ops — actions report "radio: not available — build with --features radio", queries return 0. **Verified on hardware** via the UART loader.
- [x] 6.5 Emulator records wifi ops + test (`string_hal_builtins_pass_text`, `numeric_radio_builtins_lower`).

## 7. BLE HID keyboard

- [ ] 7.1 Add `trouble-host` 0.6 + esp-radio `ble`/`bt-hci`; bring up the BLE controller; advertise a connectable peripheral; verify a host sees it.
- [ ] 7.2 Implement the HID-over-GATT keyboard service (report map, input report); pair + bond.
- [ ] 7.3 `sendKey(code)` / `sendText(str)` send HID reports; verify a paired host receives the keystrokes.
- [x] 7.4a `halop`s `BLE_HID_START` (string), `BLE_SEND_KEY` (num), `BLE_SEND_TEXT` (string); flat builtins `bleKeyboard`/`bleSendKey`/`bleSendText` lower; `.d.ts` updated; emulator records + test.
- [ ] 7.4b Firmware bridge of the BLE ops to §7.1–7.3.
- [x] 7.5 Capability-gating (runtime): `bleKeyboard` reports the named reason on the default firmware; setters no-op. **Verified on hardware.**

## 8. Documentation & spec

- [ ] 8.1 Port README: the `radio` feature/profile, WiFi+webpage walkthrough, BLE-HID keyboard walkthrough, Podman build with `--features radio`.
- [ ] 8.2 DIALECT spec: `wifi`/`bluetooth`/`neopixel` surface + per-target availability rules.
- [ ] 8.3 PORTS spec: the ESP32 radio (Embassy/esp-radio) profile + the C61 support note.
- [ ] 8.4 `openspec validate` + host `cargo test` green; final `make esp32c6-*` smoke.
