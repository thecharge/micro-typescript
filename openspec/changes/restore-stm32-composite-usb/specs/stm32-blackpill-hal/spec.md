## ADDED Requirements

### Requirement: Composite MSC + CDC USB presentation
The Black Pill firmware SHALL present a **composite** USB device — a mass-storage
drive (`MTSCBP`) AND a CDC serial port simultaneously (`composite_with_iads`) —
using the default OTG-FS FIFO allocation, as in the originally-verified build.
It SHALL NOT be reduced to an MSC-only device (that configuration regressed
enumeration on this silicon).

#### Scenario: Both interfaces enumerate
- **WHEN** the board is reset and plugged in
- **THEN** the host enumerates both an editable `MTSCBP` mass-storage drive and a CDC serial port, reliably and promptly

#### Scenario: console.log reaches the serial while the drive is editable
- **WHEN** the on-chip program calls `console.log` and the user edits `MAIN.TS` on the drive
- **THEN** the text appears on the CDC serial port and saving the file recompiles + reruns the program
