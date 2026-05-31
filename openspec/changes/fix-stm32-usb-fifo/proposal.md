## Why

The Black Pill USB drive enumerates slowly (~30 s, with `device descriptor
read/64, error -110` retries) and the kernel's probe reads intermittently fail
(`Sense Key: Hardware Error`). Measurement ruled out VBUS (`cid=0x1200`,
`gccfg` NOVBUSSENS=1) and the engine (the CDC build runs clean for 45 s+), so the
fault is the USB **transport reliability** on the F411 OTG-FS.

Reading the `synopsys-usb-otg` 0.4 source shows it **under-allocates the OTG
FIFOs**: `endpoint_memory::allocate_tx_buffer` gives every IN endpoint only
`max((max_packet+3)/4, 16)` = **16 words** (a single 64-byte packet) for the
bulk-IN endpoint, and `configure_all` sizes the shared RX FIFO at only
`max_rx_buffer + 30` ≈ **46 words** — out of **320** available, leaving ~242
words unused. The known-good WeAct HAL reference
(`SDK/STM32F411CEU6/HAL/04-USBDisk+FATFS/USB_DEVICE/Target/usbd_conf.c`) sizes
them generously: **RxFIFO=128, EP0-TX=64, bulk-IN(EP1)-TX=128** words (the full
320). An undersized bulk-IN FIFO starves sustained IN transfers, which is the
intermittent `Hardware Error` and the slow probe.

## What Changes

- Vendor `synopsys-usb-otg` 0.4.0 (`ports/stm32/vendor/synopsys-usb-otg`, wired
  via `[patch.crates-io]`) with one change: full-size (>=64-byte) IN endpoints
  get a **128-word** TX FIFO (the WeAct bulk-IN value) instead of the crate's
  16-word minimum. The crate programs this at USB reset (`configure_all`), the
  correct time, so the bulk-IN endpoint no longer starves.
- No change to the engine, the SCSI logic, or the Pico (whose RP2040 USB uses a
  different, per-endpoint buffer scheme and is already reliable).
- (A first attempt that poked the FIFO registers from the firmware after
  `Configured` was reverted — it corrupted the SET_CONFIGURATION handshake.)

## Capabilities

### Modified Capabilities
- `stm32-blackpill-hal`: the USB-MSC drive must enumerate promptly and serve reads reliably; the firmware sizes the OTG-FS FIFOs to the reference layout rather than relying on the USB crate's minimal auto-allocation.

## Impact

- `ports/stm32/boards/blackpill/src/main.rs` (a small `apply_usb_fifo()` of three
  register writes + a FIFO flush, applied on the `Configured` transition).
- Reference: WeAct `usbd_conf.c` FIFO sizes; CircuitPython confirms the same
  generous-FIFO approach on the F4 OTG-FS.
- Verified on hardware: the drive enumerates/mounts quickly and serves reads
  without `Hardware Error`.
