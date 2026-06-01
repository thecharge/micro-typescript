## ADDED Requirements

### Requirement: Modular block-device storage stack
The storage stack SHALL be a target-agnostic `BlockDevice` trait (512-byte
sectors: count, read_block, write_block, flush) with a `Volume` that mirrors the
disk in RAM, serves MSC sector reads/writes, reads/writes files in the FAT12
layout, and persists changes to the backing device. Boards back `BlockDevice`
with flash; the host and emulator back it with RAM. The engine SHALL NOT depend
on any board-specific storage code.

#### Scenario: Reference RAM device round-trips files
- **WHEN** a `Volume` over a RAM `BlockDevice` writes a file and reads it back
- **THEN** the contents match, including multi-cluster files

#### Scenario: Out-of-space is a clean error
- **WHEN** a write needs more clusters than the disk has
- **THEN** it returns a `NoSpace` error rather than panicking or corrupting the image

### Requirement: Edits persist across a power cycle
The volume SHALL persist any MSC disk change (a file write, or raw sector writes from the host) to the backing `BlockDevice` on `flush`, so reloading the volume from the device (a simulated power cycle) preserves the change. The firmware SHALL load the disk from the device at boot, seeding the built-in image only when the device has no valid volume.

#### Scenario: An edit survives a reload
- **WHEN** a file is edited on the volume, flushed, and the volume is reloaded from its device
- **THEN** the edited contents are present after the reload

#### Scenario: Blank device falls back to the built-in image
- **WHEN** the backing device holds no valid FAT12 volume at boot
- **THEN** the firmware seeds the built-in default image and marks it for persistence
