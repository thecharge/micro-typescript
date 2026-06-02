## Why

MTSC-1 runs on two Cortex-M boards (Pico, Black Pill) but has no RISC-V port. An ESP32-C6 DevKitC is on the bench, connected over its native USB Serial/JTAG (CDC) on the USB-C port. Porting the engine to it proves the `no_std` core is genuinely portable across ISAs (RISC-V RV32IMAC, no FPU) and gives a third, widely-available target that runs TypeScript on-chip.

## What Changes

- New port `ports/esp32/` with board `esp32c6-devkitc`: a `riscv32imac-unknown-none-elf` firmware built on `esp-hal`.
- Console + program I/O run over **UART0** (GPIO16/17 → the board's USB-to-UART/CP210x port). The chip's native USB Serial/JTAG has no `esp-hal` driver for this silicon, and there is no USB-OTG/MSC, so no mass-storage drive (unlike the Pico/Black Pill). The firmware compiles a TypeScript program **on-chip** with `mtsc-resident`, runs it on the `mtsc-core` interpreter with the **tagged** value representation (no FPU), and streams `console.log`/result over the UART.
- A minimal **serial loader**: the host sends TS source over the UART (terminated by Ctrl-D 0x04); the firmware recompiles and re-runs it, so the program is editable without reflashing.
- TypeScript drives the on-board **WS2812 RGB LED** (GPIO8) via a new `neopixel(r, g, b)` built-in (HAL op `WS2812`).
- Flash/run via `espflash` over the CP210x UART port (no external probe).
- **Out of scope (hardware/effort):** USB HID (the chip has no USB-OTG — BLE HID would be the only route); flash persistence of an uploaded program (RAM-only for now).

## Capabilities

### New Capabilities
- `esp32c6-port`: the ESP32-C6 DevKitC firmware — on-chip TypeScript compile + interpret on RISC-V, CDC console I/O, and a serial loader for editing the program.

## Impact

- New crate `ports/esp32/boards/esp32c6-devkitc/` (`esp-hal`, `esp-alloc`/`embedded-alloc`, panic handler) depending on `mtsc-core`/`mtsc-value` (`tagged`) and `mtsc-resident`.
- New `make` targets (`esp32c6-firmware`/`-flash`/`-monitor`) and `.cargo/config.toml` for the RISC-V target + esp linker.
- No engine changes — exercises the existing portable core on a new ISA. PORTS spec gains an ESP32 family entry.
