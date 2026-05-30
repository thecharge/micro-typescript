---
name: mtsc1-hardware-setup
description: RP2040 Pico hardware, flashing flow, and reference repos for the MTSC-1 VM project
metadata:
  type: project
---

MTSC-1 is a TypeScript-on-MCU VM (OpenSpec change `mtsc1-vm-foundation`). A physical **Raspberry Pi Pico (RP2040)** is connected for on-hardware testing.

- In BOOTSEL mode it enumerates as USB `2e8a:0003 RP2 Boot` and mounts the mass-storage drive at `/media/thecharge/RPI-RP2`. RP2040 UF2 family ID is `0xe48bff56`.
- **Flashing flow** (works, verified): build firmware → `cargo run -p xtask -- uf2 <elf> <out.uf2> e48bff56` → `cp <out.uf2> /media/thecharge/RPI-RP2/ && sync`. The board accepts a valid UF2 and reboots out of BOOTSEL within ~1s (drive disappears, no more 2e8a device = running firmware). To re-flash, the user must re-enter BOOTSEL (hold BOOTSEL while replugging).
- **Critical UF2 detail:** the RP2040 bootrom programs 256-byte flash pages and requires **256-byte-aligned block target addresses**. Per-segment unaligned blocks are rejected (board stays in BOOTSEL). The xtask converter coalesces all PT_LOAD segments into one contiguous image based at `0x10000000` and emits aligned 256-byte blocks. `.boot2` (256 bytes at `0x10000000`) MUST be present or the chip won't boot.
- The firmware now lives at **`ports/raspberrypi/boards/pico`** (ports architecture; has `board.toml` + `pins.csv`), excluded from the host workspace (own `[workspace]`, builds only for `thumbv6m-none-eabi`). It uses `rp-pico` (default-features off, no bundled boot2 — we supply `BOOT2_FIRMWARE`), `embedded-alloc`, `usb-device`+`usbd-serial`, and links `mtsc-core` + `mtsc-resident`. It **compiles a TypeScript source string on-chip** and streams `console.log` output + result over **USB-CDC** (enumerates as `16c0:27dd`, `/dev/ttyACM0`); LED is a heartbeat.
- The firmware presents a **USB composite MSC drive (MTSCPY, 64KB FAT12) + CDC serial** (`usbd-storage` + `usbd-serial`). The drive auto-mounts at `/media/$USER/MTSCPY` with `MAIN.TS` + `README.TXT`. Edit/save `MAIN.TS` → the board re-reads it off the FAT (own read-only parser in `src/fat12.rs`; host is the FS writer, device read-only = single-writer), **compiles the TS on-chip**, runs it, and prints the result on `/dev/ttyACM0`. The FAT image is built by `tools/mkfatimg.py` → `disk.img` (validated with `fsck.fat`) and `include_bytes!`'d.
- `Ctrl-B` (0x02) over serial reboots to BOOTSEL (buttonless reflash).
- **Serial read gotcha:** a plain blocking `cat`/`open().read()` HANGS if it attaches when no data is pending and the board only streams its report once per run. Use a NON-BLOCKING reader (`os.O_NONBLOCK` + `select`) — see `tools/devrun.py`. To catch a run's output, attach the reader BEFORE saving/pushing.
- Host tool `tools/devrun.py`: `--watch`, `--push FILE`, `--run FILE` (attaches reader then pushes), `--reboot`. Make targets: `make dev-run SRC=x.ts` (push+watch), `make push SRC=`, `make monitor`, `make device-reboot`, `make reflash`, plus `ci|test|build|emu EX=|examples|firmware|uf2|flash`.
- NOTE: an OLD firmware (pre-REPL) reset on ASCII `b`; the current firmware resets only on 0x02 (Ctrl-B). `picotool` binary is NOT built (source only at /home/thecharge/contribute/picotool).
- **Real HAL on the RP2040** (`PicoHal` host, register-based so it has no owned peripherals and moves trivially across recompiles): GPIO any pin via SIO/PADS/IO-bank regs (`src/gpio.rs`), ADC + temperature via ADC regs (`src/adc.rs`, datasheet temp formula), PWM-LED via writing PWM ch4 CC.B, delay/now via the timer (enable the 1us tick: WATCHDOG.TICK cycles=12), and `serialReadByte()` from a USB-CDC RX buffer the main loop fills. Verified on hardware via the Node control demo: `t`→temp≈30C, `1`→LED on, `0`→off, `a`→adc read. I2C/SPI/UART buses are NOT yet wired to silicon (accepted/recorded; reads return 0) — that's the remaining group-6 work in change `rp2040-peripheral-hal`.
- **Serial read gotcha for the Node demo:** open `/dev/ttyACM0` with `O_RDWR|O_NONBLOCK` (a blocking read hangs). `examples/host/control.js` does this; `examples/board/control.ts` is the board loop. To verify from the shell, attach a nonblocking reader, drain the banner, then send a command char and drain ~700ms.

Reference codebases the user provided (read-only): CircuitPython at `/home/thecharge/contribute/circuitpython/`, picotool at `/home/thecharge/contribute/picotool/`.

User wants full delivery and pushes back hard on hedging/stopping early. See [[mtsc1-build-toolchain]] for the rustup/toolchain gotcha.
