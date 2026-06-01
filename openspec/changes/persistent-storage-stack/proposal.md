## Why

The MSC drive is a volatile RAM disk: the firmware reloads the built-in program
from flash on every boot, so edits are lost on power-cycle (on both boards, by
design). Edit-and-persist is a foundational requirement. The fix must be the
modular storage stack the spec already calls for (foundation §12: `BlockDevice`,
FAT, single-writer, the `mtsc-fs`/`mtsc-usb` crates) — not a per-board patch.

Separately, the STM32 USB-MSC (drive) does not enumerate reliably with the
`synopsys-usb-otg` + `usbd-storage` stack; the reliable path is a TinyUSB-backed
`UsbStack` (the same stack CircuitPython uses), behind a trait so the engine
doesn't change per board.

## What Changes

- **`mtsc-fs` core crate** (done): a `BlockDevice` trait, a RAM-backed device,
  read+write FAT12, and a `Volume` that mirrors the disk in RAM, serves MSC
  sectors, and **flushes to the backing device** so edits persist. Host-tested.
- **Board flash `BlockDevice`** for RP2040 and STM32F411: the firmware loads the
  disk from a reserved flash region at boot (falling back to the built-in image)
  and `flush`es on change, so edits survive a power-cycle.
- **Emulator** wires a `Volume<RamDisk>` as a virtual persistent drive and gets
  an integration test for the edit → persist → recompile → run round-trip.
- **`mtsc-usb` + a TinyUSB FFI port** providing a `UsbStack` (MSC+CDC) for the
  STM32, replacing `synopsys-usb-otg` on that board.

## Capabilities

### New Capabilities
- `persistent-storage`: a modular `BlockDevice`/`Volume` storage stack with read+write FAT12; MSC edits are mirrored in RAM and persisted to the backing device so they survive a power cycle.

## Impact

- New code in `crates/mtsc-fs` (done), board flash backends in `ports/*`,
  emulator integration in `crates/mtsc-emu`, and a TinyUSB FFI crate.
- Supersedes the per-board USB FIFO/read-overrun debugging changes.
