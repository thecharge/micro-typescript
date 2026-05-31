## ADDED Requirements

### Requirement: OTG-FS FIFO sizing for reliable USB-MSC
The Black Pill firmware SHALL program the USB OTG-FS FIFOs to a layout sized for
the bulk endpoints (matching the board's reference HAL: RX = 128 words,
EP0 TX = 64 words, bulk-IN TX = 128 words; total 320), rather than rely on the
USB stack's minimal auto-allocation. The firmware SHALL apply this once the
device is configured and re-apply it after a re-enumeration, so bulk-IN reads do
not starve and the drive enumerates and serves reads reliably.

#### Scenario: Drive serves reads without transport errors
- **WHEN** the host enumerates the drive and reads it (partition probe + file reads)
- **THEN** the reads complete without `Hardware Error` / USB reset loops, because the bulk-IN FIFO is large enough for sustained IN transfers

#### Scenario: FIFO layout survives re-enumeration
- **WHEN** the device re-enumerates (a USB bus reset shrinks the FIFOs back to the stack's defaults)
- **THEN** the firmware re-applies the reference FIFO layout on reaching the configured state, before the next bulk transfer
