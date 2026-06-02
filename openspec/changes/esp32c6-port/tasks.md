## 1. Port scaffolding

- [ ] 1.1 Create `ports/esp32/boards/esp32c6-devkitc/` crate (`Cargo.toml`) depending on `esp-hal` (esp32c6 feature), a panic handler, an allocator, and `mtsc-core`/`mtsc-value` (`tagged`) + `mtsc-resident`.
- [ ] 1.2 Add `.cargo/config.toml` (target `riscv32imac-unknown-none-elf`, esp linker args) and any `rust-toolchain`/build.rs esp-hal needs.
- [ ] 1.3 Confirm it builds an empty `#[main]` that brings up the chip + USB Serial/JTAG.

## 2. Core: on-chip compile + interpret over CDC

- [ ] 2.1 Implement an `EspHal` `Host<Tagged>`: `console.log`/`console_str` → buffer drained to the USB Serial/JTAG; `now`/`delay` via esp-hal timer; GPIO/PWM optional/no-op for v1.
- [ ] 2.2 Bake a default TS program (compute + `console.log`, e.g. `0.1+0.2` and a small loop) and compile it on-chip with `mtsc-resident::compile`.
- [ ] 2.3 Build the VM (tagged), `start(0)`, and step it in bounded slices in the main loop; stream output + the `=> result` banner over CDC.

## 3. Serial loader

- [ ] 3.1 Read CDC input into a source buffer; on the end sentinel, recompile + re-run (replace the running module).
- [ ] 3.2 On compile error, print a named error over CDC and keep the previous program; never hang/reset-loop.

## 4. Build, flash, verify

- [ ] 4.1 `make esp32c6-firmware` builds clean for `riscv32imac`.
- [ ] 4.2 `make esp32c6-flash`/`-monitor` flash + monitor over USB Serial/JTAG with `espflash`.
- [ ] 4.3 On hardware: confirm the banner + baked program output on the CDC, and `0.1+0.2 => 0.30000000000000004` (cross-ISA numeric equivalence).
- [ ] 4.4 Upload a new program over serial; confirm recompile + run; confirm a bad program reports a named compile error without hanging.

## 5. Docs & spec

- [ ] 5.1 Add the ESP32 family to the PORTS spec / repo map; document the `make` targets and the no-MSC serial-loader workflow.
- [ ] 5.2 `openspec validate esp32c6-port`.
