## ADDED Requirements

### Requirement: SCSI read/write completion never stalls
The mass-storage drive's SCSI `Read` and `Write` handlers SHALL complete the
command once the bytes available on the disk have been transferred, even when the
host requests a range that extends past the end of the disk. A request that runs
past the end SHALL complete as a short transfer (reporting the residue), and SHALL
NOT leave the command unfinished. The in-range case SHALL transfer exactly the
requested bytes as before.

#### Scenario: Read past the end of the disk completes
- **WHEN** the host issues a `Read` whose `lba + len` extends past the disk's block count (e.g. the kernel's partition rescan / read-ahead near the last block)
- **THEN** the firmware transfers the available bytes and calls `pass()` (a short transfer), so the command completes and the USB bus stays healthy — it does not stall and trigger a port reset

#### Scenario: Normal in-range read is unchanged
- **WHEN** the host issues a `Read` fully within the disk
- **THEN** exactly the requested bytes are transferred and the command completes as before

#### Scenario: Write past the end of the disk completes
- **WHEN** the host issues a `Write` whose range extends past the disk
- **THEN** the firmware consumes the available bytes, completes the command, and does not stall
