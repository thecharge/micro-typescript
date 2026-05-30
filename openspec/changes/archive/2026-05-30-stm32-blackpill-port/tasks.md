## 1. Per-board pin bindings (host-only, testable now)

- [x] 1.1 Add a `BoardPins` type (name→f64 map) and `compile_with_board(src, resolver, &BoardPins)` to `mtsc-resident`; refactor `board_const` to look up the passed map. `compile`/`compile_with_resolver` keep current behavior with an empty map (numbers still work; unknown names → `undefined variable '<name>'`).
- [x] 1.2 Add board preset maps: `pins::pico()` (LED=25, A0=26, A1=27, A2=28) and `pins::blackpill()` (LED=45/PC13, PA0..PA15=0..15, PB0..=16.., PC0..=32.., PH0/PH1, plus A0=PA0 etc.).
- [x] 1.3 Emulator: add `run_source_for(src, board, hal)` / a board enum so tests can compile+run a Black-Pill program; keep `run_source` defaulting to no board map.
- [x] 1.4 Tests: Pico `LED`→25 unchanged; Black-Pill `LED`/`PC13`→45; unknown name without a map errors with `undefined variable`. Cross-rep `run_source_both` still passes for a Black-Pill program.
- [x] 1.5 Update `ports/raspberrypi/boards/pico` to call `compile_with_board(.., pins::pico())` (no behavior change) so both firmwares use the same entry point.

## 2. Engine builds for the STM32 target

- [x] 2.1 `cargo check` the shared crates (`mtsc-value`/`mtsc-core`/`mtsc-mem`/`mtsc-resident`) for `thumbv7em-none-eabihf` with the `nanbox` feature; fix any std-float/`no_std` slips (use `libm`, no `fract`). — checks clean, no slips.
- [x] 2.2 Add `ports/stm32/boards/blackpill` crate skeleton (its own workspace/`Cargo.toml`, `.cargo/config.toml` target `thumbv7em-none-eabihf`, `memory.x` for STM32F411CE 512K/128K, `cortex-m`/`cortex-m-rt`/`stm32f4xx-hal`/`embedded-alloc` deps, NaN-box feature on the engine). — builds; text 117K / bss 81K.
- [x] 2.3 `board.toml` + `pins.csv` for the Black Pill (caps: gpio/pwm/adc/temp/i2c/spi/uart/usb-msc/usb-cdc); confirm `xtask caps` accepts it. — `caps` emits `repr-nanbox, tier-core, fpu, resident-compiler`.

## 3. Bring-up: clocks + CDC + on-chip compile (prove a program runs)

- [x] 3.1 Clock init: HSE (`HSE_HZ` const, default 25 MHz) → PLL, sysclk 96 MHz, **USB 48 MHz** (`require_pll48clk`); FPU via hard-float target; `embedded-alloc` 48 KiB heap.
- [x] 3.2 USB OTG FS via `synopsys-usb-otg` (`stm32f4xx-hal::otg_fs`) + `usb-device` + `usbd-serial`; TIM5 free-running 1 MHz counter for `now`/`delay`.
- [x] 3.3 Port the compile-on-save + cooperative VM-step loop (reuse from Pico) with `pins::blackpill()`; ship a default `MAIN.TS`; stream `console.log` to CDC. (On-silicon verify of the `0.1+0.2` NaN-box print is part of 8.2 — host cross-rep test already passes.)

## 4. STM32 HAL

- [x] 4.1 GPIO host (`gpio.rs`): decode `port=enc>>4`, `bit=enc&15`; `pinMode` (MODER/PUPDR), `digitalWrite` (BSRR), `digitalRead` (IDR) across GPIOA..GPIOH via registers.
- [x] 4.2 ADC (`adc.rs`): `analogRead` on ADC1 channels (PA0–7, PB0/1, PC0–5) by register single-conversion; `temperatureC()` from internal sensor (IN18) with the STM32 V25/slope formula.
- [x] 4.3 PWM: `analogWrite` drives real PWM on PA0/TIM2_CH1; on PC13 (LED, active-low) and other pins it thresholds to GPIO on/off. Documented in HAL.md.
- [x] 4.4 `serialReadByte`: buffers USB-CDC RX into the host, same contract as the Pico.
- [x] 4.5 I2C/SPI/UART byte ops (`bus.rs`) at register level on the default pins (I2C1 PB6/PB7, SPI1 PA5/PA6/PA7, USART1 PA9/PA10). Standard blocking sequences; on-silicon timing verified in 8.2.

## 5. USB mass-storage drive (edit-on-drive)

- [x] 5.1 `usbd-storage` (SCSI/BBB) added as a second USB class → composite **MSC + CDC** (`composite_with_iads`); FAT12 RAM disk + `fat12` reader + SCSI handler reused from the Pico (copied; shared-crate factoring deferred).
- [x] 5.2 Drive image built + validated with `fsck.fat` (label MTSCBP, 4 files, clean); end-to-end enumerate/edit/recompile verify is part of 8.2.

## 6. Flashing (DFU) + tooling

- [x] 6.1 `Makefile` targets `blackpill-disk`/`-firmware`/`-bin` (`llvm-objcopy -O binary`)/`-flash` (`dfu-util -a 0 -s 0x08000000:leave -D …`)/`-flash-stlink` (`probe-rs run --chip STM32F411CEUx`)/`-monitor`/`-push`. `make blackpill-bin` produces a 120 KB `.bin`.
- [x] 6.2 Document BOOT0 DFU entry and the 25 vs 8 MHz HSE variant in `docs/USAGE.md` (with a mermaid diagram); `dfu-util` present at `/usr/bin/dfu-util`.

## 7. Bindings, examples, docs

- [x] 7.1 `ts/types/blackpill.d.ts`: Black-Pill pin constants (`PC13`, `PA0`…, `LED`) + the HAL built-ins.
- [x] 7.2 Examples: `examples/board/blackpill-blink.ts` + `blackpill-main.ts` (on the drive) and `examples/host/blackpill-control.js` (send `1`/`0` to switch the LED, `t` for temperature). A test compiles the shipped examples for the board.
- [x] 7.3 Docs (plain words + mermaid): Black Pill + DFU in `docs/USAGE.md`; STM32 pin encoding + what-runs-where in `docs/HAL.md`; `ports/stm32` layout + per-board pins in `docs/ARCHITECTURE.md`/`docs/DEVELOPMENT.md`; README board list updated; `.gitignore` gains `*.bin`.

## 8. Verify & gate

- [x] 8.1 `cargo test --workspace` green (incl. board-pin tests + cross-rep + example-compile); `cargo fmt --all --check` OK; `cargo clippy` clean (host + firmware); `cargo run -p xtask -- deps` OK; STM32 `cargo check` clean.
- [ ] 8.2 Hardware acceptance (needs the physical board): flash via DFU, edit `MAIN.TS` on the drive, see compile + run + LED control + temperature over serial; then record the verified flow in the memory file. **DEFERRED — no physical Black Pill in this environment.** All software is complete and verified on the host/emulator (cross-representation NaN-box equivalence included); this is an on-silicon acceptance step only and is carried forward as a follow-up.
