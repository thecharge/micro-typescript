## ADDED Requirements

### Requirement: Distinct bootloader and runtime MSC roles
The system SHALL keep two MSC roles distinct: the bootloader MSC (installs firmware = engine + frozen libs via UF2, entered via boot mode) and the runtime MSC (the app drive). The two SHALL NOT be conflated.

#### Scenario: Firmware install vs app edit are separate drives
- **WHEN** the device is in boot mode
- **THEN** it presents the bootloader MSC drive for firmware, distinct from the runtime app drive

### Requirement: Boot-mode entry
Boot mode SHALL be entered by an implementor-defined gesture (e.g. hold boot button on plug-in, double-tap reset, or a software request such as `@mtsc/sys.rebootToBootloader()`), after which the device enumerates as the bootloader MSC drive exposing virtual files. A hold/boot pin SHALL be able to force staying in the bootloader for recovery.

#### Scenario: Software-requested boot mode
- **WHEN** a script calls `@mtsc/sys.rebootToBootloader()`
- **THEN** the device reboots into the bootloader MSC drive

### Requirement: UF2 firmware delivery
Firmware SHALL ship as a UF2 file composed of self-contained 512-byte blocks (32-byte header + ≤476-byte payload + trailing magic) so blocks may arrive in any order and FAT block writes stay aligned. The bootloader SHALL flash recognized blocks as they stream, use `blockNo`/`numBlocks` to detect completion, then reset into the new firmware. It SHALL expose virtual files including `INFO_UF2.TXT` and `INDEX.HTM` (and optionally `CURRENT.UF2`).

#### Scenario: Out-of-order blocks flash correctly
- **WHEN** UF2 blocks arrive out of order over MSC
- **THEN** each self-contained block is flashed to its target address and completion is detected via `numBlocks`

### Requirement: Family-ID compatibility gating
The bootloader SHALL ignore any UF2 block whose `familyID` does not match the board, so dropping the wrong firmware is a no-op rather than a brick. MTSC-1 SHALL register a family ID per supported MCU family.

#### Scenario: Wrong firmware is a no-op
- **WHEN** a UF2 file with a non-matching family ID is dropped on the bootloader drive
- **THEN** its blocks are ignored and the device is not bricked

### Requirement: Dual-bank A/B OTA with rollback
For field updates without physical access, firmware SHALL support a dual-bank (A/B) layout: new firmware is written to the inactive bank, verified (hash/signature), then the boot vector is atomically switched. On first-boot failure (watchdog/no-heartbeat) the bootloader SHALL roll back to the previous bank. User `.mtb`/`.ts` updates SHALL be plain filesystem writes requiring no reflash. OTA transport SHALL be capability-gated and implementor-supplied.

#### Scenario: Failed update rolls back
- **WHEN** newly switched firmware fails to heartbeat on first boot
- **THEN** the bootloader rolls back to the previous bank

#### Scenario: App update needs no reflash
- **WHEN** only a user `.mtb`/`.ts` changes
- **THEN** it is applied as a filesystem write with no firmware reflash

### Requirement: Pluggable Bootloader trait
The boot/flash layer SHALL be a `Bootloader` trait (`family_id`, `enter_condition`, `present_msc`, `accept_uf2_block`, `executable_region`, `commit_and_reset`, `rollback`) so a new MCU is brought up without touching the engine. Boards with a UF2 bootloader in ROM SHALL provide a thin adapter rather than a full implementation.

#### Scenario: New architecture brought up via the trait
- **WHEN** an implementor provides `Bootloader` (plus `BlockDevice`, `UsbStack`, `HalTrait`) for a new family
- **THEN** the boot/flash path works without changes to the engine
