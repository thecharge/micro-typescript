## 1. Port scaffolding

- [x] 1.1 Create `ports/esp32/boards/esp32c6-devkitc/` crate depending on `esp-hal` (esp32c61), `esp-alloc`, `esp-backtrace`, `esp-println` (uart), `esp-bootloader-esp-idf`, the `esp32c61` PAC, and `mtsc-core`/`mtsc-value` (`tagged`) + `mtsc-resident`.
- [x] 1.2 `.cargo/config.toml` (target `riscv32imac-unknown-none-elf`, `-Tlinkall.x`); added to the root workspace `exclude`. Retain the ESP-IDF app descriptor (`black_box(&ESP_APP_DESC)` — the macro lacks `#[used]`).
- [x] 1.3 Builds and boots (`espflash flash` over the CP210x; ESP-IDF bootloader loads the app).

## 2. Core: on-chip compile + interpret over UART

- [x] 2.1 `EspHal` `Host<Tagged>`: `console.log` → UART via `esp-println`; `now`/`delay` via the systimer; `WS2812` → drive the LED.
- [x] 2.2 Baked default program: `console.log(0.1 + 0.2)` + a WS2812 colour cycle, compiled on-chip with `mtsc-resident::compile`.
- [x] 2.3 VM stepped in bounded slices; output + `=> result` streamed. **Verified on hardware:** `0.30000000000000004`, loop sum `45`. (esp-hal has no C61 USB-JTAG driver, so I/O is UART0; the native-USB path was the dead end.)

## 3. Serial loader

- [x] 3.1 Read UART0 RX FIFO (raw PAC); on Ctrl-D (0x04) recompile + re-run. **Verified:** uploaded a program over UART, recompiled on-chip, ran it (`123+4 → 127`).
- [x] 3.2 Compile error → named message over UART; previous program kept.

## 4. WS2812 from TypeScript

- [x] 4.1 Engine: `halop::WS2812` (op 17) + `neopixel(r,g,b)` intrinsic (lowers to `0xRRGGBB`); `.d.ts` declaration; emulator test (`neopixel_lowers_to_ws2812`).
- [x] 4.2 Firmware: bit-bang the WS2812 on GPIO8 (cycle-timed via `mcycle` at a fixed 160 MHz, interrupts masked). **Verified:** `neopixel(60,0,60)` drives the LED.

## 5. Build, flash, verify

- [x] 5.1 `make esp32c6-firmware` builds clean for `riscv32imac`; host workspace + engine tests still green.
- [x] 5.2 `make esp32c6-flash`/`-monitor`/`-run`/`-push` over the CP210x UART; `tools/esp32c6_push.py` upload helper.
- [x] 5.3 Hardware: console banner, `0.1+0.2 => 0.30000000000000004`, sum `45`, serial-upload recompile/run, WS2812 colour from TS — all confirmed.

## 6. Docs & spec

- [x] 6.1 Port `README.md` (UART rationale, build/flash, `neopixel`, edit-and-run, HID/persistence constraints).
- [x] 6.2 `openspec validate esp32c6-port`.

## 7. Follow-ups (out of scope here)

- [ ] 7.1 **BLE HID** — USB HID is impossible on this chip (no USB-OTG; CircuitPython sets `CIRCUITPY_USB_HID=0`). HID requires a BLE stack.
- [ ] 7.2 **Flash persistence** of an uploaded program (survive reset), as on the Pico/Black Pill.
- [ ] 7.3 Add the ESP32 family to the PORTS spec / repo map.
