## 1. Core storage crate `mtsc-fs` (host-testable)

- [x] 1.1 `BlockDevice` trait + `FsError` + RAM-backed `RamDisk`.
- [x] 1.2 FAT12 `read_file`/`write_file`/`format` over an in-memory image (BPB-parsed geometry; both FAT copies; cluster alloc/free).
- [x] 1.3 `Volume<B>`: RAM mirror, `read_sector`/`write_sector`, `read_file`/`write_file`, `flush` (persist), `is_valid`/`reset_to`/`into_device`.
- [x] 1.4 Tests: format/write/read, multi-cluster, rewrite-frees-clusters, out-of-space error, **persistence round-trip**, raw-sector-write persistence. All pass; clippy `-D warnings` + fmt clean.

## 2. Board flash backends + persist-on-save

- [x] 2.1 RP2040 `BlockDevice` over flash (`storage.rs` `FlashBlock`, the shared `mtsc_fs::BlockDevice`, disk at +1 MiB clear of firmware/boot2). Re-enabled safely after the earlier brick: `use_boot2=false` (the prior `true` likely caused the boot corruption), **no flash write at boot** (boot only READS; seeds RAM if not ours), persist only on a real save. Validity = our `MAIN.TS` present (not a bare 0x55AA sig — that loaded leftover CircuitPython data). Built + flashed; `MTSCPY-PICO` mounts + reads clean.
- [x] 2.2 STM32F411 internal-flash persistence: `flash_save_disk`/`flash_load_disk` over sector 5 (`0x0802_0000`, above the ~126 KiB firmware → DFU-safe), PSIZE x32, IRQ-masked erase+program. Built + flashed.
- [x] 2.3 STM32 firmware: load drive from flash at boot (seed + persist built-in image if blank), persist on the debounced compile-on-save, then recompile + run. Built + flashed. (Pico equivalent reverted, see 2.1.)
- [ ] 2.4 Hardware verify: edit on the drive, power-cycle, edit still there + runs. BOTH boards flashed with persistence + CircuitPython-style auto-reload (save → persist → `SCB::sys_reset` → reload, MAIN.TS-hash guarded) + a continuous breathing-LED heartbeat — pending owner power-cycle confirmation on each.

## 3. Emulator integration

- [x] 3.1 `mtsc-emu::run_volume(&Volume<B>, board)` — reads `MAIN.TS` + resolves imports from the volume, compiles for the board, runs on the VM (same path as the firmware).
- [x] 3.2 Integration test `crates/mtsc-emu/tests/persistence.rs`: edit→persist→reload(power-cycle)→rerun (prints `3`, then `42` after the edit persists), import-from-volume, board-pin resolution. All pass; clippy/fmt clean.

## 4. TinyUSB FFI `UsbStack` (board-agnostic; STM32 drive reliability)

- [x] 4.1 `mtsc-usb` board-agnostic core: `UsbStack` trait (init/poll/mounted), composite **MSC+CDC** descriptors (IAD), the SCSI READ10/WRITE10 bridge (`Storage` trait, impl for `mtsc_fs::Volume`), and a CDC console ring. 9 host tests (descriptor self-consistency, read/write/clamp/zero-fill, flush-persist round-trip, CDC both directions + overflow). clippy `-D warnings` + fmt clean; no workspace regression.
- [x] 4.1a TinyUSB FFI transport (`tinyusb` feature): `tud_*` callbacks (descriptors, MSC capacity/inquiry/read10/write10/ready, CDC pump) routed into the core; `register()` seam; `build.rs` compiles tusb core + CDC/MSC class + the per-board DCD (dwc2 / rp2040) via `cc`, wired to the fetched tinyusb sources.
- [x] 4.2 Compile/link the `tinyusb` feature for the STM32 (dwc2): `gcc-arm-none-eabi` installed; sources fetched (`lib/tinyusb` + `cmsis_device_f4`); board `tusb_config.h` + `.cargo/config.toml [env]` (TINYUSB_PATH/TUSB_CONFIG_DIR/CMSIS includes); symbol mapping (`tusb_rhport_init`/`tud_task_ext`/`tud_cdc_n_*`/`dcd_int_handler`) + `SystemCoreClock`. Builds + flashes.
- [x] 4.3 STM32 firmware uses the TinyUSB `UsbStack` (dwc2 DCD) — **CONFIRMED on hardware**: enumerates `1209:4d54 MTSC-1`, composite MSC+CDC together, drive `MTSCPY-PILL` mounts cleanly (no Hardware Error). Key fixes: static-disk OOM fix + `NOVBUSSENS`/B-session-valid override (`otg_no_vbus_sense`) + OTG peripheral-reset bring-up.
- [ ] 4.4 Pico on TinyUSB (`rp2040` DCD) — NOT done: needs pico-sdk headers (`pico.h`/`hardware/sync.h`/`rp2040_usb.h`/enumeration-fix) which aren't present, and pico-sdk C must coexist with the Rust `rp2040-hal`. Pico stays on the (flaky) pure-Rust `usbd-storage` until then.
