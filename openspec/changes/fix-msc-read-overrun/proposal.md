## Why

The USB mass-storage drive on the Black Pill (STM32F411) enumerates and serves
file reads correctly at first — `cat MAIN.TS` returns the program — but then the
device falls into a `Hardware Error` + USB-reset loop and the drive becomes
unusable. Root cause found by reading the SCSI handler in
`ports/stm32/boards/blackpill/src/main.rs` (and the identical code in the Pico):

```rust
let end = io.read_end.min(d.len());      // clamp to the disk size
if io.read_off < end { ...write... }
if io.read_off >= io.read_end {          // BUG: compares to the *unclamped* end
    cmd.pass();                          // → never fires when read_end > disk size
}
```

When the host requests a read that runs **past the end of the disk** — which the
Linux partition rescan / read-ahead does near the last block — `read_end`
exceeds the disk size, so `read_off` reaches the clamped `end` but never reaches
`read_end`. `cmd.pass()` is therefore never called, the SCSI command **stalls**,
the host resets the port, and every subsequent command fails (`Hardware Error`),
cascading into a reset loop. The Write path has the same flaw.

The reference implementation confirms the expected behavior:
CircuitPython's `supervisor/shared/usb/usb_msc_flash.c` guards every transfer
with `if (lba + block_count > disk_block_count) { ... }` so an out-of-range
request is handled, never left hanging.

## What Changes

- Fix the SCSI **Read** and **Write** handlers to complete the command once the
  **available (clamped) bytes** have been transferred, instead of waiting for the
  full (possibly out-of-range) requested length. A read/write that runs past the
  end of the disk now completes as a short transfer and the bus stays healthy.
- Apply the same fix to **both** ports (`stm32/boards/blackpill` and
  `raspberrypi/boards/pico`) — the bug is identical; the Pico only avoided it by
  luck of host timing.

## Capabilities

### New Capabilities
- `usb-msc-drive`: The editable USB mass-storage drive's SCSI read/write completion contract — an over-range request completes (short transfer) and never stalls the bus.

## Impact

- `ports/stm32/boards/blackpill/src/main.rs` and
  `ports/raspberrypi/boards/pico/src/main.rs` (the SCSI Read/Write completion
  check: `>= io.read_end` → `>= end`).
- No engine/HAL/dialect change. No spec behavior change elsewhere.
- Verified on hardware: the Black Pill drive mounts, stays up, and `MAIN.TS` can
  be read and edited; the Pico drive still mounts.
