## Context

Both board firmwares serve a small FAT12 RAM disk over USB mass-storage. The
SCSI Read/Write handlers stream data across several poll iterations, tracking an
offset (`read_off`/`write_off`) up to the requested end. The completion check
compared the offset to the *unclamped* requested end, so any request extending
past the disk never completed.

## Goals / Non-Goals

**Goals:** the SCSI command always completes (no stall), even for an over-range
request; the drive stays healthy under the kernel's partition rescan/read-ahead.

**Non-Goals:** changing the disk size, adding a partition table, or reworking the
USB stack / FIFO sizing (the drive reads correctly until the stall — the stall is
the only defect).

## Decisions

### D1. Complete on the clamped end
Change the completion check from `io.read_off >= io.read_end` to
`io.read_off >= end`, where `end = io.read_end.min(d.len())`. Once every
available byte has been sent, call `cmd.pass()`. For an in-range request
`end == io.read_end`, so behaviour is unchanged; for an over-range request the
command completes as a short transfer (the BulkOnly transport reports the
residue), which is valid SCSI and what hosts expect near the end of a device.
Same change for the Write path (`write_off >= end`).

**Alternative considered:** fail the command (`cmd.fail()`) when the range is
fully out of bounds, mirroring CircuitPython's `return -1`. Rejected as
unnecessary: completing with a short transfer is simpler and equally avoids the
stall; a zero-length completion for a fully-out-of-range LBA is harmless.

## Risks / Trade-offs

- [A short read returns fewer bytes than asked] → correct per SCSI; hosts handle
  read-ahead past the end this way. The in-range path is byte-for-byte unchanged.

## Migration Plan

Edit both `main.rs` handlers, rebuild, flash the Black Pill (`make
blackpill-flash`), confirm the drive mounts and stays up and `MAIN.TS` reads;
re-flash the Pico (`make reflash`) and confirm its drive still mounts.

## Open Questions

None.
